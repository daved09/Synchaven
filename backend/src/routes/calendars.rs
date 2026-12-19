use crate::i18n::tr;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

use crate::{
    AppState,
    auth::AuthUser,
    birthdays,
    db::{
        self,
        calendars::{CalendarRow, NewCalendar, NewSubscription},
    },
    error::{AppError, AppResult},
    i18n,
    models::{Calendar, CalendarInput},
    reminders, subscriptions, time, validate,
};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::error::ErrorBody;

const TAG: &str = "calendars";

/// The calendar routes (with their events, import and export) together with their OpenAPI description.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, create))
        .routes(routes!(get, update, delete))
        .routes(routes!(refresh))
        .routes(routes!(super::events::list_series))
        .routes(routes!(super::ical::export))
        .routes(routes!(super::ical::import))
}

/// Events in this calendar are generated automatically and must not be changed by hand.
pub fn ensure_writable(cal: &CalendarRow) -> AppResult<()> {
    if cal.kind == birthdays::KIND {
        return Err(AppError::BadRequest(tr!("calendar.birthdays_read_only")));
    }
    if cal.kind == subscriptions::KIND {
        return Err(AppError::BadRequest(tr!("calendar.subscription_read_only")));
    }
    Ok(())
}

/// Loads a calendar if it belongs to the user.
pub async fn owned_calendar(state: &AppState, user_id: &str, id: &str) -> AppResult<CalendarRow> {
    Ok(db::calendars::owned(&state.db, user_id, id).await?)
}

/// Validate default reminders; `None` (field missing) leaves the existing ones unchanged.
fn validate_defaults(input: &CalendarInput) -> AppResult<(Option<String>, Option<String>)> {
    let check = |list: &Option<Vec<i32>>, all_day| -> AppResult<Option<String>> {
        list.clone()
            .map(|l| reminders::validate(l, all_day).map(|v| reminders::to_json(&v)).map_err(AppError::from))
            .transpose()
    };
    Ok((check(&input.default_reminders, false)?, check(&input.default_all_day_reminders, true)?))
}

fn validate(input: &CalendarInput) -> AppResult<(String, Option<String>)> {
    let name = validate::name(&input.name)?;
    Ok((name, validate::color(input.color.as_deref())?))
}

/// Fetches a new subscription's file before anything is stored, so a wrong address is reported right away.
async fn fetch_new(state: &AppState, source_url: &str) -> AppResult<(reqwest::Url, subscriptions::Feed)> {
    let lang = i18n::current();
    let url = subscriptions::normalize_url(source_url).map_err(|e| AppError::BadRequest(e.message(lang)))?;
    let feed = state.subscriptions.fetch(&url).await.map_err(|e| AppError::BadRequest(e.message(lang)))?;
    // Checks that it is a calendar at all
    subscriptions::events_of(&feed, "").map_err(|e| AppError::BadRequest(e.message(lang)))?;
    Ok((url, feed))
}

/// Subscribes to a calendar file: the name may be empty, it is then taken from the file (or the host).
async fn create_subscription(
    state: &AppState,
    user_id: &str,
    input: &CalendarInput,
    source_url: &str,
) -> AppResult<String> {
    let color = validate::color(input.color.as_deref())?;
    let (defaults, all_day_defaults) = validate_defaults(input)?;
    let (url, feed) = fetch_new(state, source_url).await?;
    let name = match input.name.trim() {
        "" => subscriptions::feed_name(&feed)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| url.host_str().unwrap_or_default().to_string()),
        n => n.to_string(),
    };
    let name = validate::name(&name)?;
    let id = uuid::Uuid::new_v4().to_string();
    let events = subscriptions::events_of(&feed, &id).map_err(|e| AppError::BadRequest(e.message(i18n::current())))?;
    let now = time::to_db(time::now());
    let mut tx = state.db.begin_write().await?;
    let color = color.unwrap_or_else(|| "#6750A4".into());
    // Without a choice no reminders: nobody wants to be woken for every public holiday
    let defaults = defaults.unwrap_or_else(|| reminders::to_json(&[]));
    let all_day_defaults = all_day_defaults.unwrap_or_else(|| reminders::to_json(&[]));
    let calendar = NewSubscription {
        id: &id,
        user_id,
        name: &name,
        color: &color,
        description: input.description.trim(),
        visible: input.visible.unwrap_or(true),
        kind: subscriptions::KIND,
        default_reminders: &defaults,
        default_all_day_reminders: &all_day_defaults,
        source_url: url.as_str(),
    };
    db::calendars::insert_subscription(&mut tx, &calendar, &now).await?;
    db::subscriptions::apply(&mut tx, &id, &events).await?;
    tx.commit().await?;
    tracing::info!("Account {user_id} subscribed to a calendar ({id}) with {} event(s)", events.len());
    Ok(id)
}

/// All of the user's calendars (the birthday calendar is created if it is missing).
#[utoipa::path(get, path = "/calendars", operation_id = "list_calendars",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 200, body = Vec<Calendar>),
        (status = 401, body = ErrorBody),
    ))]
pub async fn list(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<Calendar>>> {
    let lang = db::users::language(&state.db, &auth.id).await?;
    birthdays::ensure_calendar(&state.db, &auth.id, lang).await?;
    let rows = db::calendars::of_user(&state.db, &auth.id).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

/// One calendar.
#[utoipa::path(get, path = "/calendars/{id}", operation_id = "get_calendar",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Calendar")),
    responses(
        (status = 200, body = Calendar),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn get(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<Json<Calendar>> {
    Ok(Json(owned_calendar(&state, &auth.id, &id).await?.into()))
}

/// Creates a calendar, or subscribes to a calendar file with `source_url`.
#[utoipa::path(post, path = "/calendars", operation_id = "create_calendar",
    tag = TAG, security(("bearer" = [])),
    request_body = CalendarInput,
    responses(
        (status = 201, body = Calendar),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
    ))]
pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<CalendarInput>,
) -> AppResult<(StatusCode, Json<Calendar>)> {
    if let Some(source_url) = input.source_url.as_deref().filter(|u| !u.trim().is_empty()) {
        let id = create_subscription(&state, &auth.id, &input, source_url).await?;
        return Ok((StatusCode::CREATED, Json(owned_calendar(&state, &auth.id, &id).await?.into())));
    }
    let (name, color) = validate(&input)?;
    let (defaults, all_day_defaults) = validate_defaults(&input)?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = time::to_db(time::now());
    let color = color.unwrap_or_else(|| "#6750A4".into());
    let defaults = defaults.unwrap_or_else(|| reminders::to_json(reminders::DEFAULT_TIMED));
    let all_day_defaults = all_day_defaults.unwrap_or_else(|| reminders::to_json(reminders::DEFAULT_ALL_DAY));
    let calendar = NewCalendar {
        id: &id,
        user_id: &auth.id,
        name: &name,
        color: &color,
        description: input.description.trim(),
        visible: input.visible.unwrap_or(true),
        default_reminders: &defaults,
        default_all_day_reminders: &all_day_defaults,
    };
    db::calendars::insert(&state.db, &calendar, &now).await?;
    Ok((StatusCode::CREATED, Json(owned_calendar(&state, &auth.id, &id).await?.into())))
}

/// Changes a calendar; for a subscription, a new `source_url` is fetched first.
#[utoipa::path(put, path = "/calendars/{id}", operation_id = "update_calendar",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Calendar")),
    request_body = CalendarInput,
    responses(
        (status = 200, body = Calendar),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<CalendarInput>,
) -> AppResult<Json<Calendar>> {
    let existing = owned_calendar(&state, &auth.id, &id).await?;
    let (name, color) = validate(&input)?;
    let (defaults, all_day_defaults) = validate_defaults(&input)?;
    // A new address of a subscription: fetch it first, so a wrong one leaves the calendar as it is
    let new_source = match input.source_url.as_deref().map(str::trim) {
        Some(u) if existing.kind == subscriptions::KIND && !u.is_empty() => {
            let url = subscriptions::normalize_url(u).map_err(|e| AppError::BadRequest(e.message(i18n::current())))?;
            (existing.source_url.as_deref() != Some(url.as_str())).then_some(u)
        }
        _ => None,
    };
    let new_source = match new_source {
        Some(u) => {
            let (url, feed) = fetch_new(&state, u).await?;
            Some((
                url,
                subscriptions::events_of(&feed, &id).map_err(|e| AppError::BadRequest(e.message(i18n::current())))?,
            ))
        }
        None => None,
    };
    let updated = CalendarRow {
        name,
        color: color.unwrap_or(existing.color),
        description: input.description.trim().to_string(),
        visible: input.visible.unwrap_or(existing.visible),
        default_reminders: defaults.unwrap_or(existing.default_reminders),
        default_all_day_reminders: all_day_defaults.unwrap_or(existing.default_all_day_reminders),
        ..existing
    };
    db::calendars::update(&state.db, &updated, &time::to_db(time::now())).await?;
    if let Some((url, events)) = new_source {
        let now = time::to_db(time::now());
        let mut tx = state.db.begin_write().await?;
        db::subscriptions::apply(&mut tx, &id, &events).await?;
        db::calendars::set_source(&mut tx, &id, url.as_str(), &now).await?;
        tx.commit().await?;
    }
    Ok(Json(owned_calendar(&state, &auth.id, &id).await?.into()))
}

/// Fetches a subscribed calendar now. A failed fetch is not an error of the request: the calendar is returned with
/// `sync_error` set (and keeps its previous events).
#[utoipa::path(post, path = "/calendars/{id}/refresh", operation_id = "refresh_calendar",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Calendar")),
    responses(
        (status = 200, body = Calendar),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn refresh(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Calendar>> {
    let cal = owned_calendar(&state, &auth.id, &id).await?;
    if cal.kind != subscriptions::KIND {
        return Err(AppError::BadRequest(tr!("calendar.not_subscription")));
    }
    subscriptions::refresh(&state, &id, i18n::current()).await?;
    Ok(Json(owned_calendar(&state, &auth.id, &id).await?.into()))
}

/// Deletes a calendar with its events. The birthday calendar cannot be deleted (`400`).
#[utoipa::path(delete, path = "/calendars/{id}", operation_id = "delete_calendar",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Calendar")),
    responses(
        (status = 204),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<StatusCode> {
    let cal = owned_calendar(&state, &auth.id, &id).await?;
    if cal.kind == birthdays::KIND {
        return Err(AppError::BadRequest(tr!("calendar.birthdays_not_deletable")));
    }
    // Events are deleted along with it via ON DELETE CASCADE.
    db::calendars::delete(&state.db, &id).await?;
    tracing::info!("Calendar \"{}\" ({id}) deleted by account {}", cal.name, auth.id);
    Ok(StatusCode::NO_CONTENT)
}
