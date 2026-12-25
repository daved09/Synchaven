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

The version lives only in `version.properties`; `backend/build.rs` turns it into `SYNCHAVEN_VERSION`, the Makefile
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

### Start-up and wiring

- `src/main.rs` – declares all modules, CLI subcommands (`healthcheck`, `openapi`, backup commands from
  `backup/cli.rs`), logging, then `Config::from_env` → `db::open_for_server` (a `Db`) → `AppState::new` → `server::serve`.
- `src/config.rs` – environment variables: `DATA_DIR`, `BIND_ADDR`, `STATIC_DIR`, `TOKEN_TTL_DAYS`,
  `ALLOW_REGISTRATION`, `CORS_ORIGINS`, `ADMIN_EMAILS`, `SUBSCRIPTIONS_ALLOW_PRIVATE`, `VAPID_SUBJECT`, `JWT_SECRET`.
- `src/state.rs` – `AppState` (cloned into every handler): `db` (a `Db`, see below), config, JWT keys, CardDAV auth cache, login
  throttle, Web Push, admin settings, log buffer, secret box (TOTP encryption), setup token, subscription fetcher.
- `src/server.rs` – the axum router (`/api`, `/dav`, SPA fallback), middleware (gzip, `ETag`s of the lists, see
  `routes::revalidate`, cache headers, security headers,
  language detection, 10 MiB body limit, tracing), starts the background tasks (`reminders::spawn`,
  `subscriptions::spawn`), graceful shutdown.

### Layers

A REST request goes **route handler → domain module → `db` module**:

1. `src/routes/*.rs` – thin axum handlers. Each one carries `#[utoipa::path(...)]`; `router()` in each file registers
   them via `utoipa_axum::routes!`, so the OpenAPI spec cannot drift from the real routes. `routes/mod.rs` merges
   all routers (`documented()`), serves `/api/openapi.json`, and contains `/info` and `/changes`.
2. Domain modules with the rules (no SQL):
   - `accounts/` – `sign_in.rs` (register/login), `profile.rs`, `two_factor.rs`, `app_passwords.rs`, `admin.rs`
     (user management); `mod.rs` holds email/password rules.
   - `tasks/` – `mod.rs` (operations used by the routes, owns the transactions), `rules.rs` (validation, recurrence,
     completion, order).
   - `contacts/` – same split: `mod.rs` (also `insert_contact`/`update_contact`, shared with CardDAV), `rules.rs`
     (validation, derived columns, ETags), `photo.rs` (scales large photos down before they are stored).
   - `events.rs` – validation of events (shared by REST, iCal import and subscriptions).
   - `subscriptions/` – subscribed calendars: `fetch.rs` (HTTP; refuses private/loopback addresses), `feed.rs` (parse),
     periodic background refresh.
   - `birthdays.rs` – derived birthday calendar from contacts.
   - `reminders.rs` – reminder validation, computing due reminders, background sender (uses `push.rs`).
3. `src/models/` – API responses and `…Input` types for calendars, events, tasks, users, with their conversion from
   the row types in `db`. Contact types live in `vcard/contact.rs`.
4. `src/db/` – **the only module that talks to the database** (the only one that may name `sqlx`): opening the DB,
   embedded migrations, all SQL and the `…Row` types. One file per area (`users`, `app_passwords`, `calendars`,
   `events`, `birthdays`, `contacts`, `tasks`, `subscriptions`, `push`, `settings`, `backup`); `types.rs` stores
   `Language`/`ViewMode` as text, `error.rs` has `DbError`.
   - `Db` is the connection pool. `Db::begin_write()` starts a write transaction (`BEGIN IMMEDIATE` – use it for
     every write transaction; `Db::begin_read()` for a consistent read). A `Tx` rolls back when dropped without
     `commit()`.
   - A db function takes `&Db` (single statement), `&mut Tx` (inside the caller's transaction) or
     `impl Into<Access>` (either; `by_ref()` to use it more than once).
   - Domain modules own the transaction boundaries and the rules; `db` does not call back into them. Where a
     store step needs domain logic (e.g. syncing a birthday event after saving a contact), the domain does it
     between two db calls.
   - Enforcement: `test/architecture.rs` fails if any file outside `src/db/` contains `sqlx`; `clippy.toml`
     (`disallowed-types`/`disallowed-methods`) flags sqlx types and `sqlx::query*` outside it (`make lint`).

### Cross-cutting modules

| File | Purpose |
|---|---|
| `auth.rs` | Argon2 hashing, JWT, the `AuthUser` extractor (add it as handler argument to require sign-in) |
| `error.rs` | `AppError` (`BadRequest`, `Unauthorized`, `Forbidden`, `NotFound`, `Conflict`, `TotpRequired`, `TotpInvalid`, `TooManyRequests`, `Internal`), `AppResult`, `ErrorBody`; `db::DbError` converts with `?` (no row → `NotFound`, else `Internal`) |
| `i18n.rs` + `locales/{en,de}.json` | Server texts (errors, import reports, default names) via `rust-i18n`; language from the request |
| `validate.rs` | Shared input checks (names, colours, …) |
| `recurrence.rs` | RRULE validation/expansion (crate `rrule`) |
| `time.rs` | Timestamp and time-zone helpers |
| `content_line.rs` | Line folding/escaping shared by iCal and vCard |
| `ical/` | `import.rs`, `export.rs`, `values.rs` – VEVENT import/export |
| `vcard/` | `line.rs`, `card.rs` (parse/write), `contact.rs` (API type), `edit.rs`, `import.rs` (incl. vCard 2.1) |
| `dav/` | CardDAV server: `mod.rs` (`handle` dispatches methods), `paths.rs`, `props.rs`, `query.rs`, `filter.rs`, `resource.rs`, `xml.rs`, `auth.rs` (Basic auth with app passwords, cached) |
| `push.rs` | Web Push with VAPID and aes128gcm |
| `totp.rs`, `crypto.rs` | TOTP codes; AES-GCM encryption of TOTP secrets |
| `backup/`, `export_crypto.rs` | JSON export/import of the whole DB (admin page and CLI; its SQL is in `db/backup.rs`), passphrase encryption |
| `settings.rs`, `setup.rs` | Admin-editable settings; first-account setup token |
| `throttle.rs`, `security_headers.rs`, `logs.rs` | Login throttling, CSP etc., in-memory log for the admin page |

### Database

SQLite, accessed only through `src/db/`. Migrations in `backend/migrations/NNNN_*.sql` (embedded at compile time,
applied on start). Add a new numbered file; never edit an existing one. Tables: `users`, `calendars`, `events`, `event_contacts`, `addressbooks`, `contacts`,
`task_lists`, `tasks`, `push_subscriptions`, `app_passwords`, `server_state`, `settings`.

`users.data_rev` (migration 0007) is a change counter maintained by **SQL triggers** on the data tables. New tables
or columns that clients display need matching triggers there, otherwise live sync will not notice the change and
the lists' `ETag`s stay the same, so browsers keep showing old data. Keep
the SQL in `db/` such that the triggers still fire (no `INSERT OR REPLACE`, which deletes and re-inserts the row).

### Tests

Tests are in `backend/test/`, not next to the code: each source module includes them with
`#[cfg(test)] #[path = "../test/<name>.rs"] mod tests;`. Integration tests over HTTP are in
`test/server.rs` + `test/server/*.rs` (helpers in `test/server/support.rs`; `openapi.rs` checks the spec).
`test/architecture.rs` checks that only `src/db/` uses `sqlx`. Tests may use their own SQL to set up or check data
(`Db::open_in_memory()`, `db.pool()`, both test-only).

### Adding a REST endpoint (checklist)

1. Handler with `#[utoipa::path]` in `routes/<area>.rs`, register it in that file's `router()`.
2. Logic in the domain module, SQL in `db/<area>.rs` (never in routes or domain modules), API types in `models/`
   (derive `ToSchema`).
3. New user-facing texts in `locales/en.json` and `locales/de.json`.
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
- `src/plugins/` – `vuetify.ts` (registers only the Vuetify components in use: add new ones there, directives too),
  `theme.ts` (dynamic Material 3 colours from a base colour).
- `src/locales/{en,de}.json` + `src/i18n.ts`; `scripts/check-i18n.mjs` fails the build when keys differ,
  `scripts/check-vuetify.mjs` when a `<v-…>` tag is not registered.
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
  `OfflineFiles` stores it: events, contacts and tasks in files of their own (`events-<n>.json`), only rewritten when
  changed; replacing `data.json`, which names them, is the commit point.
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
- Translations: backend `locales/`, frontend `src/locales/`, Android `res/values*/strings.xml` – always English and
  German.
- Data-changing schema additions ↔ `data_rev` triggers.
- Everything that touches the database ↔ `backend/src/db/` (no `sqlx` anywhere else; `test/architecture.rs`).
