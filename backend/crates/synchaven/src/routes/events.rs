use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Datelike, Duration, Utc};
use serde::Deserialize;
use sqlx::{QueryBuilder, Sqlite};
use synchaven_core::i18n::tr;

use super::calendars::{ensure_writable, owned_calendar};
use super::extract::AuthUser;
use crate::AppState;
use synchaven_core::{
    error::{AppError, AppResult},
    time, validate,
};
use synchaven_domain::{
    birthdays,
    events::{self, EventData, LINKED_CONTACTS},
    models::{Event, EventInput, EventRow, Occurrence},
    recurrence,
};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use synchaven_core::error::ErrorBody;

const TAG: &str = "events";

/// The event routes together with their OpenAPI description. The events of one calendar are in
/// [`super::calendars::router`].
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(list, create)).routes(routes!(get, update, delete)).routes(routes!(add_exdate))
}

async fn owned_event(state: &AppState, user_id: &str, id: &str) -> AppResult<EventRow> {
    sqlx::query_as::<_, EventRow>(&format!(
        "SELECT e.*, {LINKED_CONTACTS} FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE e.id = ? AND c.user_id = ?"
    ))
    .bind(id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

/// Like `owned_event`, but only for events that may be edited by hand.
async fn editable_event(state: &AppState, user_id: &str, id: &str) -> AppResult<EventRow> {
    let row = owned_event(state, user_id, id).await?;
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

    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(format!(
        "SELECT e.*, {LINKED_CONTACTS} FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE c.user_id = "
    ));
    qb.push_bind(&auth.id);
    qb.push(" AND e.start_at < ").push_bind(&to);
    qb.push(" AND (e.rrule IS NOT NULL OR e.end_at > ").push_bind(&from);
    qb.push(" OR e.start_at >= ").push_bind(&from).push(")");

    let ids: Vec<String> = q
        .calendar_ids
        .as_deref()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    if !ids.is_empty() {
        qb.push(" AND e.calendar_id IN (");
        let mut sep = qb.separated(", ");
        for id in &ids {
            sep.push_bind(id);
        }
        qb.push(")");
    }
    if let Some(term) = q.q.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        let pattern = validate::like_pattern(term);
        qb.push(" AND (e.title LIKE ").push_bind(pattern.clone()).push(" ESCAPE '\\'");
        qb.push(" OR e.description LIKE ").push_bind(pattern.clone()).push(" ESCAPE '\\'");
        qb.push(" OR e.location LIKE ").push_bind(pattern).push(" ESCAPE '\\')");
    }

    let rows: Vec<EventRow> = qb.build_query_as().fetch_all(&state.db).await?;

    let mut out: Vec<Occurrence> = rows.into_iter().flat_map(|row| occurrences(row, q.start, q.end)).collect();
    out.sort_by(|a, b| a.start.cmp(&b.start).then(b.all_day.cmp(&a.all_day)).then(a.title.cmp(&b.title)));
    Ok(Json(out))
}

/// The occurrences of an event between `start` and `end` (one for a single event).
fn occurrences(row: EventRow, start: DateTime<Utc>, end: DateTime<Utc>) -> Vec<Occurrence> {
    let birth_year = row.birth_year;
    let ev: Event = row.into();
    let duration = ev.end - ev.start;
    let recurring = ev.rrule.is_some();
    recurrence::occurrences(&ev, start, end)
        .into_iter()
        .map(|start| Occurrence {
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
        })
        .collect()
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
    let sql = format!("SELECT e.*, {LINKED_CONTACTS} FROM events e WHERE e.calendar_id = ? ORDER BY e.start_at, e.id");
    let rows: Vec<EventRow> = sqlx::query_as(&sql).bind(&calendar_id).fetch_all(&state.db).await?;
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
    Ok(Json(owned_event(&state, &auth.id, &id).await?.into()))
}

/// Creates an event.
#[utoipa::path(post, path = "/events", operation_id = "create_event",
    tag = TAG, security(("bearer" = [])),
    request_body = EventInput,
    responses(
        (status = 201, body = Event),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<EventInput>,
) -> AppResult<(StatusCode, Json<Event>)> {
    let data = EventData::validate(input)?;
    ensure_writable(&owned_calendar(&state, &auth.id, &data.calendar_id).await?)?;
    if let Some(ids) = &data.contact_ids {
        events::check_contacts(&state.db, &auth.id, ids).await?;
    }
    let id = events::upsert(&state.db, &events::new_uid(), &data).await?;
    if let Some(ids) = &data.contact_ids {
        events::set_contacts(&state.db, &id, ids).await?;
    }
    Ok((StatusCode::CREATED, Json(owned_event(&state, &auth.id, &id).await?.into())))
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
    editable_event(&state, &auth.id, &id).await?;
    let data = EventData::validate(input)?;
    ensure_writable(&owned_calendar(&state, &auth.id, &data.calendar_id).await?)?;
    if let Some(ids) = &data.contact_ids {
        events::check_contacts(&state.db, &auth.id, ids).await?;
    }
    let (set_reminders, reminders) = data.reminders_db();
    sqlx::query(
        "UPDATE events SET calendar_id = ?, title = ?, description = ?, location = ?, start_at = ?, end_at = ?,
         all_day = ?, timezone = ?, rrule = ?, exdates = ?, reminders = CASE WHEN ? THEN ? ELSE reminders END,
         updated_at = ? WHERE id = ?",
    )
    .bind(&data.calendar_id)
    .bind(&data.title)
    .bind(&data.description)
    .bind(&data.location)
    .bind(time::to_db(data.start))
    .bind(time::to_db(data.end))
    .bind(data.all_day)
    .bind(&data.timezone)
    .bind(&data.rrule)
    .bind(data.exdates_json())
    .bind(set_reminders)
    .bind(reminders)
    .bind(time::to_db(time::now()))
    .bind(&id)
    .execute(&state.db)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.is_unique_violation() => AppError::Conflict(tr!("event.uid_exists")),
        _ => e.into(),
    })?;
    if let Some(ids) = &data.contact_ids {
        events::set_contacts(&state.db, &id, ids).await?;
    }
    Ok(Json(owned_event(&state, &auth.id, &id).await?.into()))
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
    editable_event(&state, &auth.id, &id).await?;
    sqlx::query("DELETE FROM events WHERE id = ?").bind(&id).execute(&state.db).await?;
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
    let mut ev: Event = editable_event(&state, &auth.id, &id).await?.into();
    if ev.rrule.is_none() {
        return Err(AppError::BadRequest(tr!("event.not_recurring")));
    }
    events::add_exdate(&mut ev.exdates, input.occurrence_start);
    sqlx::query("UPDATE events SET exdates = ?, updated_at = ? WHERE id = ?")
        .bind(events::exdates_json(&ev.exdates))
        .bind(time::to_db(time::now()))
        .bind(&id)
        .execute(&state.db)
        .await?;
    Ok(Json(owned_event(&state, &auth.id, &id).await?.into()))
}
