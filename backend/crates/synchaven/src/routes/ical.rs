use axum::{
    extract::{Path, Query, State},
    http::header,
    response::IntoResponse,
    Json,
};
use serde::{Deserialize, Serialize};
use synchaven_core::i18n::tr;

use super::calendars::{ensure_writable, owned_calendar};
use super::extract::AuthUser;
use crate::AppState;
use synchaven_core::{
    error::{AppError, AppResult},
    ical, time,
};
use synchaven_domain::{
    events::{add_exdate, exdates_json, new_uid, upsert, EventData},
    models::{Event, EventInput, EventRow},
    reminders,
};
use utoipa::{IntoParams, ToSchema};

use synchaven_core::error::ErrorBody;

const TAG: &str = "calendars";

/// Result of an import
#[derive(Serialize, ToSchema)]
pub struct ImportResult {
    /// Number of imported (created or updated) events
    imported: usize,
    /// Events that were skipped or adjusted, with the reason
    skipped: Vec<String>,
}

/// Exports a calendar as an iCalendar file (.ics).
#[utoipa::path(get, path = "/calendars/{id}/export", operation_id = "export_calendar",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Calendar")),
    responses(
        (status = 200, content_type = "text/calendar", body = String, description = "iCalendar file"),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn export(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    let cal = owned_calendar(&state, &auth.id, &id).await?;
    let rows = sqlx::query_as::<_, EventRow>("SELECT * FROM events WHERE calendar_id = ? ORDER BY start_at")
        .bind(&id)
        .fetch_all(&state.db)
        .await?;
    let events: Vec<Event> = rows.into_iter().map(Into::into).collect();
    let items: Vec<_> = events.iter().map(|ev| ev.to_ical(reminders::effective(ev, &cal))).collect();
    let body = ical::export(&cal.name, &items);
    let filename: String =
        cal.name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    Ok((
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{filename}.ics\"")),
        ],
        body,
    ))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ImportQuery {
    /// Time zone for times without TZID (e.g. `Europe/Berlin`)
    timezone: Option<String>,
}

/// Imports an .ics file (request body as text). Existing events with
/// the same UID are updated.
#[utoipa::path(post, path = "/calendars/{id}/import", operation_id = "import_calendar",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Calendar"), ImportQuery),
    request_body(content = String, content_type = "text/calendar", description = "iCalendar file"),
    responses(
        (status = 200, body = ImportResult),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn import(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Query(q): Query<ImportQuery>,
    body: String,
) -> AppResult<Json<ImportResult>> {
    ensure_writable(&owned_calendar(&state, &auth.id, &id).await?)?;
    let default_tz = q.timezone.as_deref().and_then(time::parse_tz).unwrap_or(chrono_tz::UTC);
    let parsed = ical::parse(&body, default_tz).map_err(AppError::BadRequest)?;

    let (masters, overrides): (Vec<_>, Vec<_>) = parsed.into_iter().partition(|e| e.recurrence_id.is_none());
    let mut imported = 0usize;
    let mut skipped = Vec::new();

    let to_input = |e: &ical::ParsedEvent, rrule: Option<String>| EventInput {
        calendar_id: id.clone(),
        title: e.title.clone(),
        description: e.description.clone(),
        location: e.location.clone(),
        start: e.start,
        end: e.end,
        all_day: e.all_day,
        timezone: Some(e.timezone.clone()),
        rrule,
        exdates: Some(e.exdates.clone()),
        // Without VALARM, existing reminders are kept (new events: calendar default).
        reminders: e.reminders.as_ref().map(|list| {
            let min = if e.all_day { -1439 } else { 0 };
            let mut l: Vec<i32> = list.iter().copied().filter(|m| (min..=reminders::MAX_BEFORE).contains(m)).collect();
            l.sort_unstable();
            l.dedup();
            l.truncate(reminders::MAX_COUNT);
            Some(l)
        }),
        // The .ics knows nothing about linked contacts: keep them
        contact_ids: None,
    };

    for e in &masters {
        let uid = e.uid.clone().filter(|u| !u.is_empty()).unwrap_or_else(new_uid);
        // An invalid RRULE should not discard the whole event.
        let data = match EventData::validate(to_input(e, e.rrule.clone())) {
            Ok(d) => d,
            Err(_) => match EventData::validate(to_input(e, None)) {
                Ok(d) => {
                    skipped.push(tr!("ical.rrule_ignored", title = e.title));
                    d
                }
                Err(err) => {
                    skipped.push(format!("{}: {err}", e.title));
                    continue;
                }
            },
        };
        upsert(&state.db, &uid, &data).await?;
        imported += 1;
    }

    // Modified single occurrences: create as a separate event and exclude from the series.
    for e in &overrides {
        // `overrides` only holds events with a RECURRENCE-ID
        let Some(rid) = e.recurrence_id else { continue };
        let master_uid = e.uid.clone().unwrap_or_default();
        let master = sqlx::query_as::<_, EventRow>("SELECT * FROM events WHERE calendar_id = ? AND uid = ?")
            .bind(&id)
            .bind(&master_uid)
            .fetch_optional(&state.db)
            .await?;
        if let Some(m) = master {
            let mut ev: Event = m.into();
            if ev.rrule.is_some() && add_exdate(&mut ev.exdates, rid) {
                sqlx::query("UPDATE events SET exdates = ? WHERE id = ?")
                    .bind(exdates_json(&ev.exdates))
                    .bind(&ev.id)
                    .execute(&state.db)
                    .await?;
            }
        }
        match EventData::validate(to_input(e, None)) {
            Ok(data) => {
                upsert(&state.db, &format!("{master_uid}#{}", rid.timestamp()), &data).await?;
                imported += 1;
            }
            Err(err) => skipped.push(format!("{}: {err}", e.title)),
        }
    }

    tracing::info!("Calendar {id}: imported {imported} event(s) from .ics, {} skipped", skipped.len());
    for s in &skipped {
        tracing::debug!("Calendar {id}: import skipped/adjusted – {s}");
    }
    Ok(Json(ImportResult { imported, skipped }))
}
