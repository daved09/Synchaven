import type { components } from './schema.gen'

type Schemas = components['schemas']

export type ViewMode = 'month' | 'week' | 'day' | 'list'

export interface User {
  id: string
  email: string
  name: string
  /** The calendar's default view */
  default_view: ViewMode
  /** Language of the texts the server stores for the account (default names, birthday events) */
  language: 'de' | 'en'
  created_at: string
  /** May open the admin page (initially the first registered account) */
  is_admin: boolean
  /** Sign-in needs a code of an authenticator app */
  totp_enabled: boolean
}

export interface TotpStatus {
  enabled: boolean
  /** Unused recovery codes */
  recovery_codes_left: number
}

export interface TotpSetup {
  /** Base32 secret for entering it by hand */
  secret: string
  /** `otpauth://` link, opens the authenticator app on phones */
  otpauth_uri: string
  /** QR code as data URL */
  qr_code: string
}

/** App password for sync clients (CardDAV) */
export interface AppPassword {
  id: string
  name: string
  created_at: string
  last_used_at: string | null
  /** Only in the response to creating it */
  password?: string
}

/** Account in the admin page's user list */
export interface AdminUser {
  id: string
  email: string
  name: string
  is_admin: boolean
  /** Disabled: no sign-in, no sync */
  disabled: boolean
  created_at: string
  last_login_at: string | null
  /** Sign-in with two-factor authentication */
  totp_enabled: boolean
  calendars: number
  events: number
  contacts: number
  tasks: number
  /** Browsers with notifications enabled */
  devices: number
}

export interface AdminUserInput {
  name?: string
  email?: string
  password?: string
  is_admin?: boolean
  disabled?: boolean
  /** Turn two-factor authentication off */
  reset_totp?: boolean
}

export interface AdminSettingsValues {
  allow_registration: boolean
  token_ttl_days: number
}

/** Admin settings; `defaults` come from the environment variables */
export interface AdminSettings extends AdminSettingsValues {
  defaults: AdminSettingsValues
}

export interface AdminOverview {
  version: string
  started_at: string
  /** Database size in bytes */
  database_size: number
  counts: {
    users: number
    disabled_users: number
    calendars: number
    events: number
    addressbooks: number
    contacts: number
    tasks: number
    push_subscriptions: number
  }
  config: { bind: string; data_dir: string; cors_origins: string[]; vapid_subject: string }
}

export type LogLevel = 'ERROR' | 'WARN' | 'INFO' | 'DEBUG' | 'TRACE'

/** Entry from GET /api/admin/logs */
export interface LogEntry {
  /** Increasing number, for fetching only newer entries */
  id: number
  time: string
  level: LogLevel
  /** Module, e.g. "synchaven::routes::admin" */
  target: string
  message: string
}

/** Result of POST /api/admin/import */
export interface DbImportReport {
  /** Imported entries per table, e.g. "events: 12" */
  summary: string[]
  /** Skipped tables and columns */
  warnings: string[]
}

export interface AuthResponse {
  token: string
  token_type: 'Bearer'
  expires_at: string
  user: User
}

// ---------- Calendars and events ----------
// Generated from the backend's OpenAPI description (src/api/schema.gen.ts, `npm run gen:api`).

export type Calendar = Schemas['Calendar']
export type CalendarKind = Schemas['CalendarKind']
export type CalendarInput = Schemas['CalendarInput']
/** Event (for series: the series itself) */
export type CalEvent = Schemas['Event']
export type EventInput = Schemas['EventInput']
/** Single occurrence of an event in a range */
export type Occurrence = Schemas['Occurrence']
export type ImportResult = Schemas['ImportResult']

/** Occurrence with locally computed date values for display */
export interface ViewEvent extends Occurrence {
  startDate: Date
  /** exclusive end */
  endDate: Date
  color: string
  /** Set if the entry is a task (`calendar_id` is then the task list) */
  task?: Task
}

// ---------- Tasks ----------
// Generated from the backend's OpenAPI description (src/api/schema.gen.ts, `npm run gen:api`).


export type TaskList = Schemas['TaskList']
/** Order of the open tasks: own order (`Task.position`) or by due date */
export type TaskSortBy = Schemas['TaskSortBy']
export type TaskListInput = Schemas['TaskListInput']
export type Task = Schemas['Task']
export type TaskInput = Schemas['TaskInput']
export type ClearedCount = Schemas['ClearedCount']

export interface ServerInfo {
  name: string
  version: string
  api_version: number
  allow_registration: boolean
  /** No account exists yet: the first one (the administrator) needs the setup token from the server log */
  setup_required?: boolean
}

/** A browser's subscription as returned by `PushSubscription.toJSON()`, plus time zone */
export interface PushSubscriptionInput {
  endpoint: string
  keys: { p256dh: string; auth: string }
  timezone: string
  user_agent?: string
}


// ---------- Contacts ----------
// Generated from the backend's OpenAPI description (src/api/schema.gen.ts, `npm run gen:api`).

export type AddressBook = Schemas['AddressBook']
export type AddressBookInput = Schemas['AddressBookInput']
/** Phone number, email address or website with a type (`mobile`, `home`, `work`, … or a custom label) */
export type TypedValue = Schemas['TypedValue']
export type PostalAddress = Schemas['Address']
export type ContactData = Schemas['ContactData']
export type Contact = Schemas['Contact']
export type ContactInput = Schemas['ContactInput']
export type ContactImportResult = Schemas['ContactImportResult']
export type CategoryUpdate = Schemas['CategoryUpdate']
