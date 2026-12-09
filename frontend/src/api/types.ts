import type { components } from './schema.gen'

type Schemas = components['schemas']

// ---------- Account ----------
// Generated from the backend's OpenAPI description (src/api/schema.gen.ts, `npm run gen:api`).

export type ServerInfo = Schemas['ServerInfo']
export type DataRevision = Schemas['DataRevision']
export type ViewMode = Schemas['ViewMode']
/** Language of the texts the server stores for an account */
export type Language = Schemas['Language']
export type User = Schemas['User']
export type AuthResponse = Schemas['AuthResponse']
export type ProfileUpdate = Schemas['ProfileUpdate']
/** After a password change it carries the new token of this session */
export type UpdateMeResponse = Schemas['UpdateMeResponse']
export type TotpStatus = Schemas['TotpStatus']
export type TotpSetup = Schemas['TotpSetup']
export type RecoveryCodes = Schemas['RecoveryCodes']
/** App password for sync clients (CardDAV) */
export type AppPassword = Schemas['AppPassword']

// ---------- Admin ----------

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
