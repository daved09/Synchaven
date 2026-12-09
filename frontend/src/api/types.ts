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
export type AdminUser = Schemas['AdminUser']
export type AdminUserCreate = Schemas['AdminUserCreate']
export type AdminUserInput = Schemas['AdminUserInput']
export type AdminSettingsValues = Schemas['AdminSettingsValues']
/** Admin settings; `defaults` come from the environment variables */
export type AdminSettings = Schemas['AdminSettings']
export type AdminSettingsInput = Schemas['AdminSettingsInput']
export type AdminOverview = Schemas['AdminOverview']
export type LogLevel = Schemas['LogLevel']
export type LogEntry = Schemas['LogEntry']
export type AdminLogs = Schemas['AdminLogs']
/** Result of POST /api/admin/import */
export type DbImportReport = Schemas['DbImportReport']

// ---------- Push notifications ----------

export type PushPublicKey = Schemas['PushPublicKey']
/** A browser's subscription as returned by `PushSubscription.toJSON()`, plus time zone */
export type PushSubscriptionInput = Schemas['PushSubscriptionInput']
export type PushTestResult = Schemas['PushTestResult']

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
