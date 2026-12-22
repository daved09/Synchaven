# Graph Report - Synchaven  (2026-12-22)

## Corpus Check
- 387 files · ~233,509 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 101 file(s) not represented in the graph (top: .xml 82, (none) 8, .properties 4)
- WARNING: 101 of 488 files seen (21%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 5485 nodes · 15433 edges · 325 communities (154 shown, 171 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 581 edges (avg confidence: 0.83)
- Token cost: 225,544 input · 0 output

## Community Hubs (Navigation)
- Backend DB Repositories
- Backend Permission Checks
- Web Calendar Views
- Web Admin and Security UI
- Web Tasks UI
- Backend Account Management
- Backend Server Tests
- Web Event and Task Dialogs
- Android Remote API Client
- Android Local Data Formats
- Web Contacts Sidebar
- Web Contact Details
- Android Sync Settings UI
- Backend Events and iCal
- Web App Shell and Auth
- Android Local API
- Web API Client
- Android Calendar Month View
- Android Calendar ViewModel
- Backend Contacts and Tasks Routes
- Android Repositories and Session
- Android Edit Screens
- Web Settings and Push
- Android Offline Store
- Android Error Messages
- Android Repository API Calls
- Android vCard and Birthdays
- Web Calendar Reminders Dialog
- Android Calendar Screen
- Android Navigation and ViewModels
- Release CI Workflow
- Android Reminder Notifications
- Web Task Drag and Subtasks
- Android Tasks ViewModel
- Web Calendar View State
- Android Contact Editing
- Android Auth Repository
- Android Shared Components
- Android Contact Intents
- Backend Backup CLI
- calendars.rs cluster
- totp.rs cluster
- TaskViews.kt cluster
- TasksScreen.kt cluster
- auth.rs cluster
- CalendarDrawer.kt cluster
- Network.kt cluster
- Recurrence.kt cluster
- logs.rs cluster
- docker.yml cluster
- mod.rs cluster
- AppRoot.kt cluster
- OfflineDataTest.kt cluster
- filter.rs cluster
- package.json cluster
- SyncController.kt cluster
- OfflineSync.kt cluster
- fixtures.ts cluster
- SyncServices.kt cluster
- Reminders.kt cluster
- birthdays.rs cluster
- PendingOp.kt cluster
- props.rs cluster
- AdminLogs.vue cluster
- TaskOfflineTest.kt cluster
- security.rs cluster
- TaskRecurrenceTest.kt cluster
- SyncMappingTest.kt cluster
- CalendarSyncer.kt cluster
- reminders.rs cluster
- push.rs cluster
- ContactsSyncer.kt cluster
- import.rs cluster
- mod.rs cluster
- DynamicLauncherIcon.kt cluster
- auth.rs cluster
- auth.rs cluster
- ContactMapping.kt cluster
- line.rs cluster
- export_crypto.rs cluster
- ICal.kt cluster
- recurrence.rs cluster
- calendar-month.png cluster
- CalendarList.vue cluster
- SyncAccount.kt cluster
- vcard.rs cluster
- config.rs cluster
- server.rs cluster
- system.rs cluster
- push.rs cluster
- throttle.rs cluster
- contact.rs cluster
- generate_day_icons.py cluster
- resource.rs cluster
- tasks.rs cluster
- crypto.rs cluster
- RRuleExpander.kt cluster
- SettingsStore.kt cluster
- edit.rs cluster
- setup.rs cluster
- AdminOverview.vue cluster
- ci.yml cluster
- RRuleExpanderTest.kt cluster
- xml.rs cluster
- server.mjs cluster
- tsconfig.json cluster
- StringsTest.kt cluster
- auth.rs cluster
- events.rs cluster
- export_crypto.rs cluster
- recurrence.rs cluster
- mod.rs cluster
- paths.rs cluster
- tasks.rs cluster
- fetch.rs cluster
- card.rs cluster
- docker-compose.yml cluster
- query.rs cluster
- calendars.rs cluster
- users.rs cluster
- settings.rs cluster
- mod.rs cluster
- export.rs cluster
- security_headers.rs cluster
- fetch.rs cluster
- subscriptions.rs cluster
- code-structure.md cluster
- tsconfig.json cluster
- check-i18n.mjs cluster
- ci.yml cluster
- TaskOrderTest.kt cluster
- fetch.rs cluster
- reminders.rs cluster
- time.rs cluster
- package.json cluster
- android.yml cluster
- ci.yml cluster
- i18n.rs cluster
- API.md cluster
- code-structure.md cluster
- gradlew cluster
- users.rs cluster
- API.md cluster
- constants.mjs cluster
- app-icon-any.svg cluster
- sw.js cluster
- ci.yml cluster
- ServerUrlTest.kt cluster
- reminders.rs cluster
- changes.rs cluster
- README.md cluster
- CalendarKindTest.kt cluster
- README.md cluster
- API.md cluster
- android.yml cluster
- README.md cluster
- EventEditScreen.kt cluster
- UpdateMeResponseTest.kt cluster
- fetch.rs cluster
- build.sh cluster
- favicon.ts cluster
- android.yml cluster
- android.yml cluster
- fetch.rs cluster
- content_line.rs cluster
- generate-icons.sh cluster
- types.rs cluster
- entrypoint.sh cluster
- API.md cluster
- contacts.spec.ts cluster
- Cargo.toml
- README.md
- README.md
- README.md

## God Nodes (most connected - your core abstractions)
1. `AppResult` - 216 edges
2. `DbResult` - 163 edges
3. `AppState` - 155 edges
4. `Access` - 129 edges
5. `Task` - 112 edges
6. `t` - 111 edges
7. `Db` - 101 edges
8. `LocalApi` - 85 edges
9. `AuthUser` - 85 edges
10. `Tx` - 67 edges

## Surprising Connections (you probably didn't know these)
- `Web UI HTML Entry (index.html)` --implements--> `Vue 3 Web UI (Vuetify, Material 3)`  [INFERRED]
  frontend/index.html → README.md
- `splits_outside_quotes()` --calls--> `split_unquoted()`  [INFERRED]
  backend/test/content_line.rs → backend/src/content_line.rs
- `etag_preconditions()` --calls--> `preconditions_ok()`  [INFERRED]
  backend/test/dav.rs → backend/src/dav/paths.rs
- `tokens_of_older_versions_count_from_the_start_of_their_second()` --calls--> `encode()`  [INFERRED]
  backend/test/auth.rs → backend/src/hex.rs
- `vapid_jwt_verifies()` --calls--> `random_secret()`  [INFERRED]
  backend/test/push.rs → backend/src/push.rs

## Import Cycles
- 1-file cycle: `backend/src/i18n.rs -> backend/src/i18n.rs`
- 2-file cycle: `backend/src/accounts/mod.rs -> backend/src/accounts/sign_in.rs -> backend/src/accounts/mod.rs`
- 2-file cycle: `backend/src/auth.rs -> backend/src/state.rs -> backend/src/auth.rs`
- 2-file cycle: `backend/src/error.rs -> backend/src/i18n.rs -> backend/src/error.rs`
- 2-file cycle: `backend/src/state.rs -> backend/src/subscriptions/mod.rs -> backend/src/state.rs`
- 2-file cycle: `backend/src/state.rs -> backend/src/totp.rs -> backend/src/state.rs`
- 2-file cycle: `backend/src/backup/cli.rs -> backend/src/backup/mod.rs -> backend/src/backup/cli.rs`
- 2-file cycle: `backend/src/dav/mod.rs -> backend/src/dav/props.rs -> backend/src/dav/mod.rs`
- 2-file cycle: `backend/src/dav/mod.rs -> backend/src/state.rs -> backend/src/dav/mod.rs`
- 2-file cycle: `backend/src/vcard/contact.rs -> backend/src/vcard/edit.rs -> backend/src/vcard/contact.rs`
- 2-file cycle: `backend/src/models/events.rs -> backend/src/reminders.rs -> backend/src/models/events.rs`
- 3-file cycle: `backend/src/models/events.rs -> backend/src/reminders.rs -> backend/src/recurrence.rs -> backend/src/models/events.rs`
- 3-file cycle: `backend/src/dav/auth.rs -> backend/src/state.rs -> backend/src/dav/mod.rs -> backend/src/dav/auth.rs`
- 4-file cycle: `backend/src/db/events.rs -> backend/src/events.rs -> backend/src/recurrence.rs -> backend/src/models/events.rs -> backend/src/db/events.rs`
- 4-file cycle: `backend/src/db/events.rs -> backend/src/events.rs -> backend/src/reminders.rs -> backend/src/models/events.rs -> backend/src/db/events.rs`
- 4-file cycle: `backend/src/dav/auth.rs -> backend/src/state.rs -> backend/src/dav/mod.rs -> backend/src/dav/props.rs -> backend/src/dav/auth.rs`
- 5-file cycle: `backend/src/birthdays.rs -> backend/src/db/birthdays.rs -> backend/src/db/events.rs -> backend/src/events.rs -> backend/src/reminders.rs -> backend/src/birthdays.rs`
- 5-file cycle: `backend/src/db/events.rs -> backend/src/events.rs -> backend/src/reminders.rs -> backend/src/recurrence.rs -> backend/src/models/events.rs -> backend/src/db/events.rs`
- 5-file cycle: `backend/src/dav/mod.rs -> backend/src/dav/xml.rs -> backend/src/models/events.rs -> backend/src/reminders.rs -> backend/src/state.rs -> backend/src/dav/mod.rs`
- 5-file cycle: `backend/src/events.rs -> backend/src/reminders.rs -> backend/src/state.rs -> backend/src/subscriptions/mod.rs -> backend/src/subscriptions/feed.rs -> backend/src/events.rs`

## Hyperedges (group relationships)
- **Authentication mechanisms (JWT, TOTP, app passwords, throttling)** — docs_api_jwt_bearer_auth, docs_api_totp, docs_api_app_passwords, docs_api_login_throttling [INFERRED 0.85]
- **Backend request path route -> domain -> db** — docs_code_structure_routes, docs_code_structure_domain_modules, docs_code_structure_db_module, docs_code_structure_architecture_test [EXTRACTED 1.00]
- **Live change detection across clients** — docs_code_structure_data_rev_triggers, docs_api_changes_endpoint, docs_code_structure_live_sync [INFERRED 0.95]
- **Calendar, Tasks and Contacts views share one app shell with app switcher** — docs_screenshots_calendar_month_month_view, docs_screenshots_tasks_tasks_board, docs_screenshots_contacts_contacts_view, docs_screenshots_tasks_app_switcher [INFERRED 0.85]
- **Calendar view modes (month, week, mobile agenda)** — docs_screenshots_calendar_month_month_view, docs_screenshots_calendar_week_week_view, docs_screenshots_mobile_agenda_view [INFERRED 0.95]
- **Synchaven purple calendar app icon set** — frontend_icons_app_icon_any, frontend_icons_app_icon_ios, frontend_icons_app_icon_maskable, frontend_public_favicon, frontend_public_apple_touch_icon, frontend_public_icon_192, frontend_public_icon_512, frontend_public_icon_maskable_512 [INFERRED 0.95]

## Communities (325 total, 171 thin omitted)

### Community 0 - "Backend DB Repositories"
Cohesion: 0.03
Nodes (145): revoke_all(), import_rows(), count(), delete(), find_by_hash(), insert(), list(), revoke_all() (+137 more)

### Community 1 - "Backend Permission Checks"
Cohesion: 0.05
Nodes (97): check(), create(), delete(), list(), require_password(), require_password_and_code(), disable(), enable() (+89 more)

### Community 2 - "Web Calendar Views"
Cohesion: 0.04
Nodes (106): ViewEvent, emit, filtered, groups, props, timeText(), today, dragX (+98 more)

### Community 3 - "Web Admin and Security UI"
Cohesion: 0.03
Nodes (95): auth, busy, confirm, exportCode, exportError, exportForm, exportOpen, exportPassword (+87 more)

### Community 4 - "Web Tasks UI"
Cohesion: 0.03
Nodes (89): Task, TaskList, TaskSortBy, dialogOpen, editing, emit, notify, { removeList: remove } (+81 more)

### Community 5 - "Backend Account Management"
Cohesion: 0.04
Nodes (48): AdminUpdate, sign_out_everywhere(), update_by_admin(), MAX_NAME_CHARS, MAX_PER_ACCOUNT, NewAppPassword, ARGON2_SLOTS, check_password() (+40 more)

### Community 6 - "Backend Server Tests"
Cohesion: 0.05
Nodes (65): account_changes_and_their_consequences(), admin(), export_needs_the_password(), only_administrators_get_in(), app_passwords(), first_account_needs_the_setup_token(), login(), profile_changes() (+57 more)

### Community 7 - "Web Event and Task Dialogs"
Cohesion: 0.03
Nodes (96): pages, allDay, anchored, anchoredProps, calendarDefaults, calendarId, calendarItems, calendars (+88 more)

### Community 8 - "Android Remote API Client"
Cohesion: 0.05
Nodes (18): SessionApi, SyncHavenApi, AddressBookInput, ApiErrorBody, CalendarInput, ClearCompletedResult, CompletedRequest, ContactImportResult (+10 more)

### Community 9 - "Android Local Data Formats"
Cohesion: 0.07
Nodes (35): Calendar, CalendarKind, BIRTHDAYS, DEFAULT, SUBSCRIPTION, Occurrence, Task, cleanContactIds() (+27 more)

### Community 10 - "Web Contacts Sidebar"
Cohesion: 0.03
Nodes (69): writesPending(), contacts, description, formRef, name, notify, open, props (+61 more)

### Community 11 - "Web Contact Details"
Cohesion: 0.04
Nodes (73): ContactData, PostalAddress, TypedValue, bookName, c, contacts, empty, job (+65 more)

### Community 12 - "Android Sync Settings UI"
Cohesion: 0.05
Nodes (15): hasPermissions(), KindSyncState, SyncState, appViewModel(), BannerRow(), OfflineBanner(), CleartextWarning(), LoginScreen() (+7 more)

### Community 13 - "Backend Events and iCal"
Cohesion: 0.06
Nodes (37): EventRow, find_by_uid(), for_reminders(), in_range(), LINKED_CONTACTS, of_calendar(), of_calendar_for_export(), owned() (+29 more)

### Community 14 - "Web App Shell and Auth"
Cohesion: 0.03
Nodes (66): ViewMode, media, notify, { settings }, systemDark, theme, accountLanguage, email (+58 more)

### Community 16 - "Web API Client"
Cohesion: 0.05
Nodes (65): api, ApiError, checksCredentials(), getToken(), onUnauthorized(), Options, request(), setToken() (+57 more)

### Community 17 - "Android Calendar Month View"
Cohesion: 0.06
Nodes (17): DayNumber(), EventChip(), MonthView(), WeekRow(), AllDayRow(), LetterFastScroller(), isoWeek(), shortName() (+9 more)

### Community 18 - "Android Calendar ViewModel"
Cohesion: 0.06
Nodes (31): ViewMode, DAY, LIST, MONTH, WEEK, CalendarPosition, CalendarUiState, CalendarViewModel (+23 more)

### Community 19 - "Backend Contacts and Tasks Routes"
Cohesion: 0.10
Nodes (43): AuthUser, AddressBook, AddressBookInput, CategoryInput, CategoryUpdate, Contact, ContactImportResult, create() (+35 more)

### Community 20 - "Android Repositories and Session"
Cohesion: 0.05
Nodes (17): clientId(), isLocalId(), newLocalId(), AppDataStore, Session, SessionState, Loading, LoggedIn (+9 more)

### Community 21 - "Android Edit Screens"
Cohesion: 0.08
Nodes (20): CalendarDialog(), DatePickerModal(), TimePickerModal(), RadioRow(), RecurrenceEditor(), CustomReminderDialog(), ReminderEditor(), AddressEditor() (+12 more)

### Community 22 - "Web Settings and Push"
Cohesion: 0.05
Nodes (56): vue-router@^4.6.5, setUnauthorizedHandler(), auth, calendars, contacts, events, initials, logout() (+48 more)

### Community 23 - "Android Offline Store"
Cohesion: 0.05
Nodes (8): FileAccessException, FileTransfer, OfflineStore, CachedPhoto, AppContainer, SyncHavenApp, ContactDetailUiState, ContactDetailViewModel

### Community 24 - "Android Error Messages"
Cohesion: 0.06
Nodes (31): isLocalNetworkDenied(), userMessage(), UiMessage, UiMessages, CategoryCount, ContactGroup, ContactsUiState, ContactsViewModel (+23 more)

### Community 25 - "Android Repository API Calls"
Cohesion: 0.11
Nodes (4): apiCall(), CalendarRepository, ContactRepository, AddressBook

### Community 26 - "Android vCard and Birthdays"
Cohesion: 0.10
Nodes (5): Birthdays, VCard, Card, Line, LocalFormatsTest

### Community 27 - "Web Calendar Reminders Dialog"
Cohesion: 0.05
Nodes (47): allDayDefaults, calendars, color, defaults, description, formRef, HOLIDAYS, isSubscription (+39 more)

### Community 28 - "Android Calendar Screen"
Cohesion: 0.06
Nodes (13): AgendaItem(), AgendaView(), rememberSharedTimeGridOffset(), rememberSyncedTimeGridScroll(), TimedEvent(), TimeGridView(), SyncHavenNavGraph(), CalendarContent() (+5 more)

### Community 29 - "Android Navigation and ViewModels"
Cohesion: 0.05
Nodes (10): ApiException, ContactDetailRoute, ContactEditRoute, EventEditRoute, EventEditUiState, EventEditViewModel, LoginUiState, LoginViewModel (+2 more)

### Community 30 - "Release CI Workflow"
Cohesion: 0.05
Nodes (46): needs, secrets, uses, concurrency, cancel-in-progress, group, needs, uses (+38 more)

### Community 31 - "Android Reminder Notifications"
Cohesion: 0.10
Nodes (7): ReminderNotifier, Reminders, Due, InvalidRemindersException, TaskDue, remindersField(), RemindersTest

### Community 32 - "Web Task Drag and Subtasks"
Cohesion: 0.08
Nodes (40): adding, beginDrag(), completed, draggable(), emit, endDrag(), endPress(), ghost (+32 more)

### Community 33 - "Android Tasks ViewModel"
Cohesion: 0.11
Nodes (4): TaskRepository, TasksViewModel, localToAllDay(), completedMessage()

### Community 34 - "Web Calendar View State"
Cohesion: 0.05
Nodes (37): EventPreset, VIEW_MODES, draftEvent(), auth, calendarItems, calendars, detailsOpen, draft (+29 more)

### Community 35 - "Android Contact Editing"
Cohesion: 0.08
Nodes (14): Contact, TypedValue, ContactEditUiState, ContactEditViewModel, TypedField, EMAILS, PHONES, URLS (+6 more)

### Community 36 - "Android Auth Repository"
Cohesion: 0.10
Nodes (7): AuthRepository, AuthResponse, LoginRequest, RegisterRequest, ServerInfo, UpdateMeRequest, User

### Community 37 - "Android Shared Components"
Cohesion: 0.07
Nodes (13): ColorSwatches(), ErrorBox(), LoadingBox(), MainBottomBar(), MainTab, CALENDAR, CONTACTS, TASKS (+5 more)

### Community 38 - "Android Contact Intents"
Cohesion: 0.08
Nodes (15): Avatar(), dial(), launch(), sendEmail(), sendSms(), ContactAction(), ContactPickerDialog(), EventContactList() (+7 more)

### Community 39 - "Backend Backup CLI"
Cohesion: 0.09
Nodes (28): cli_passphrase(), export_cli(), import_cli(), PASSPHRASE_ENV, run_cli(), USAGE, crate::error::AppError, decrypt_secrets() (+20 more)

### Community 40 - "calendars.rs cluster"
Cohesion: 0.11
Nodes (28): all_of_user(), CalendarRow, insert(), insert_subscription(), NewCalendar, NewSubscription, of_user(), owned() (+20 more)

### Community 41 - "totp.rs cluster"
Cohesion: 0.08
Nodes (35): as_totp(), AttemptLimiter, BASE32, base32_decode(), base32_encode(), CODE_ALPHABET, code_at(), current_step() (+27 more)

### Community 42 - "TaskViews.kt cluster"
Cohesion: 0.09
Nodes (14): DetailRow(), EventDetailsSheet(), DetailLine(), longDue(), SubtaskSection(), TaskCheckIcon(), taskDecoration(), TaskDetailsSheet() (+6 more)

### Community 43 - "TasksScreen.kt cluster"
Cohesion: 0.09
Nodes (7): CenteredText(), reorderable(), TaskDrag, TaskListContent(), TaskReorder, TaskRow(), TasksUiState

### Community 44 - "auth.rs cluster"
Cohesion: 0.12
Nodes (25): load(), verify_password(), verify_unknown_account(), register(), Registration, registration_open(), sign_in(), touch_login() (+17 more)

### Community 45 - "CalendarDrawer.kt cluster"
Cohesion: 0.09
Nodes (12): CalendarAction, DELETE, EDIT, EXPORT, IMPORT, CalendarDrawer(), CalendarItem(), MenuItem() (+4 more)

### Community 46 - "Network.kt cluster"
Cohesion: 0.12
Nodes (9): InvalidServerUrlException, LanguageInterceptor, NetworkFactory, NoServerConfiguredException, rebaseUrl(), ServerInterceptor, AccountInterceptor, syncApi() (+1 more)

### Community 47 - "Recurrence.kt cluster"
Cohesion: 0.11
Nodes (27): buildRRule(), code(), dayFromCode(), describeRRule(), emptyRecurrence(), EndMode, COUNT, NEVER (+19 more)

### Community 48 - "logs.rs cluster"
Cohesion: 0.08
Nodes (16): CAPACITY, Inner, LogBuffer, LogEntry, LogLevel, Debug, Error, Info (+8 more)

### Community 49 - "docker.yml cluster"
Cohesion: 0.06
Nodes (35): LATEST_INPUT, runs-on, steps, latest, jobs, image, default, description (+27 more)

### Community 50 - "mod.rs cluster"
Cohesion: 0.09
Nodes (13): AppError, DbError, Access<'a>, Handle, Borrowed, Pooled, MIGRATOR, open_for_cli() (+5 more)

### Community 51 - "AppRoot.kt cluster"
Cohesion: 0.10
Nodes (7): AppRoot(), NotificationOnboarding(), SessionNavigationEffect(), needsLocalNetworkPermission(), rememberLocalNetworkPermissionRequest(), Hint(), NotificationSection()

### Community 52 - "OfflineDataTest.kt cluster"
Cohesion: 0.14
Nodes (5): CalEvent, birthYear(), OfflineData, toLocalContact(), OfflineDataTest

### Community 53 - "filter.rs cluster"
Cohesion: 0.11
Nodes (18): all_of(), Collation, AsciiCasemap, Octet, UnicodeCasemap, Filter, MatchType, Contains (+10 more)

### Community 54 - "package.json cluster"
Cohesion: 0.08
Nodes (31): dependencies, @fontsource/roboto@^5.3.0, @material/material-color-utilities@^0.4.0, @mdi/font@^7.4.47, pinia@^3.0.4, vue@^3.5.46, vue-i18n@^11.4.23, vuetify@^3.13.8 (+23 more)

### Community 55 - "SyncController.kt cluster"
Cohesion: 0.13
Nodes (6): Keys, SyncKind, CALENDAR, CONTACTS, SyncController, SyncOnboarding()

### Community 56 - "OfflineSync.kt cluster"
Cohesion: 0.10
Nodes (6): isOfflineError(), OfflineStatus, OfflineSync, FlushResult, resolve(), OfflineStatusViewModel

### Community 57 - "fixtures.ts cluster"
Cohesion: 0.15
Nodes (15): adminToken(), berlinDate(), createEvent(), firstId(), Fixtures, openCalendar(), registerUser(), signInAs() (+7 more)

### Community 58 - "SyncServices.kt cluster"
Cohesion: 0.14
Nodes (6): Authenticator, AuthenticatorService, CalendarSyncService, ContactsSyncService, isCancellation(), SyncAdapter

### Community 59 - "Reminders.kt cluster"
Cohesion: 0.08
Nodes (3): ReminderReceiver, effectiveReminders(), ReminderFieldSerializer

### Community 60 - "birthdays.rs cluster"
Cohesion: 0.12
Nodes (19): COLOR, description_for(), ensure_calendar(), KIND, NO_YEAR, occurrence_title(), parse(), rrule_for() (+11 more)

### Community 61 - "PendingOp.kt cluster"
Cohesion: 0.18
Nodes (26): enqueue(), isContactOp(), isEventOp(), isTaskOp(), linksContact(), merge(), PendingOp, AddExdate (+18 more)

### Community 62 - "props.rs cluster"
Cohesion: 0.11
Nodes (19): DavUser, http_date(), parse_propfind(), PropReq, All, Props, Res, Book (+11 more)

### Community 63 - "AdminLogs.vue cluster"
Cohesion: 0.08
Nodes (26): LogEntry, LogLevel, atBottom(), box, capacity, clear(), counts, dateFmt (+18 more)

### Community 64 - "TaskOfflineTest.kt cluster"
Cohesion: 0.17
Nodes (4): TaskList, TaskListInput, TaskData, TaskOfflineTest

### Community 65 - "security.rs cluster"
Cohesion: 0.15
Nodes (19): AppPasswordRow, AppPassword, create_app_password(), CreateAppPasswordInput, delete_app_password(), disable(), enable(), EnableInput (+11 more)

### Community 66 - "TaskRecurrenceTest.kt cluster"
Cohesion: 0.16
Nodes (3): TaskInput, SubtasksTest, TaskRecurrenceTest

### Community 67 - "SyncMappingTest.kt cluster"
Cohesion: 0.14
Nodes (12): androidEventEnd(), AndroidEventTimes, apiTime(), formatExdates(), parseColor(), parseDurationMillis(), parseExdates(), sha1() (+4 more)

### Community 68 - "CalendarSyncer.kt cluster"
Cohesion: 0.16
Nodes (3): CalendarSyncer, LocalCalendar, LocalEvent

### Community 69 - "reminders.rs cluster"
Cohesion: 0.16
Nodes (20): checkpoint(), CHECKPOINT_KEY, DEFAULT_ALL_DAY, DEFAULT_TIMED, deliver(), Due, due(), INTERVAL (+12 more)

### Community 70 - "push.rs cluster"
Cohesion: 0.11
Nodes (11): encrypt(), hkdf_expand(), MAX_PAYLOAD, Outcome, Gone, Sent, random_salt(), random_secret() (+3 more)

### Community 71 - "ContactsSyncer.kt cluster"
Cohesion: 0.18
Nodes (4): Batch, ContactsSyncer, LocalContact, LocalGroup

### Community 72 - "import.rs cluster"
Cohesion: 0.16
Nodes (15): unescape(), AppError, Builder, calendar_property(), parse(), parse_prop(), ParsedEvent, ParseError (+7 more)

### Community 73 - "mod.rs cluster"
Cohesion: 0.12
Nodes (11): router(), TAG, api_router(), ApiDoc, BearerAuth, changes(), DataRevision, documented() (+3 more)

### Community 74 - "DynamicLauncherIcon.kt cluster"
Cohesion: 0.14
Nodes (3): DayChangeReceiver, DynamicLauncherIcon, MainActivity

### Community 75 - "auth.rs cluster"
Cohesion: 0.09
Nodes (5): AuthCache, text_type!, DIGITS, encode(), encodes_lowercase_two_digits_per_byte()

### Community 76 - "auth.rs cluster"
Cohesion: 0.08
Nodes (6): SECRET, tokens_of_older_versions_count_from_the_start_of_their_second(), vapid_jwt_verifies(), compares_tokens(), colors_are_upper_case_hex(), like_patterns_escape_wildcards()

### Community 77 - "ContactMapping.kt cluster"
Cohesion: 0.16
Nodes (12): AndroidType, custom(), emailTypeFromAndroid(), emailTypeToAndroid(), formatAddress(), normalizeBirthday(), phoneTypeFromAndroid(), phoneTypeToAndroid() (+4 more)

### Community 78 - "line.rs cluster"
Cohesion: 0.12
Nodes (13): fold(), split_unquoted(), decode_charset(), normalize_import(), qp_decode(), STRUCTURED, TEXT, components() (+5 more)

### Community 79 - "export_crypto.rs cluster"
Cohesion: 0.11
Nodes (17): ALGORITHM, decrypt(), encrypt(), encrypt_with_cost(), Encrypted, FORMAT, FORMAT_VERSION, ITERATIONS (+9 more)

### Community 80 - "ICal.kt cluster"
Cohesion: 0.18
Nodes (5): ICal, Builder, DtValue, ParsedEvent, Prop

### Community 81 - "recurrence.rs cluster"
Cohesion: 0.17
Nodes (12): AppError, build(), dtstart(), END_OF_DAY, MAX_OCCURRENCES, MAX_TASK_STEPS, normalize(), normalize_until() (+4 more)

### Community 82 - "calendar-month.png cluster"
Cohesion: 0.10
Nodes (23): Birthdays Calendar (from contacts), My Calendars Sidebar (Birthdays, Personal, Sports, Work, Tasks), Sidebar Mini Month Picker, Calendar Month View, Multi-day Event Bars, Tasks Shown as Calendar Items, All-day Row, Per-calendar Color Coding (+15 more)

### Community 83 - "CalendarList.vue cluster"
Cohesion: 0.10
Nodes (19): reload(), calendars, confirm, dialogOpen, editing, events, exportIcs(), importIcs() (+11 more)

### Community 85 - "vcard.rs cluster"
Cohesion: 0.17
Nodes (14): parse_cards(), extract(), search_text(), apple_birthday_without_year(), categories(), create_roundtrip(), custom_label_and_removal(), edit_keeps_unknown_fields() (+6 more)

### Community 86 - "config.rs cluster"
Cohesion: 0.12
Nodes (9): open(), Config, data_dir_from_env(), env_or(), load_or_create_secret(), write_private(), only_the_db_module_uses_sqlx(), rust_files() (+1 more)

### Community 87 - "server.rs cluster"
Cohesion: 0.12
Nodes (10): init_logging(), openapi_json(), run_server(), cache_headers(), cors(), healthcheck(), router(), serve() (+2 more)

### Community 88 - "system.rs cluster"
Cohesion: 0.23
Nodes (13): AdminConfig, AdminCounts, AdminLogs, AdminOverview, clear_logs(), get_settings(), logs(), LogsQuery (+5 more)

### Community 89 - "push.rs cluster"
Cohesion: 0.19
Nodes (15): EndpointInput, Keys, public_key(), PushPublicKey, PushTestResult, router(), subscribe(), SubscribeInput (+7 more)

### Community 90 - "throttle.rs cluster"
Cohesion: 0.12
Nodes (10): BASE_DELAY, Entry, FORGET_AFTER, FREE_ATTEMPTS, key(), MAX_DELAY, minutes(), PRUNE_ABOVE (+2 more)

### Community 91 - "contact.rs cluster"
Cohesion: 0.20
Nodes (12): Address, address(), clean_categories(), ContactData, entry_type(), label_type(), normalize_bday(), normalize_kind() (+4 more)

### Community 92 - "generate_day_icons.py cluster"
Cohesion: 0.19
Nodes (10): adaptive(), calendar_colored(), calendar_mono(), digits(), fmt(), grid(), main(), rings() (+2 more)

### Community 93 - "resource.rs cluster"
Cohesion: 0.26
Nodes (13): handle_inner(), Ctx, book_props(), BookProps, delete_book(), delete_object(), etag_header(), find_row() (+5 more)

### Community 94 - "tasks.rs cluster"
Cohesion: 0.17
Nodes (12): validate_task(), all_day_due_is_midnight_utc(), completed_at_is_kept_while_completed(), empty_title_is_rejected(), input(), kept_recurrence_is_dropped_without_due_date(), list_sort_by_is_validated(), recurrence_is_normalized_and_needs_a_due_date() (+4 more)

### Community 95 - "crypto.rs cluster"
Cohesion: 0.15
Nodes (8): encrypt_plaintext(), is_encrypted(), KEY_ENV, KEY_FILE, MIN_KEY_LEN, NONCE_LEN, PREFIX, SecretBox

### Community 96 - "RRuleExpander.kt cluster"
Cohesion: 0.25
Nodes (8): RRuleExpander, Freq, DAILY, MONTHLY, WEEKLY, YEARLY, Rule, WeekdayNum

### Community 97 - "SettingsStore.kt cluster"
Cohesion: 0.13
Nodes (7): ThemeMode, DARK, LIGHT, SYSTEM, onColor(), supportsDynamicColor(), SyncHavenTheme()

### Community 99 - "edit.rs cluster"
Cohesion: 0.29
Nodes (11): escape(), apply(), create(), is_known(), KNOWN_OTHER, replace_multi(), rev_value(), set_photo() (+3 more)

### Community 100 - "setup.rs cluster"
Cohesion: 0.18
Nodes (7): announce(), ENV, FILE, from_env(), MIN_LEN, same(), Setup

### Community 101 - "AdminOverview.vue cluster"
Cohesion: 0.16
Nodes (14): data, load(), loading, nf, notify, since(), tiles, update (+6 more)

### Community 102 - "ci.yml cluster"
Cohesion: 0.16
Nodes (17): defaults, runs-on, steps, defaults, runs-on, steps, run, defaults (+9 more)

### Community 104 - "xml.rs cluster"
Cohesion: 0.20
Nodes (4): esc(), Multistatus, precondition(), xml_response()

### Community 105 - "server.mjs cluster"
Cohesion: 0.14
Nodes (11): E2E_PORT, backend, child, dataDir, env, frontend, here, staticDir (+3 more)

### Community 106 - "tsconfig.json cluster"
Cohesion: 0.13
Nodes (14): compilerOptions, isolatedModules, jsx, lib, module, moduleResolution, noEmit, paths (+6 more)

### Community 108 - "auth.rs cluster"
Cohesion: 0.21
Nodes (8): AUTH_TTL, authenticate(), DavAuth, Denied, Throttled, User, too_many_attempts(), unauthorized()

### Community 109 - "events.rs cluster"
Cohesion: 0.34
Nodes (13): clean_contact_ids(), contact_ids_are_trimmed_and_deduplicated_in_order(), db(), deleting_the_contact_or_the_event_removes_the_link(), event(), ids(), linking_counts_as_a_change_of_the_owner(), links_are_replaced_and_keep_their_order() (+5 more)

### Community 110 - "export_crypto.rs cluster"
Cohesion: 0.21
Nodes (12): AppError, check_passphrase(), PassphraseError, TooShort, changed_parameters_fail(), enc(), excessive_cost_is_rejected(), EXPORT (+4 more)

### Community 111 - "recurrence.rs cluster"
Cohesion: 0.27
Nodes (10): next_task_due(), all_day_today_follows_the_time_zone(), count_is_reduced_and_series_ends(), event(), exdates_and_range(), overdue_all_day_task_jumps_past_today(), task_done_early_moves_one_step(), timed_task_keeps_local_time_and_next_is_after_now() (+2 more)

### Community 112 - "mod.rs cluster"
Cohesion: 0.19
Nodes (8): events_of(), feed_name(), MAX_EVENTS, Feed, CHECK_EVERY, KIND, REFRESH_EVERY, RETRY_AFTER

### Community 114 - "paths.rs cluster"
Cohesion: 0.23
Nodes (10): depth(), parse_target(), preconditions_ok(), Target, Book, Home, Object, Principal (+2 more)

### Community 115 - "tasks.rs cluster"
Cohesion: 0.23
Nodes (7): Task, TaskInput, TaskList, TaskListInput, TaskSortBy, Due, Manual

### Community 116 - "fetch.rs cluster"
Cohesion: 0.19
Nodes (7): is_public(), is_public_v4(), MAX_BYTES, MAX_REDIRECTS, MAX_URL_LEN, TIMEOUT, private_addresses_are_not_public()

### Community 118 - "docker-compose.yml cluster"
Cohesion: 0.15
Nodes (12): ALLOW_REGISTRATION, TOKEN_TTL_DAYS, services, Synchaven, container_name, environment, image, ports (+4 more)

### Community 119 - "query.rs cluster"
Cohesion: 0.35
Nodes (7): percent_decode(), find_object(), list_objects(), propfind(), report(), parse_xml(), parses_multiget_with_entities()

### Community 120 - "calendars.rs cluster"
Cohesion: 0.20
Nodes (8): Calendar, CalendarInput, CalendarKind, Birthdays, Default, Subscription, effective(), from_json()

### Community 121 - "users.rs cluster"
Cohesion: 0.23
Nodes (6): User, ViewMode, Day, List, Month, Week

### Community 122 - "settings.rs cluster"
Cohesion: 0.29
Nodes (5): KEY_ALLOW_REGISTRATION, KEY_TOKEN_TTL_DAYS, Settings, SettingsStore, TOKEN_TTL_RANGE

### Community 123 - "mod.rs cluster"
Cohesion: 0.27
Nodes (5): handle(), MAX_BODY, MAX_VCARD, options(), well_known()

### Community 124 - "export.rs cluster"
Cohesion: 0.35
Nodes (5): dt_prop(), export(), export_rrule(), fmt_utc(), trigger()

### Community 125 - "security_headers.rs cluster"
Cohesion: 0.22
Nodes (4): apply(), CSP, HEADERS, layer()

### Community 126 - "fetch.rs cluster"
Cohesion: 0.22
Nodes (5): classify(), Fetcher, Status, literal_allowed(), ip_literals_are_checked_without_resolver()

### Community 127 - "subscriptions.rs cluster"
Cohesion: 0.20
Nodes (7): normalize_url(), a_page_is_not_a_calendar(), events_of_a_feed(), FEED, feed_name_comes_from_the_calendar(), fetching_a_private_address_is_blocked(), webcal_becomes_https_and_other_schemes_are_refused()

### Community 128 - "code-structure.md cluster"
Cohesion: 0.20
Nodes (9): AppState, Architecture Test (test/architecture.rs), db Module (sole sqlx user), Domain Modules (accounts, tasks, contacts, events, subscriptions, birthdays, reminders), Route Handlers (src/routes), utoipa OpenAPI Route Registration, Birthday Calendar, Contacts and Address Books (+1 more)

### Community 129 - "tsconfig.json cluster"
Cohesion: 0.18
Nodes (10): compilerOptions, allowJs, module, moduleResolution, noEmit, skipLibCheck, strict, target (+2 more)

### Community 130 - "check-i18n.mjs cluster"
Cohesion: 0.20
Nodes (8): [base, ...others], files(), flatten(), localeDir, locales, prefixes, problems, used

### Community 131 - "ci.yml cluster"
Cohesion: 0.18
Nodes (11): with, cache, cache-dependency-path, components, distribution, java-version, name, node-version (+3 more)

### Community 133 - "fetch.rs cluster"
Cohesion: 0.20
Nodes (8): FetchError, Blocked, InvalidUrl, NotCalendar, Timeout, TooLarge, TooManyEvents, Unreachable

### Community 134 - "reminders.rs cluster"
Cohesion: 0.31
Nodes (5): event(), recurring_and_all_day_in_local_time(), task(), task_reminders(), timed_reminder_fires_once()

### Community 135 - "time.rs cluster"
Cohesion: 0.38
Nodes (7): db(), decode(), from_db_rejects_invalid_values(), sqlx_decodes_the_storage_format(), sqlx_decodes_timestamps_written_by_sqlite(), sqlx_encodes_another_format(), sqlx_rejects_invalid_timestamps()

### Community 136 - "package.json cluster"
Cohesion: 0.20
Nodes (10): scripts, build, check:api, check:i18n, dev, gen:api, preview, test:e2e (+2 more)

### Community 137 - "android.yml cluster"
Cohesion: 0.20
Nodes (10): runs-on, steps, jobs, apk, id, if, name, run (+2 more)

### Community 138 - "ci.yml cluster"
Cohesion: 0.20
Nodes (10): runs-on, steps, timeout-minutes, E2E_BACKEND_BIN, SYNCHAVEN_BIN, e2e, env, if (+2 more)

### Community 139 - "i18n.rs cluster"
Cohesion: 0.33
Nodes (5): every_key_exists_and_is_used(), locale(), locales_match(), placeholders(), Texts

### Community 140 - "API.md cluster"
Cohesion: 0.28
Nodes (6): Address Books API, App Password Endpoints, CardDAV (RFC 6352), TOTP Endpoints (RFC 6238), CardDAV Server, DAVx5

### Community 141 - "code-structure.md cluster"
Cohesion: 0.22
Nodes (7): GET /changes (data revision counter), OpenAPI Description (/api/openapi.json), Frontend API Client (client.ts, schema.gen.ts), liveSync Composable, Pinia Stores, REST API, Translations (German/English)

### Community 142 - "gradlew cluster"
Cohesion: 0.32
Nodes (3): name, permissions, contents

### Community 143 - "users.rs cluster"
Cohesion: 0.32
Nodes (3): db(), user_row_reads_the_column_defaults(), view_mode_and_language_are_stored_as_lowercase_text()

### Community 144 - "API.md cluster"
Cohesion: 0.25
Nodes (7): Calendar Resource, Contact Categories API, Contacts API (stored as vCards), Events and Occurrences API, Subscribed Calendars API, Tasks API, Calendar Subscriptions

### Community 145 - "constants.mjs cluster"
Cohesion: 0.43
Nodes (5): ADMIN, ADMIN_STATE, BASE_URL, SETUP_TOKEN, @playwright/test

### Community 146 - "app-icon-any.svg cluster"
Cohesion: 0.25
Nodes (8): App Icon (any, transparent), App Icon (iOS home screen), App Icon (maskable), Apple Touch Icon PNG, Favicon (calendar '31'), PWA Icon 192px PNG, PWA Icon 512px PNG, PWA Maskable Icon 512px PNG

### Community 147 - "sw.js cluster"
Cohesion: 0.43
Nodes (7): dayKey(), dayLabel(), describe(), localDate(), pad(), TEXTS, time()

### Community 148 - "ci.yml cluster"
Cohesion: 0.25
Nodes (7): name, on, pull_request, push, permissions, contents, branches

### Community 149 - "ServerUrlTest.kt cluster"
Cohesion: 0.52
Nodes (3): isCleartextUrl(), normalizeServerUrl(), ServerUrlTest

### Community 150 - "reminders.rs cluster"
Cohesion: 0.33
Nodes (6): AppError, ReminderError, OutOfRange, OutOfRangeAllDay, TooMany, validate()

### Community 151 - "changes.rs cluster"
Cohesion: 0.71
Nodes (6): bumps(), db(), deleting_a_user_still_works(), every_change_increases_the_counter(), fetching_a_subscription_without_changes_is_not_counted(), rev()

### Community 152 - "README.md cluster"
Cohesion: 0.33
Nodes (7): Android AppContainer (manual DI), Android LocalApi, Android OfflineSync / OfflineStore, Android App, Sync with Android (SyncAdapters), Android Local Mode (without server), Android Offline Mode

### Community 154 - "README.md cluster"
Cohesion: 0.33
Nodes (5): Administration API, Encrypted Export (Argon2id + AES-256-GCM), Admin Page, Environment Variable Configuration, JSON Database Export/Import

### Community 155 - "API.md cluster"
Cohesion: 0.33
Nodes (6): Reminders Model, Web Push API (VAPID, RFC 8291), Web UI HTML Entry (index.html), PWA Manifest Link, Reminders, Browser Web Push Notifications

### Community 156 - "android.yml cluster"
Cohesion: 0.33
Nodes (6): ANDROID_KEY_ALIAS, ANDROID_KEY_PASSWORD, ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, GH_TOKEN, env

### Community 157 - "README.md cluster"
Cohesion: 0.33
Nodes (6): AGPL-3.0 License, Material 3 Dynamic Color Scheme, Playwright End-to-End Tests, Rust Backend (axum + SQLite), Synchaven, Vue 3 Web UI (Vuetify, Material 3)

### Community 158 - "EventEditScreen.kt cluster"
Cohesion: 0.40
Nodes (5): Picker, END_DATE, END_TIME, START_DATE, START_TIME

### Community 161 - "build.sh cluster"
Cohesion: 0.50
Nodes (4): set_env(), build.sh script, Docker Deployment, version.properties

### Community 162 - "favicon.ts cluster"
Cohesion: 0.70
Nodes (4): applyFavicon(), faviconSvg(), startDynamicFavicon(), scheduleMidnight()

### Community 163 - "android.yml cluster"
Cohesion: 0.40
Nodes (5): on, push, workflow_call, workflow_dispatch, tags

### Community 164 - "android.yml cluster"
Cohesion: 0.40
Nodes (5): with, distribution, java-version, name, path

## Ambiguous Edges - Review These
- `Contacts View (dark theme)` → `Contacts Import/Upload Action`  [AMBIGUOUS]
  docs/screenshots/contacts.png · relation: references

## Knowledge Gaps
- **144 isolated node(s):** `DEFAULT`, `BIRTHDAYS`, `SUBSCRIPTION`, `Loading`, `LoggedOut` (+139 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1546 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **171 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `AppState` connect `Backend Contacts and Tasks Routes` to `Backend DB Repositories`, `Backend Permission Checks`, `Backend Account Management`, `Backend Server Tests`, `Backend Events and iCal`, `Backend Backup CLI`, `calendars.rs cluster`, `totp.rs cluster`, `auth.rs cluster`, `logs.rs cluster`, `security.rs cluster`, `reminders.rs cluster`, `push.rs cluster`, `mod.rs cluster`, `auth.rs cluster`, `config.rs cluster`, `server.rs cluster`, `system.rs cluster`, `push.rs cluster`, `throttle.rs cluster`, `resource.rs cluster`, `crypto.rs cluster`, `auth.rs cluster`, `mod.rs cluster`, `mod.rs cluster`, `fetch.rs cluster`?**
  _High betweenness centrality (0.037) - this node is a cross-community bridge._
- **Are the 6 inferred relationships involving `AppState` (e.g. with `JwtKeys` and `SecretBox`) actually correct?**
  _`AppState` has 6 INFERRED edges - model-reasoned connections that need verification._
- **What connects `DEFAULT`, `BIRTHDAYS`, `SUBSCRIPTION` to the rest of the system?**
  _144 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Backend DB Repositories` be split into smaller, more focused modules?**
  _Cohesion score 0.03322038402763936 - nodes in this community are weakly interconnected._
- **Why does `Task` connect `Android Local Data Formats` to `Android Remote API Client`, `Android Local API`, `Android Calendar Month View`, `Android Calendar ViewModel`, `Android Repositories and Session`, `Android Error Messages`, `Android Repository API Calls`, `Android Calendar Screen`, `Android Reminder Notifications`, `Android Tasks ViewModel`, `TaskViews.kt cluster`, `TasksScreen.kt cluster`, `OfflineDataTest.kt cluster`, `OfflineSync.kt cluster`, `Reminders.kt cluster`, `TaskOfflineTest.kt cluster`, `TaskRecurrenceTest.kt cluster`, `TaskOrderTest.kt cluster`?**
  _High betweenness centrality (0.027) - this node is a cross-community bridge._
- **Should `Backend Permission Checks` be split into smaller, more focused modules?**
  _Cohesion score 0.049713447954151675 - nodes in this community are weakly interconnected._

### Low-confidence Hints
_AMBIGUOUS edges — the extractor was unsure. Verify before acting on these._

- **What is the exact relationship between `Contacts View (dark theme)` and `Contacts Import/Upload Action`?**
  _Edge tagged AMBIGUOUS (relation: references) - confidence is low._