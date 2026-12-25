use crate::i18n::tr;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{DateTime, Datelike, Duration, Utc};
use serde::Deserialize;

use super::calendars::{ensure_writable, owned_calendar};
use crate::{
    AppState,
    auth::AuthUser,
    birthdays,
    db::{self, Access, events::EventRow},
    error::{AppError, AppResult},
    events::{self, EventData},
    models::{Event, EventCreateInput, EventInput, Occurrence},
    recurrence, time, validate,
};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::error::ErrorBody;

const TAG: &str = "events";

/// The event routes together with their OpenAPI description. The events of one calendar are in
/// [`super::calendars::router`].
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(list, create)).routes(routes!(get, update, delete)).routes(routes!(add_exdate))
}

async fn owned_event(on: impl Into<Access<'_>>, user_id: &str, id: &str) -> AppResult<EventRow> {
    Ok(db::events::owned(on, user_id, id).await?)
}

/// Like `owned_event`, but only for events that may be edited by hand.
async fn editable_event(on: impl Into<Access<'_>>, user_id: &str, id: &str) -> AppResult<EventRow> {
    let row = owned_event(on, user_id, id).await?;
    if row.contact_id.is_some() {
        return Err(AppError::BadRequest(tr!("event.birthday_read_only")));
    }
    if row.subscribed {
        return Err(AppError::BadRequest(tr!("event.subscription_read_only")));
    }
    Ok(row)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListQuery {
    /// Start of the range
    start: DateTime<Utc>,
    /// End of the range (exclusive), at most 800 days after `start`
    end: DateTime<Utc>,
    /// Comma-separated calendar IDs (optional)
    calendar_ids: Option<String>,
    /// Full-text search in title, description and location (optional)
    q: Option<String>,
}

/// Events in a range – recurring events are expanded into single occurrences.
#[utoipa::path(get, path = "/events", operation_id = "list_occurrences",
    tag = TAG, security(("bearer" = [])),
    params(ListQuery),
    responses(
        (status = 200, body = Vec<Occurrence>),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
    ))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<Occurrence>>> {
    if q.end <= q.start {
        return Err(AppError::BadRequest(tr!("event.range_end_before_start")));
    }
    if q.end - q.start > Duration::days(800) {
        return Err(AppError::BadRequest(tr!("event.range_too_long")));
    }
    let (from, to) = (time::to_db(q.start), time::to_db(q.end));

    let ids: Vec<String> = q
        .calendar_ids
        .as_deref()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    let pattern = q.q.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(validate::like_pattern);
    let rows = db::events::in_range(&state.db, &auth.id, &from, &to, &ids, pattern.as_deref()).await?;

    let mut out = Vec::new();
    for row in rows {
        let birth_year = row.birth_year;
        let ev: Event = row.into();
        let duration = ev.end - ev.start;
        let recurring = ev.rrule.is_some();
        for start in recurrence::occurrences(&ev, q.start, q.end) {
            out.push(Occurrence {
                id: if recurring { format!("{}_{}", ev.id, start.timestamp()) } else { ev.id.clone() },
                event_id: ev.id.clone(),
                calendar_id: ev.calendar_id.clone(),
                title: if ev.contact_id.is_some() {
                    birthdays::occurrence_title(&ev.title, birth_year, start.year())
                } else {
                    ev.title.clone()
                },
                description: ev.description.clone(),
                location: ev.location.clone(),
                start,
                end: start + duration,
                all_day: ev.all_day,
                timezone: ev.timezone.clone(),
                recurring,
                rrule: ev.rrule.clone(),
                contact_id: ev.contact_id.clone(),
                contact_ids: ev.contact_ids.clone(),
                read_only: ev.read_only,
                reminders: ev.reminders.clone(),
            });
        }
    }
    out.sort_by(|a, b| a.start.cmp(&b.start).then(b.all_day.cmp(&a.all_day)).then(a.title.cmp(&b.title)));
    Ok(Json(out))
}

/// All events of a calendar without expansion (series as one entry with `rrule`/`exdates`) –
/// for clients that sync themselves (Android calendar).
#[utoipa::path(get, path = "/calendars/{id}/events", operation_id = "list_calendar_events",
    tag = "calendars", security(("bearer" = [])),
    params(("id" = String, Path, description = "Calendar")),
    responses(
        (status = 200, body = Vec<Event>),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn list_series(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(calendar_id): Path<String>,
) -> AppResult<Json<Vec<Event>>> {
    owned_calendar(&state, &auth.id, &calendar_id).await?;
    let rows = db::events::of_calendar(&state.db, &calendar_id).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

/// One event (a series as a whole).
#[utoipa::path(get, path = "/events/{id}", operation_id = "get_event",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Event")),
    responses(
        (status = 200, body = Event),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn get(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<Json<Event>> {
    Ok(Json(owned_event(&state.db, &auth.id, &id).await?.into()))
}

/// Creates an event.
#[utoipa::path(post, path = "/events", operation_id = "create_event",
    tag = TAG, security(("bearer" = [])),
    request_body = EventCreateInput,
    responses(
        (status = 201, body = Event),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    ))]
pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<EventCreateInput>,
) -> AppResult<(StatusCode, Json<Event>)> {
    let client_id = validate::client_id(input.id.as_deref())?;
    // Checks and both writes (event, contacts) in one transaction
    let mut tx = state.db.begin_write().await?;
    if let Some(id) = &client_id {
        // A retry of a create that already succeeded returns the event
        match db::events::owned(&mut tx, &auth.id, id).await {
            Ok(row) => return Ok((StatusCode::CREATED, Json(row.into()))),
            Err(_) if db::events::exists(&mut tx, id).await? => {
                return Err(AppError::Conflict(tr!("validation.id_taken")));
            }
            Err(_) => {}
        }
    }
    let data = EventData::validate(input.event)?;
    ensure_writable(&db::calendars::owned(&mut tx, &auth.id, &data.calendar_id).await?)?;
    if let Some(ids) = &data.contact_ids {
        events::check_contacts(&mut tx, &auth.id, ids).await?;
    }
    let id = db::events::upsert(&mut tx, client_id.as_deref(), &events::new_uid(), &data)
        .await
        .map_err(|e| if e.is_unique_violation() { AppError::Conflict(tr!("validation.id_taken")) } else { e.into() })?;
    if let Some(ids) = &data.contact_ids {
        events::set_contacts(&mut tx, &id, ids).await?;
    }
    let row = owned_event(&mut tx, &auth.id, &id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row.into())))
}

/// Changes an event. Birthday events and events of subscriptions are read-only (`400`).
#[utoipa::path(put, path = "/events/{id}", operation_id = "update_event",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Event")),
    request_body = EventInput,
    responses(
        (status = 200, body = Event),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    ))]
pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<EventInput>,
) -> AppResult<Json<Event>> {
    let mut tx = state.db.begin_write().await?;
    editable_event(&mut tx, &auth.id, &id).await?;
    let data = EventData::validate(input)?;
    ensure_writable(&db::calendars::owned(&mut tx, &auth.id, &data.calendar_id).await?)?;
    if let Some(ids) = &data.contact_ids {
        events::check_contacts(&mut tx, &auth.id, ids).await?;
    }
    db::events::update(&mut tx, &id, &data)
        .await
        .map_err(|e| if e.is_unique_violation() { AppError::Conflict(tr!("event.uid_exists")) } else { e.into() })?;
    if let Some(ids) = &data.contact_ids {
        events::set_contacts(&mut tx, &id, ids).await?;
    }
    let row = owned_event(&mut tx, &auth.id, &id).await?;
    tx.commit().await?;
    Ok(Json(row.into()))
}

/// Deletes an event (a series as a whole). Read-only events cannot be deleted (`400`).
#[utoipa::path(delete, path = "/events/{id}", operation_id = "delete_event",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Event")),
    responses(
        (status = 204),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<StatusCode> {
    editable_event(&state.db, &auth.id, &id).await?;
    db::events::delete(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
pub struct ExdateInput {
    /// Start time of the occurrence to be removed
    occurrence_start: DateTime<Utc>,
}

/// Removes a single occurrence from a series (EXDATE).
#[utoipa::path(post, path = "/events/{id}/exdates", operation_id = "add_event_exdate",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Event")),
    request_body = ExdateInput,
    responses(
        (status = 200, body = Event),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn add_exdate(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<ExdateInput>,
) -> AppResult<Json<Event>> {
    // Read, change and write in one transaction, so parallel removals don't overwrite each other
    let mut tx = state.db.begin_write().await?;
    let mut ev: Event = editable_event(&mut tx, &auth.id, &id).await?.into();
    if ev.rrule.is_none() {
        return Err(AppError::BadRequest(tr!("event.not_recurring")));
    }
    if !ev.exdates.contains(&input.occurrence_start) {
        ev.exdates.push(input.occurrence_start);
        ev.exdates.sort();
    }
    db::events::set_exdates(&mut tx, &id, &events::exdates_json(&ev.exdates)).await?;
    let row = owned_event(&mut tx, &auth.id, &id).await?;
    tx.commit().await?;
    Ok(Json(row.into()))
}
