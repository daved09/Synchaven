// Generated from the backend's OpenAPI description by scripts/generate-api-types.mjs – do not edit.
// Run `npm run gen:api` after changing a documented route or its types in the backend.

export interface paths {
    "/addressbooks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** All of the user's address books. */
        get: operations["list_address_books"];
        put?: never;
        /** Creates an address book. */
        post: operations["create_address_book"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/addressbooks/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes an address book. */
        put: operations["update_address_book"];
        post?: never;
        /** Deletes an address book with its contacts. */
        delete: operations["delete_address_book"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/addressbooks/{id}/export": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Exports an address book as a vCard file (.vcf). */
        get: operations["export_address_book"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/addressbooks/{id}/import": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Imports a .vcf file (any number of cards, vCard 2.1/3.0/4.0).
         *     Contacts with an existing UID are updated.
         */
        post: operations["import_address_book"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/admin/export": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * The whole database as a JSON file. It contains every account's password hash and two-factor secret in plaintext,
         *     so the session alone (e.g. a stolen token) is not enough: it needs the administrator's password and, with
         *     two-factor authentication on, a code.
         */
        post: operations["export_database"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/admin/import": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Replaces all data of all users with the export in the body. */
        post: operations["import_database"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/admin/logs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Recent log output since the server start, oldest first. */
        get: operations["get_admin_logs"];
        put?: never;
        post?: never;
        /** Empties the log buffer (the console output is unaffected). */
        delete: operations["clear_admin_logs"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/admin/overview": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Version, uptime, database size, number of entries and server configuration. */
        get: operations["get_admin_overview"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/admin/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The settings of the admin page, and the values from the environment variables. */
        get: operations["get_admin_settings"];
        /** Changes the settings; missing fields keep their value. */
        put: operations["update_admin_settings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/admin/users": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** All accounts, oldest first. */
        get: operations["list_admin_users"];
        put?: never;
        /** Creates an account, even if registration is closed. */
        post: operations["create_admin_user"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/admin/users/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes an account; missing fields keep their value. Administrators cannot demote or disable themselves. */
        put: operations["update_admin_user"];
        post?: never;
        /** Deletes an account with all its data. */
        delete: operations["delete_admin_user"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/admin/users/{id}/logout": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Ends all sessions and push subscriptions of an account (CardDAV with app passwords keeps working). */
        post: operations["logout_admin_user"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/app-passwords": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The account's app passwords, newest first (without the passwords themselves). */
        get: operations["list_app_passwords"];
        put?: never;
        /** Creates an app password; the password is in this response only. */
        post: operations["create_app_password"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/app-passwords/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Deletes an app password: CardDAV clients using it can no longer sign in. */
        delete: operations["delete_app_password"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/login": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Signs in with email and password (and the second factor, if the account has one). */
        post: operations["login"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/me": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The signed-in account. */
        get: operations["get_me"];
        /** Changes the own account; missing fields keep their value. */
        put: operations["update_me"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/refresh": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * New token for the signed-in session – so clients such as the Android sync stay signed in
         *     without storing the password.
         */
        post: operations["refresh_token"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/register": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Registers an account and signs it in. The first account needs `setup_token` and becomes administrator; later
         *     ones only while registration is open (`allow_registration` in `/info`).
         */
        post: operations["register"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/totp": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Whether two-factor authentication is on, and how many recovery codes are left. */
        get: operations["get_totp_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/totp/disable": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Turns two-factor authentication off; needs the password and a code (or a recovery code). */
        post: operations["disable_totp"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/totp/enable": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Confirms the setup with a code of the authenticator app and turns two-factor authentication on. */
        post: operations["enable_totp"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/totp/recovery-codes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** New recovery codes; the old ones become invalid. Needs the password and a code (or a recovery code). */
        post: operations["regenerate_recovery_codes"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/auth/totp/setup": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Starts the setup of two-factor authentication with a new secret. It is only on after
         *     `POST /auth/totp/enable` confirmed a code of it.
         */
        post: operations["start_totp_setup"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calendars": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** All of the user's calendars (the birthday calendar is created if it is missing). */
        get: operations["list_calendars"];
        put?: never;
        /** Creates a calendar, or subscribes to a calendar file with `source_url`. */
        post: operations["create_calendar"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calendars/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One calendar. */
        get: operations["get_calendar"];
        /** Changes a calendar; for a subscription, a new `source_url` is fetched first. */
        put: operations["update_calendar"];
        post?: never;
        /** Deletes a calendar with its events. The birthday calendar cannot be deleted (`400`). */
        delete: operations["delete_calendar"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calendars/{id}/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * All events of a calendar without expansion (series as one entry with `rrule`/`exdates`) –
         *     for clients that sync themselves (Android calendar).
         */
        get: operations["list_calendar_events"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calendars/{id}/export": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Exports a calendar as an iCalendar file (.ics). */
        get: operations["export_calendar"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calendars/{id}/import": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Imports an .ics file (request body as text). Existing events with
         *     the same UID are updated.
         */
        post: operations["import_calendar"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/calendars/{id}/refresh": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Fetches a subscribed calendar now. A failed fetch is not an error of the request: the calendar is returned with
         *     `sync_error` set (and keeps its previous events).
         */
        post: operations["refresh_calendar"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/changes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Change counter of the signed-in user's data (see migration 0007): it increases with every change, whichever way
         *     it is made. The web UI polls it and reloads its data when it has changed, so changes from other devices show up
         *     without reloading the page.
         */
        get: operations["get_changes"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/contact-categories/delete": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Removes a category from all of the user's contacts. */
        post: operations["delete_contact_category"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/contact-categories/rename": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Renames a category in all of the user's contacts. */
        post: operations["rename_contact_category"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/contacts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The user's contacts, without photos. */
        get: operations["list_contacts"];
        put?: never;
        /** Creates a contact. */
        post: operations["create_contact"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/contacts/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One contact with its photo. */
        get: operations["get_contact"];
        /** Changes a contact. */
        put: operations["update_contact"];
        post?: never;
        /** Deletes a contact. */
        delete: operations["delete_contact"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Events in a range – recurring events are expanded into single occurrences. */
        get: operations["list_occurrences"];
        put?: never;
        /** Creates an event. */
        post: operations["create_event"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/events/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One event (a series as a whole). */
        get: operations["get_event"];
        /** Changes an event. Birthday events and events of subscriptions are read-only (`400`). */
        put: operations["update_event"];
        post?: never;
        /** Deletes an event (a series as a whole). Read-only events cannot be deleted (`400`). */
        delete: operations["delete_event"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/events/{id}/exdates": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Removes a single occurrence from a series (EXDATE). */
        post: operations["add_event_exdate"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/info": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Name and version of the server, and whether accounts can be registered. */
        get: operations["get_info"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/push/public-key": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The server's public VAPID key. */
        get: operations["get_push_public_key"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/push/subscriptions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Subscribes this browser to reminders of the signed-in user. An endpoint subscribed before (also by another user)
         *     now belongs to this user.
         */
        post: operations["subscribe_push"];
        /** Ends this browser's subscription (nothing happens if it doesn't exist). */
        delete: operations["unsubscribe_push"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/push/test": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sends a test notification. */
        post: operations["test_push"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/task-lists": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** All of the user's task lists in their own order. */
        get: operations["list_task_lists"];
        put?: never;
        /** Creates a task list. */
        post: operations["create_task_list"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/task-lists/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes a task list. */
        put: operations["update_task_list"];
        post?: never;
        /** Deletes a task list. The user's last list cannot be deleted (`400`). */
        delete: operations["delete_task_list"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/task-lists/{id}/clear-completed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Deletes all completed tasks of a list. */
        post: operations["clear_completed_tasks"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/task-lists/{id}/position": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Moves a list behind `after` among the user's lists (`null` = first). Returns all lists in their new order. */
        put: operations["move_task_list"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/tasks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** All of the user's tasks: open before completed, then by due date (without date last). */
        get: operations["list_tasks"];
        put?: never;
        /** Creates a task (or a subtask with `parent_id`). */
        post: operations["create_task"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/tasks/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One task. */
        get: operations["get_task"];
        /** Changes a task. Fields that are missing keep their value where [`TaskInput`] says so. */
        put: operations["update_task"];
        post?: never;
        /** Deletes a task. */
        delete: operations["delete_task"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/tasks/{id}/completed": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Checks off a task or reopens it. A recurring task moves on to its next due date instead. */
        put: operations["set_task_completed"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/tasks/{id}/position": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /**
         * Moves a task within its list and parent task (manual order). Returns all tasks of that level with their
         *     new positions.
         */
        put: operations["move_task"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        Address: {
            /** @default  */
            country: string;
            /** @default  */
            extended: string;
            /** @default  */
            locality: string;
            /** @default  */
            po_box: string;
            /** @default  */
            postal_code: string;
            /** @default  */
            region: string;
            /** @default  */
            street: string;
            /** @default  */
            type: string;
        };
        AddressBook: {
            /** Format: int64 */
            contact_count: number;
            /** Format: date-time */
            created_at: string;
            description: string;
            id: string;
            name: string;
            /** Format: date-time */
            updated_at: string;
        };
        AddressBookInput: {
            description?: string;
            name: string;
        };
        /** @description Server configuration from the environment variables */
        AdminConfig: {
            bind: string;
            cors_origins: string[];
            data_dir: string;
            vapid_subject: string;
        };
        /** @description Number of entries on the server */
        AdminCounts: {
            /** Format: int64 */
            addressbooks: number;
            /**
             * Format: int64
             * @description Own calendars (without birthday calendars and subscriptions)
             */
            calendars: number;
            /** Format: int64 */
            contacts: number;
            /** Format: int64 */
            disabled_users: number;
            /**
             * Format: int64
             * @description Events without birthdays and subscribed events
             */
            events: number;
            /**
             * Format: int64
             * @description Browsers with notifications enabled
             */
            push_subscriptions: number;
            /** Format: int64 */
            tasks: number;
            /** Format: int64 */
            users: number;
        };
        AdminExportInput: {
            /** @description Code of the second factor – only if the administrator has two-factor authentication on */
            code?: string | null;
            current_password?: string | null;
            /** @description Encrypts the file with this passphrase (see [crate::export_crypto]); without it the file is plaintext JSON */
            passphrase?: string | null;
        };
        AdminLogs: {
            /** @description Most entries kept; older ones are dropped */
            capacity: number;
            /** @description Oldest first */
            entries: components["schemas"]["LogEntry"][];
            /**
             * Format: date-time
             * @description Changes with a restart; the ids then start again at 1
             */
            started_at: string;
        };
        AdminOverview: {
            config: components["schemas"]["AdminConfig"];
            counts: components["schemas"]["AdminCounts"];
            /**
             * Format: int64
             * @description Database size in bytes (including the write-ahead log)
             */
            database_size: number;
            /**
             * Format: date-time
             * @description When the server was started
             */
            started_at: string;
            version: string;
        };
        AdminSettings: components["schemas"]["AdminSettingsValues"] & {
            /** @description Values from the environment variables that apply as long as nothing is stored */
            defaults: components["schemas"]["AdminSettingsValues"];
        };
        AdminSettingsInput: {
            allow_registration?: boolean | null;
            /**
             * Format: int64
             * @description 1 to 3650
             */
            token_ttl_days?: number | null;
        };
        AdminSettingsValues: {
            /** @description New accounts may register (the first account always can) */
            allow_registration: boolean;
            /**
             * Format: int64
             * @description Lifetime of a sign-in token in days
             */
            token_ttl_days: number;
        };
        /** @description Account in the admin page's user list */
        AdminUser: {
            /**
             * Format: int64
             * @description Own calendars (without the birthday calendar)
             */
            calendars: number;
            /** Format: int64 */
            contacts: number;
            /** Format: date-time */
            created_at: string;
            /**
             * Format: int64
             * @description Browsers with notifications enabled
             */
            devices: number;
            /** @description Disabled: no sign-in, no sync */
            disabled: boolean;
            email: string;
            /**
             * Format: int64
             * @description Events without birthdays
             */
            events: number;
            id: string;
            is_admin: boolean;
            /** Format: date-time */
            last_login_at?: string | null;
            name: string;
            /** Format: int64 */
            tasks: number;
            /** @description Sign-in with two-factor authentication (TOTP) */
            totp_enabled: boolean;
        };
        AdminUserCreate: {
            email: string;
            is_admin?: boolean;
            language?: components["schemas"]["Language"] | null;
            name?: string;
            password: string;
        };
        /** @description Changes to another account in the admin page; missing fields keep their value. */
        AdminUserInput: {
            disabled?: boolean | null;
            email?: string | null;
            is_admin?: boolean | null;
            name?: string | null;
            /** @description New password; signs the account out on all devices */
            password?: string | null;
            /** @description `true`: turn two-factor authentication off (e.g. the phone with the authenticator app is lost) */
            reset_totp?: boolean;
        };
        /** @description App password for sync clients (CardDAV) */
        AppPassword: {
            /** Format: date-time */
            created_at: string;
            id: string;
            /** Format: date-time */
            last_used_at?: string | null;
            name: string;
            /** @description Only in the response to creating it */
            password?: string;
        };
        AuthResponse: {
            /** Format: date-time */
            expires_at: string;
            /** @description Send as `Authorization: Bearer <token>` */
            token: string;
            token_type: components["schemas"]["TokenType"];
            user: components["schemas"]["User"];
        };
        Calendar: {
            color: string;
            /** Format: date-time */
            created_at: string;
            /** @description Default reminders for all-day events (negative = time on the day itself) */
            default_all_day_reminders: number[];
            /** @description Default reminders (minutes before the start) for timed events */
            default_reminders: number[];
            description: string;
            id: string;
            kind: components["schemas"]["CalendarKind"];
            name: string;
            /** @description Subscriptions: address of the .ics file the events are fetched from */
            source_url: string | null;
            /** @description Subscriptions: why the last refresh failed; `null` if it succeeded */
            sync_error: string | null;
            /**
             * Format: date-time
             * @description Subscriptions: last successful refresh
             */
            synced_at: string | null;
            /** Format: date-time */
            updated_at: string;
            visible: boolean;
        };
        CalendarInput: {
            color?: string | null;
            default_all_day_reminders?: number[] | null;
            /** @description If the field is missing, the existing default reminders are kept. */
            default_reminders?: number[] | null;
            description?: string;
            name: string;
            /**
             * @description Creating: subscribe to the .ics file at this address (`http`, `https` or `webcal`); the name may then be
             *     empty and is taken from the file. Updating a subscription: a new address; missing = unchanged.
             */
            source_url?: string | null;
            visible?: boolean | null;
        };
        /**
         * @description Kind of a calendar
         * @enum {string}
         */
        CalendarKind: "default" | "birthdays" | "subscription";
        CategoryInput: {
            name: string;
            /** @description Only when renaming */
            new_name?: string;
        };
        CategoryUpdate: {
            /** @description Number of changed contacts */
            updated: number;
        };
        ClearedCount: {
            /**
             * Format: int64
             * @description Number of deleted tasks
             */
            deleted: number;
        };
        CompletedInput: {
            completed: boolean;
        };
        Contact: components["schemas"]["ContactData"] & {
            addressbook_id: string;
            /** Format: date-time */
            created_at: string;
            /** @description Changes with every change of the vCard (also of the photo) – for syncing */
            etag: string;
            has_photo: boolean;
            id: string;
            /** @description Only for single queries: photo as a data: URL */
            photo?: string;
            uid: string;
            /** Format: date-time */
            updated_at: string;
        };
        ContactData: {
            /** @default  */
            additional_names: string;
            /** @default [] */
            addresses: components["schemas"]["Address"][];
            /**
             * @description `YYYY-MM-DD` or `--MM-DD` (without year)
             * @default
             */
            birthday: string;
            /**
             * @description Categories (`CATEGORIES`), e.g. "Family", "Work"
             * @default []
             */
            categories: string[];
            /** @default  */
            department: string;
            /** @default [] */
            emails: components["schemas"]["TypedValue"][];
            /** @default  */
            family_name: string;
            /** @default  */
            full_name: string;
            /** @default  */
            given_name: string;
            /** @default  */
            nickname: string;
            /** @default  */
            note: string;
            /** @default  */
            organization: string;
            /** @default [] */
            phones: components["schemas"]["TypedValue"][];
            /** @default  */
            prefix: string;
            /** @default  */
            suffix: string;
            /** @default  */
            title: string;
            /** @default [] */
            urls: components["schemas"]["TypedValue"][];
        };
        /** @description Result of a vCard import */
        ContactImportResult: {
            created: number;
            /** @description Number of cards in the file that were imported: `created + updated + unchanged` */
            imported: number;
            /** @description Messages about cards that were not imported */
            skipped: string[];
            /** @description Already there with the same content */
            unchanged: number;
            updated: number;
        };
        /** @description A contact as entered in the web UI. */
        ContactInput: components["schemas"]["ContactData"] & {
            addressbook_id: string;
            /** @description If the field is missing (older clients), the categories stay unchanged. */
            categories?: string[] | null;
            /**
             * @description Only for creating: makes the create idempotent. Must be a UUID; if an own contact with this ID exists, it
             *     is returned unchanged (a retry after a lost response); an ID of someone else's data gives `409`.
             *     Ignored when changing a contact.
             */
            id?: string | null;
            /** @description New photo as a data: URL, `""` removes it; if the field is missing, the photo stays unchanged. */
            photo?: string | null;
        };
        CreateAppPasswordInput: {
            current_password?: string | null;
            name: string;
        };
        DataRevision: {
            /**
             * Format: int64
             * @description Only compare for equality: when it differs from the last value, reload the data
             */
            rev: number;
        };
        DbImportReport: {
            /** @description Number of imported entries per table, e.g. "events: 12" */
            summary: string[];
            /** @description Skipped tables and columns */
            warnings: string[];
        };
        EnableInput: {
            code: string;
        };
        /** @description Body of every error response (for the OpenAPI description; [`AppError::into_response`] builds it). */
        ErrorBody: {
            /** @description Machine-readable code, e.g. `bad_request`, `unauthorized`, `not_found` */
            error: string;
            /** @description Text in the language of the request, can be shown to the user */
            message: string;
        };
        Event: {
            all_day: boolean;
            calendar_id: string;
            /** @description Contact whose birthday the event was generated from */
            contact_id: string | null;
            /** @description Contacts linked to the event (e.g. the people you meet), in the order they were added */
            contact_ids: string[];
            /** Format: date-time */
            created_at: string;
            description: string;
            /** Format: date-time */
            end: string;
            exdates: string[];
            id: string;
            location: string;
            /** @description Automatically generated events cannot be edited. */
            read_only: boolean;
            /** @description Reminders in minutes before the start; `null` = the calendar's default reminders */
            reminders: number[] | null;
            rrule: string | null;
            /** Format: date-time */
            start: string;
            timezone: string;
            title: string;
            uid: string;
            /** Format: date-time */
            updated_at: string;
        };
        /** @description An event to create: like [`EventInput`], plus an optional client-chosen ID. */
        EventCreateInput: components["schemas"]["EventInput"] & {
            /**
             * @description Makes the create idempotent: must be a UUID; if an own event with this ID exists, it is returned
             *     unchanged (a retry after a lost response); an ID of someone else's data gives `409`.
             */
            id?: string | null;
        };
        EventInput: {
            all_day?: boolean;
            calendar_id: string;
            /** @description Linked contacts. Field missing: existing links are kept (older clients); list: replaces them (empty = none). */
            contact_ids?: string[] | null;
            description?: string;
            /** Format: date-time */
            end: string;
            exdates?: string[] | null;
            location?: string;
            /**
             * @description Field missing: existing reminders are kept; `null`: calendar default;
             *     list: own reminders (empty = none).
             */
            reminders?: number[] | null;
            rrule?: string | null;
            /** Format: date-time */
            start: string;
            timezone?: string | null;
            title: string;
        };
        ExdateInput: {
            /**
             * Format: date-time
             * @description Start time of the occurrence to be removed
             */
            occurrence_start: string;
        };
        /** @description Result of an import */
        ImportResult: {
            /** @description Number of imported (created or updated) events */
            imported: number;
            /** @description Events that were skipped or adjusted, with the reason */
            skipped: string[];
        };
        /**
         * @description Languages of the texts the server stores for an account
         * @enum {string}
         */
        Language: "de" | "en";
        LogEntry: {
            /**
             * Format: int64
             * @description Increasing number, for fetching only newer entries (`after`)
             */
            id: number;
            level: components["schemas"]["LogLevel"];
            /** @description Message followed by the other fields as `key=value` */
            message: string;
            /** @description Module that logged the entry, e.g. `synchaven::routes::admin` */
            target: string;
            /** Format: date-time */
            time: string;
        };
        /**
         * @description Level of a log entry
         * @enum {string}
         */
        LogLevel: "ERROR" | "WARN" | "INFO" | "DEBUG" | "TRACE";
        LoginInput: {
            /**
             * @description Code of the authenticator app or a recovery code – only for accounts with two-factor authentication.
             *     Without it, such an account gets the error `totp_required` after a correct password.
             */
            code?: string | null;
            email: string;
            password: string;
        };
        MoveInput: {
            /** @description Task (or list) directly before it afterwards (same list and parent task); `null` = first */
            after?: string | null;
        };
        /**
         * @description A concrete occurrence of an event in the requested range.
         *     Recurring events produce one entry per recurrence.
         */
        Occurrence: {
            all_day: boolean;
            calendar_id: string;
            contact_id: string | null;
            /** @description Contacts linked to the event */
            contact_ids: string[];
            description: string;
            /** Format: date-time */
            end: string;
            event_id: string;
            /** @description Unique ID of the occurrence: `<event_id>` or `<event_id>_<start time>` */
            id: string;
            location: string;
            read_only: boolean;
            recurring: boolean;
            /** @description The event's reminders in minutes before the start; `None` = calendar default */
            reminders: number[] | null;
            rrule: string | null;
            /** Format: date-time */
            start: string;
            timezone: string;
            title: string;
        };
        PasswordCodeInput: {
            /** @description Code of the authenticator app or a recovery code */
            code?: string | null;
            current_password?: string | null;
        };
        PasswordInput: {
            current_password?: string | null;
        };
        /** @description Changes to the own account; missing fields keep their value. */
        ProfileUpdate: {
            current_password?: string | null;
            default_view?: components["schemas"]["ViewMode"] | null;
            /** @description Needs `current_password` */
            email?: string | null;
            language?: components["schemas"]["Language"] | null;
            name?: string | null;
            /** @description Needs `current_password`; ends all other sessions, push subscriptions and app passwords */
            new_password?: string | null;
        };
        PushEndpoint: {
            endpoint: string;
        };
        /** @description Keys of a push subscription, as in `PushSubscription.toJSON()` */
        PushKeys: {
            auth: string;
            p256dh: string;
        };
        PushPublicKey: {
            /** @description For `pushManager.subscribe({ applicationServerKey })` */
            public_key: string;
        };
        /** @description A browser's subscription as returned by `PushSubscription.toJSON()`, plus its time zone */
        PushSubscriptionInput: {
            endpoint: string;
            keys: components["schemas"]["PushKeys"];
            /**
             * @description The browser's IANA time zone, e.g. `Europe/Berlin`
             *     The browser's IANA time zone, e.g. `Europe/Berlin` (default `UTC`): reminders of all-day events and tasks
             *     arrive at their time in this zone
             */
            timezone?: string | null;
            /** @description The browser's user agent, stored with the subscription (at most 300 characters) */
            user_agent?: string;
        };
        PushTestInput: {
            /** @description Only send to this browser (otherwise to all of the user's browsers) */
            endpoint?: string | null;
        };
        PushTestResult: {
            /**
             * Format: int32
             * @description Browsers the notification was sent to
             */
            sent: number;
        };
        RecoveryCodes: {
            /** @description Shown only this once; each code replaces one code of the authenticator app once */
            recovery_codes: string[];
        };
        Registration: {
            email: string;
            language?: components["schemas"]["Language"] | null;
            name?: string;
            password: string;
            /** @description One-time token from the server log – only for the first account (initial setup) */
            setup_token?: string | null;
        };
        ServerInfo: {
            /** @description New accounts may register themselves (`false` during the initial setup) */
            allow_registration: boolean;
            /** Format: int32 */
            api_version: number;
            /** @description Always `Synchaven` */
            name: string;
            /** @description No account exists yet: the first one (the administrator) needs the setup token from the server log */
            setup_required: boolean;
            version: string;
        };
        Task: {
            all_day: boolean;
            completed: boolean;
            /** Format: date-time */
            completed_at: string | null;
            /** Format: date-time */
            created_at: string;
            /**
             * Format: date-time
             * @description Due date; all-day as midnight UTC. `null` = without date
             */
            due: string | null;
            id: string;
            list_id: string;
            notes: string;
            /** @description Parent task if this is a subtask */
            parent_id: string | null;
            /**
             * Format: int64
             * @description Manual order among the tasks with the same list and parent task (smaller first)
             */
            position: number;
            /**
             * @description Recurrence (RFC 5545 RRULE without `RRULE:`); `null` = one-off. Checking off moves the due date to the next
             *     occurrence instead of completing the task.
             */
            rrule: string | null;
            /** @description Time zone the recurrence is computed in */
            timezone: string;
            title: string;
            /** Format: date-time */
            updated_at: string;
        };
        TaskInput: {
            all_day?: boolean;
            /** @description If the field is missing, the status is kept (new tasks: open). */
            completed?: boolean | null;
            /** Format: date-time */
            due?: string | null;
            /**
             * @description Only for creating: makes the create idempotent. Must be a UUID; if an own task with this ID exists, it
             *     is returned unchanged (a retry after a lost response); an ID of someone else's data gives `409`.
             *     Ignored when changing a task.
             */
            id?: string | null;
            list_id: string;
            notes?: string;
            /**
             * @description Parent task. If the field is missing, the assignment is kept (new tasks: top-level task);
             *     `null` turns a subtask into a top-level task.
             */
            parent_id?: string | null;
            /**
             * @description Recurrence (needs a due date, not for subtasks). If the field is missing, it is kept (new tasks: one-off);
             *     `null` or `""` ends the recurrence.
             */
            rrule?: string | null;
            /** @description IANA time zone for the recurrence; if missing, it is kept (new tasks: UTC) */
            timezone?: string | null;
            title: string;
        };
        TaskList: {
            color: string;
            /** Format: date-time */
            created_at: string;
            id: string;
            name: string;
            /**
             * Format: int64
             * @description Number of open tasks
             */
            open_count: number;
            /**
             * Format: int64
             * @description Own order among the user's lists (smaller first)
             */
            position: number;
            /** @description Order of the open tasks: `manual` (own order, see `Task::position`) or `due` (by due date) */
            sort_by: components["schemas"]["TaskSortBy"];
            /** Format: date-time */
            updated_at: string;
            /** @description Show this list's tasks in the calendar */
            visible: boolean;
        };
        TaskListInput: {
            color?: string | null;
            name: string;
            sort_by?: components["schemas"]["TaskSortBy"] | null;
            visible?: boolean | null;
        };
        /**
         * @description Order of a list's open tasks
         * @enum {string}
         */
        TaskSortBy: "manual" | "due";
        /**
         * @description Type of the token
         * @enum {string}
         */
        TokenType: "Bearer";
        TotpSetup: {
            /** @description `otpauth://` link – on phones it opens the authenticator app directly */
            otpauth_uri: string;
            /** @description QR code of `otpauth_uri` as `data:image/svg+xml;base64,…` */
            qr_code: string;
            /** @description Base32 secret for entering it by hand */
            secret: string;
        };
        TotpStatus: {
            enabled: boolean;
            /** @description Unused recovery codes (0 if two-factor authentication is off) */
            recovery_codes_left: number;
        };
        TypedValue: {
            /**
             * @description e.g. `mobile`, `home`, `work`, `other` or a custom label
             * @default
             */
            type: string;
            /** @default  */
            value: string;
        };
        /**
         * @description Response of `PUT /auth/me`. After a password change all other sessions end; the client continues with the
         *     new token included here.
         */
        UpdateMeResponse: components["schemas"]["User"] & {
            /**
             * Format: date-time
             * @description Only after a password change: when the new token expires
             */
            expires_at?: string;
            /** @description Only after a password change: the new token of this session */
            token?: string;
        };
        User: {
            /** Format: date-time */
            created_at: string;
            /** @description The calendar's default view */
            default_view: components["schemas"]["ViewMode"];
            email: string;
            id: string;
            /** @description May open the admin page (initially the first registered account) */
            is_admin: boolean;
            /** @description Language of the texts the server stores for the account (default names, birthday events) */
            language: components["schemas"]["Language"];
            name: string;
            /** @description Sign-in needs a code of an authenticator app (TOTP) */
            totp_enabled: boolean;
        };
        /**
         * @description Views of the calendar
         * @enum {string}
         */
        ViewMode: "month" | "week" | "day" | "list";
    };
    responses: never;
    parameters: never;
    requestBodies: never;
    headers: never;
    pathItems: never;
}
export type $defs = Record<string, never>;
export interface operations {
    list_address_books: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AddressBook"][];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    create_address_book: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AddressBookInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AddressBook"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    update_address_book: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Address book */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AddressBookInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AddressBook"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    delete_address_book: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Address book */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    export_address_book: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Address book */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description vCard file */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/vcard": string;
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    import_address_book: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Address book */
                id: string;
            };
            cookie?: never;
        };
        /** @description vCard file */
        requestBody: {
            content: {
                "text/vcard": string;
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ContactImportResult"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    export_database: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdminExportInput"];
            };
        };
        responses: {
            /** @description Export file (download); with `passphrase` an encrypted JSON envelope */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
            /** @description Passphrase too weak */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not signed in, `current_password` is wrong, or `totp_required` / `totp_invalid` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Too many wrong codes */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    import_database: {
        parameters: {
            query?: {
                /** @description Replace all existing data; without it the import only runs into an empty database */
                replace?: boolean;
            };
            header?: {
                /** @description Passphrase of an encrypted export, Base64 of its UTF-8 bytes */
                "X-Export-Passphrase"?: string | null;
            };
            path?: never;
            cookie?: never;
        };
        /** @description Export file from `POST /admin/export`, plain or encrypted (up to 512 MiB) */
        requestBody: {
            content: {
                "application/json": unknown;
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DbImportReport"];
                };
            };
            /** @description Not a usable export, or a missing or wrong passphrase */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description The database already contains data and `replace` is not set */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_admin_logs: {
        parameters: {
            query?: {
                /** @description Only entries with a greater `id` (for polling) */
                after?: number;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminLogs"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    clear_admin_logs: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_admin_overview: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminOverview"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_admin_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminSettings"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    update_admin_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdminSettingsInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminSettings"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    list_admin_users: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminUser"][];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    create_admin_user: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdminUserCreate"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminUser"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Email already registered */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    update_admin_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Account */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdminUserInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminUser"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Email already registered */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    delete_admin_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Account */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The own account */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    logout_admin_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Account */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminUser"];
                };
            };
            /** @description The own account */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not an administrator */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    list_app_passwords: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AppPassword"][];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    create_app_password: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateAppPasswordInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AppPassword"];
                };
            };
            /** @description Empty name, or too many app passwords */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not signed in, or `current_password` is wrong */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Too many wrong passwords */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    delete_app_password: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description App password */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    login: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LoginInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthResponse"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `unauthorized` (wrong email or password), `totp_required` (send `code`) or `totp_invalid` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Account disabled */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Too many failed attempts */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_me: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["User"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    update_me: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ProfileUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UpdateMeResponse"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not signed in, or `current_password` is wrong */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Email already registered */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Too many wrong passwords */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    refresh_token: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthResponse"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    register: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["Registration"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuthResponse"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Registration is closed, or the setup token is missing or wrong */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Email already registered */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_totp_status: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TotpStatus"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    disable_totp: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasswordCodeInput"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Two-factor authentication is off */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not signed in, `current_password` is wrong, or `totp_required` / `totp_invalid` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Too many wrong passwords or codes */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    enable_totp: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EnableInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RecoveryCodes"];
                };
            };
            /** @description No setup was started */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not signed in, or the code is wrong (`totp_invalid`) */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Two-factor authentication is already on */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    regenerate_recovery_codes: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasswordCodeInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RecoveryCodes"];
                };
            };
            /** @description Two-factor authentication is off */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Not signed in, `current_password` is wrong, or `totp_required` / `totp_invalid` */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Too many wrong passwords or codes */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    start_totp_setup: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasswordInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TotpSetup"];
                };
            };
            /** @description Not signed in, or `current_password` is wrong */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Two-factor authentication is already on */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description Too many wrong passwords */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    list_calendars: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Calendar"][];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    create_calendar: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CalendarInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Calendar"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_calendar: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Calendar */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Calendar"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    update_calendar: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Calendar */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CalendarInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Calendar"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    delete_calendar: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Calendar */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    list_calendar_events: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Calendar */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Event"][];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    export_calendar: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Calendar */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description iCalendar file */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/calendar": string;
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    import_calendar: {
        parameters: {
            query?: {
                /** @description Time zone for times without TZID (e.g. `Europe/Berlin`) */
                timezone?: string;
            };
            header?: never;
            path: {
                /** @description Calendar */
                id: string;
            };
            cookie?: never;
        };
        /** @description iCalendar file */
        requestBody: {
            content: {
                "text/calendar": string;
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ImportResult"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    refresh_calendar: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Calendar */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Calendar"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_changes: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DataRevision"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    delete_contact_category: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CategoryInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CategoryUpdate"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    rename_contact_category: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CategoryInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CategoryUpdate"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    list_contacts: {
        parameters: {
            query?: {
                /** @description Only contacts of this address book (optional) */
                addressbook_id?: string;
                /** @description Search term (optional) */
                q?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Contact"][];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    create_contact: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ContactInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Contact"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_contact: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Contact */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Contact"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    update_contact: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Contact */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ContactInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Contact"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    delete_contact: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Contact */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    list_occurrences: {
        parameters: {
            query: {
                /** @description Start of the range */
                start: string;
                /** @description End of the range (exclusive), at most 800 days after `start` */
                end: string;
                /** @description Comma-separated calendar IDs (optional) */
                calendar_ids?: string;
                /** @description Full-text search in title, description and location (optional) */
                q?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Occurrence"][];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    create_event: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EventCreateInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Event"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_event: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Event */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Event"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    update_event: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Event */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EventInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Event"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    delete_event: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Event */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    add_event_exdate: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Event */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ExdateInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Event"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_info: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServerInfo"];
                };
            };
        };
    };
    get_push_public_key: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PushPublicKey"];
                };
            };
        };
    };
    subscribe_push: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PushSubscriptionInput"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Endpoint is not an HTTPS address of a public host, or invalid keys */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    unsubscribe_push: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PushEndpoint"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    test_push: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PushTestInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PushTestResult"];
                };
            };
            /** @description No subscribed browser, or the push service rejected it */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    list_task_lists: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TaskList"][];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    create_task_list: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TaskListInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TaskList"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    update_task_list: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Task list */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TaskListInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TaskList"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    delete_task_list: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Task list */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    clear_completed_tasks: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Task list */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ClearedCount"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    move_task_list: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Task list */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["MoveInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TaskList"][];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    list_tasks: {
        parameters: {
            query?: {
                /** @description Only tasks of this list (optional) */
                list_id?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Task"][];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    create_task: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TaskInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Task"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    get_task: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Task */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Task"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    update_task: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Task */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TaskInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Task"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    delete_task: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Task */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    set_task_completed: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Task */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CompletedInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Task"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    move_task: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Task */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["MoveInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Task"][];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
}
