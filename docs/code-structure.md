# Code structure

A map of the repository for finding the right file quickly. It describes where things live and how the parts fit
together, not every function. Features are in [README.md](../README.md), the REST API (authentication, errors,
sync) in [API.md](API.md).

## Overview

| Part | Path | Stack |
|---|---|---|
| Backend | `backend/` | Rust, axum 0.8, SQLite via sqlx, utoipa (OpenAPI) |
| Web UI | `frontend/` | Vue 3, Vuetify 3 (Material 3), Pinia, vue-router, vue-i18n, Vite |
| Android app | `Android/` | Kotlin, Jetpack Compose, Retrofit/OkHttp, DataStore |
| Build / run | `Makefile`, `Dockerfile`, `docker-compose.yml`, `build.sh`, `docker/entrypoint.sh` | |
| CI | `.github/workflows/` | `ci.yml` (backend + web), `android.yml`, `docker.yml` (image on `v*` tags), `release.yml` (manual release/pre-release: creates tag + GitHub release, calls the other two) |

The version lives only in `version.properties`; `backend/crates/synchaven/build.rs` turns it into `SYNCHAVEN_VERSION`, the Makefile
and the Android build read it too.

The backend serves everything from one port: REST API under `/api`, CardDAV under `/dav` (plus
`/.well-known/carddav`), and the built web UI (`STATIC_DIR`) for all other paths.

## Common commands

`make help` lists all targets. The most useful ones:

- `make dev` – backend on :8080 and Vite dev server on :5173 together
- `make test` – backend tests + web UI type check; `make check` – what CI checks (fmt, tests, typecheck, build, API types)
- `make gen-api` – regenerate `frontend/src/api/schema.gen.ts` after changing API types or routes
- `make test-e2e` – Playwright; `make test-android` – Android unit tests
- `make fmt` / `make lint` – rustfmt / clippy

## Backend (`backend/`)

`backend/` is a Cargo workspace (`Cargo.toml` with `[workspace.dependencies]` and the release profile;
`Cargo.lock` and `target/` stay in `backend/`). Its members live in `crates/*`:

| Crate | Path | Contents |
|---|---|---|
| `synchaven-core` (lib) | `crates/core/` | Foundation without domain knowledge or `AppState`: `error`, `i18n` (+ `locales/`), `config`, `db` (+ `migrations/`), `time`, `validate`, `content_line`, `ical/`, `vcard/`, `auth`, `totp`, `crypto`, `export_crypto`, `push`, `throttle` |
| `synchaven-domain` (lib) | `crates/domain/` | Domain modules and models without HTTP or `AppState` (they take the pool and the stores they need): `models/`, `accounts/`, `tasks/`, `contacts/`, `events`, `birthdays`, `reminders`, `recurrence`, `subscriptions/`, `settings`, `setup`, `backup/` |
| `synchaven` (bin) | `crates/synchaven/` | Server: wiring, `AppState`, routes, CardDAV, logs, security headers (default member, so `cargo run` in `backend/` starts it) |

Dependencies point one way: `synchaven` → `synchaven-domain` → `synchaven-core`. The other crates use core modules as
`synchaven_core::<module>`, domain modules as `synchaven_domain::<module>`, and the translation macros as
`use synchaven_core::i18n::{tr, tr_in}`. Paths below are relative to `backend/crates/synchaven/`; those marked
"core" (and the first table under "Cross-cutting modules") to `backend/crates/core/`, those marked "domain" (and the
second table) to `backend/crates/domain/`; paths starting with `backend/` are relative to the repository.

### Start-up and wiring

- `src/main.rs` – declares the server modules, CLI subcommands (`healthcheck`, `openapi`, backup commands from
  domain `backup/cli.rs`), logging, then `Config::from_env` → `db::open_for_server` → `AppState::new` → `server::serve`.
- core `src/config.rs` – environment variables: `DATA_DIR`, `BIND_ADDR`, `STATIC_DIR`, `TOKEN_TTL_DAYS`,
  `ALLOW_REGISTRATION`, `CORS_ORIGINS`, `ADMIN_EMAILS`, `SUBSCRIPTIONS_ALLOW_PRIVATE`, `VAPID_SUBJECT`, `JWT_SECRET`.
- `src/state.rs` – `AppState` (cloned into every handler): `db` pool, config, JWT keys, CardDAV auth cache, login
  throttle, Web Push, admin settings, log buffer, secret box (TOTP encryption), setup token, subscription fetcher.
- `src/server.rs` – the axum router (`/api`, `/dav`, SPA fallback), middleware (cache headers, security headers,
  language detection, 10 MiB body limit, tracing), starts the background tasks (`reminders::spawn`,
  `subscriptions::spawn`), graceful shutdown.

### Layers

A REST request goes **route handler → domain module → database**:

1. `src/routes/*.rs` – thin axum handlers. Each one carries `#[utoipa::path(...)]`; `router()` in each file registers
   them via `utoipa_axum::routes!`, so the OpenAPI spec cannot drift from the real routes. `routes/mod.rs` merges
   all routers (`documented()`), serves `/api/openapi.json`, and contains `/info` and `/changes`.
   `routes/extract.rs` holds the `AuthUser` extractor (add it as handler argument to require sign-in).
2. Domain modules with the rules and SQL (domain `src/`):
   - `accounts/` – `sign_in.rs` (register/login), `profile.rs`, `two_factor.rs`, `app_passwords.rs`, `admin.rs`
     (user management); `mod.rs` holds email/password rules. Functions that need several services take them as
     parameters (e.g. `sign_in(db, throttle, secrets, …)`); the routes pass the fields of `AppState`.
   - `tasks/` – `mod.rs` (operations used by the routes), `rules.rs` (DB-free rules: validation, recurrence, completion, order),
     `store.rs` (SQL).
   - `contacts/` – same split: `mod.rs`, `rules.rs` (validation, derived columns, ETags), `store.rs` (CardDAV uses `store` directly).
   - `events.rs` – validation of events (shared by REST, iCal import and subscriptions).
   - `subscriptions/` – subscribed calendars: `fetch.rs` (HTTP; refuses private/loopback addresses), `feed.rs` (parse), `store.rs`,
     periodic background refresh.
   - `birthdays.rs` – derived birthday calendar from contacts.
   - `reminders.rs` – reminder validation, computing due reminders, background sender (uses core `push.rs`).
3. domain `src/models/` – `…Row` (DB rows), API responses and `…Input` types for calendars, events, tasks, users.
   Contact types live in core `vcard/contact.rs`.
4. core `src/db.rs` – opening the DB, embedded migrations, `begin_write()` (`BEGIN IMMEDIATE` – use it for every
   write transaction).

### Cross-cutting modules

In `crates/core/src/`:

| File | Purpose |
|---|---|
| `auth.rs` | Argon2 hashing, JWT issue/verify, token revocation (`AuthUser` extractor: `routes/extract.rs`) |
| `error.rs` | `AppError` (`BadRequest`, `Unauthorized`, `Forbidden`, `NotFound`, `Conflict`, `TotpRequired`, `TotpInvalid`, `TooManyRequests`, `Internal`), `AppResult`, `ErrorBody` |
| `i18n.rs` + `locales/{en,de}.json` | Server texts (errors, import reports, default names) via `rust-i18n` (loaded only in core; `tr!`/`tr_in!` call `i18n::translate`, so they work in every crate); language from the request |
| `validate.rs` | Shared input checks (names, colours, …) |
| `time.rs` | Timestamp and time-zone helpers |
| `content_line.rs` | Line folding/escaping shared by iCal and vCard |
| `ical/` | `import.rs`, `export.rs` (writes `ExportEvent`s; `models::Event::to_ical` builds them), `values.rs` – VEVENT import/export |
| `vcard/` | `line.rs`, `card.rs` (parse/write), `contact.rs` (API type), `edit.rs`, `import.rs` (incl. vCard 2.1) |
| `push.rs` | Web Push with VAPID and aes128gcm |
| `totp.rs`, `crypto.rs` | TOTP codes, second-factor check; AES-GCM encryption of TOTP secrets |
| `export_crypto.rs` | Passphrase encryption of backups |
| `throttle.rs` | Login throttling |

In `crates/domain/src/`:

| File | Purpose |
|---|---|
| `recurrence.rs` | RRULE validation/expansion (crate `rrule`) |
| `backup/` | JSON export/import of the whole DB (admin page and CLI) |
| `settings.rs`, `setup.rs` | Admin-editable settings; first-account setup token |

In `crates/synchaven/src/`:

| File | Purpose |
|---|---|
| `dav/` | CardDAV server: `mod.rs` (`handle` dispatches methods), `paths.rs`, `props.rs`, `query.rs`, `filter.rs`, `resource.rs`, `xml.rs`, `auth.rs` (Basic auth with app passwords, cached) |
| `security_headers.rs`, `logs.rs` | CSP etc., in-memory log for the admin page |

### Database

SQLite, migrations in `backend/crates/core/migrations/NNNN_*.sql` (embedded at compile time as `db::MIGRATOR`, applied on start). Add a new
numbered file; never edit an existing one. Tables: `users`, `calendars`, `events`, `event_contacts`, `addressbooks`, `contacts`,
`task_lists`, `tasks`, `push_subscriptions`, `app_passwords`, `server_state`, `settings`.

`users.data_rev` (migration 0007) is a change counter maintained by **SQL triggers** on the data tables. New tables
or columns that clients display need matching triggers there, otherwise live sync will not notice the change.

### Tests

Tests are in each crate's `test/` directory (`backend/crates/core/test/`, `backend/crates/domain/test/`,
`backend/crates/synchaven/test/`), not next
to the code: each source module includes them with `#[cfg(test)] #[path = "../test/<name>.rs"] mod tests;`.
Integration tests over HTTP are in the server crate's `test/server.rs` + `test/server/*.rs` (helpers in `test/server/support.rs`; `openapi.rs` checks the spec).

### Adding a REST endpoint (checklist)

1. Handler with `#[utoipa::path]` in `routes/<area>.rs`, register it in that file's `router()`.
2. Logic in the domain module, types in `models/` (both in `backend/crates/domain/`; derive `ToSchema`).
3. New user-facing texts in `backend/crates/core/locales/en.json` and `de.json`.
4. Test in `test/server/<area>.rs`.
5. `make gen-api`, then use the type in `frontend/src/api/types.ts` / `client.ts`; describe it in `docs/API.md` if
   it needs more than the OpenAPI spec.
6. If the Android app uses it: `data/api/SyncHavenApi.kt` and `data/model/Models.kt` – and `data/local/LocalApi.kt`
   for local mode.

## Web UI (`frontend/`)

- `src/main.ts` – creates the app (Pinia, router, i18n, Vuetify); `src/App.vue` – shell.
- `src/router.ts` – routes `/login`, `/register` (both `AuthView`), `/` (calendar), `/tasks`, `/contacts`, `/admin`;
  guard redirects to login when not signed in.
- `src/api/` – `client.ts` (`api` object with all calls, token handling, `ApiError`, write tracking),
  `schema.gen.ts` (**generated**, do not edit), `types.ts` (friendly aliases of the generated schemas).
- `src/stores/` (Pinia) – `auth`, `calendars`, `events`, `tasks`, `contacts`, `settings`, `view` (current view and
  date), `notify` (snackbar), `confirm` (confirm dialog).
- `src/views/` – one per route: `CalendarView`, `TasksView`, `ContactsView`, `AdminView`, `AuthView`.
- `src/components/` – dialogs (`EventDialog`, `TaskDialog`, `ContactDialog`, `SettingsDialog`, `SecurityDialog`,
  …), calendar views (`MonthView`, `TimeGrid`, `AgendaView`), editors (`RecurrenceEditor`, `ReminderEditor`,
  `TypedListEditor`); subfolders `admin/`, `calendar/`, `contacts/`, `tasks/`.
- `src/composables/` – `liveSync.ts` (polls `/api/changes` every 15 s and reloads), `shortcuts.ts` (keyboard),
  `eventActions.ts`, `taskActions.ts`, `taskDrag.ts`, `contactImport.ts`, `contactRoute.ts`.
- `src/utils/` – `date.ts`, `rrule.ts`, `layout.ts` (event overlap layout), `reminders.ts`, `push.ts`, `drag.ts`,
  `draft.ts`, `contact.ts`, `files.ts`, `updates.ts`, `favicon.ts`, `standalone.ts`.
- `src/plugins/` – `vuetify.ts`, `theme.ts` (dynamic Material 3 colours from a base colour).
- `src/locales/{en,de}.json` + `src/i18n.ts`; `scripts/check-i18n.mjs` fails the build when keys differ.
- `public/sw.js` + `manifest.webmanifest` – PWA / push notifications.
- `e2e/` – Playwright: `tests/*.spec.ts`, `support/server.mjs` starts a real backend.

## Android app (`Android/app/src/main/java/de/dave/synchaven/`)

Pattern: manual DI in `di/AppContainer.kt`, one ViewModel per screen, repositories over Retrofit, DataStore for
session/settings.

- `SyncHavenApp.kt`, `MainActivity.kt` – application (owns `AppContainer`) and the single activity.
- `di/AppContainer.kt` – builds stores, HTTP client, `OfflineStore`, `LocalApi`, `SessionApi`, `OfflineSync`,
  repositories.
- `data/api/` – `SyncHavenApi.kt` (Retrofit interface, paths relative to `/api/`), `Network.kt` (OkHttp,
  `ServerInterceptor` inserts the server URL, 401 → sign out), `SessionApi.kt` (forwards to server or `LocalApi`).
- `data/model/Models.kt` – API data classes.
- `data/*Repository.kt` – `Auth`, `Calendar`, `Contact`, `Task`; they read from the offline cache and write through
  `OfflineSync`. `Subtasks.kt` mirrors the backend's subtask rules.
- `data/offline/` – offline mode: `OfflineData` (mirror + pending changes), `OfflineStore` (per-account cache on
  disk), `PendingOp` (queued changes, temp IDs), `OfflineSync` (transfers them when online).
- `data/local/` – "local mode" without a server: `LocalApi` implements the API on the local cache; `ICal.kt`,
  `VCard.kt`, `Birthdays.kt` are Kotlin counterparts of the backend modules.
- `data/store/` – DataStore: `SessionStore`, `SettingsStore`, `AppDataStore`.
- `sync/` – sync into Android's own calendar and contacts (SyncAdapter, account type in `res/xml/authenticator.xml`):
  `SyncServices`, `CalendarSyncer`, `ContactsSyncer`, `*Mapping`, `SyncController`, `SyncApi`.
- `reminders/ReminderNotifier.kt` – notifications from the local cache.
- `icon/DynamicLauncherIcon.kt` – launcher icon showing the day of month (icons generated by `tools/generate_day_icons.py`).
- `ui/` – `AppRoot.kt`, `navigation/` (`Routes.kt`, `NavGraph.kt`), `screens/` (one per screen), `viewmodels/`
  (one per screen, plus `common/AppViewModel.kt`), `calendar/`, `contacts/`, `event/`, `settings/`, `common/`,
  `theme/`.
- `util/` – `Dates`, `RRuleExpander`, `Recurrence`, `Reminders`, `EventLayout`, `Tasks`, `Contacts`, `ViewEvent`.
- Strings in `res/values/strings.xml` and `res/values-de/strings.xml` (`StringsTest` checks they match).
- Unit tests in `app/src/test/java/de/dave/synchaven/`.

## Things that must stay in sync

- API types/routes ↔ `frontend/src/api/schema.gen.ts` (`make check-api` in CI) ↔ Android `Models.kt` /
  `SyncHavenApi.kt` / `LocalApi.kt` (manual).
- Business rules duplicated in Kotlin: subtasks (`Subtasks.kt`), recurrence, reminders, iCal/vCard, birthdays.
- Translations: backend `crates/core/locales/`, frontend `src/locales/`, Android `res/values*/strings.xml` – always English and
  German.
- Data-changing schema additions ↔ `data_rev` triggers.
