-- Change counter per user: increases with every change to their calendars, events, address books, contacts,
-- task lists and tasks – no matter where the change comes from (web UI, app, CardDAV, subscriptions, birthdays).
-- The web UI polls it to update its data without reloading the page.
ALTER TABLE users ADD COLUMN data_rev INTEGER NOT NULL DEFAULT 0;

CREATE TRIGGER rev_calendars_insert AFTER INSERT ON calendars BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = NEW.user_id;
END;
-- Fetching a subscription only sets synced_at/sync_attempted_at; that alone is not a change worth reloading for
CREATE TRIGGER rev_calendars_update AFTER UPDATE ON calendars
WHEN OLD.name IS NOT NEW.name OR OLD.color IS NOT NEW.color OR OLD.description IS NOT NEW.description
    OR OLD.visible IS NOT NEW.visible OR OLD.kind IS NOT NEW.kind OR OLD.default_reminders IS NOT NEW.default_reminders
    OR OLD.default_all_day_reminders IS NOT NEW.default_all_day_reminders OR OLD.source_url IS NOT NEW.source_url
    OR OLD.sync_error IS NOT NEW.sync_error OR OLD.user_id IS NOT NEW.user_id
BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id IN (OLD.user_id, NEW.user_id);
END;
CREATE TRIGGER rev_calendars_delete AFTER DELETE ON calendars BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = OLD.user_id;
END;

CREATE TRIGGER rev_events_insert AFTER INSERT ON events BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = (SELECT user_id FROM calendars WHERE id = NEW.calendar_id);
END;
CREATE TRIGGER rev_events_update AFTER UPDATE ON events BEGIN
    UPDATE users SET data_rev = data_rev + 1
    WHERE id IN (SELECT user_id FROM calendars WHERE id IN (OLD.calendar_id, NEW.calendar_id));
END;
CREATE TRIGGER rev_events_delete AFTER DELETE ON events BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = (SELECT user_id FROM calendars WHERE id = OLD.calendar_id);
END;

CREATE TRIGGER rev_addressbooks_insert AFTER INSERT ON addressbooks BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = NEW.user_id;
END;
CREATE TRIGGER rev_addressbooks_update AFTER UPDATE ON addressbooks BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id IN (OLD.user_id, NEW.user_id);
END;
CREATE TRIGGER rev_addressbooks_delete AFTER DELETE ON addressbooks BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = OLD.user_id;
END;

CREATE TRIGGER rev_contacts_insert AFTER INSERT ON contacts BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = (SELECT user_id FROM addressbooks WHERE id = NEW.addressbook_id);
END;
CREATE TRIGGER rev_contacts_update AFTER UPDATE ON contacts BEGIN
    UPDATE users SET data_rev = data_rev + 1
    WHERE id IN (SELECT user_id FROM addressbooks WHERE id IN (OLD.addressbook_id, NEW.addressbook_id));
END;
CREATE TRIGGER rev_contacts_delete AFTER DELETE ON contacts BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = (SELECT user_id FROM addressbooks WHERE id = OLD.addressbook_id);
END;

CREATE TRIGGER rev_task_lists_insert AFTER INSERT ON task_lists BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = NEW.user_id;
END;
CREATE TRIGGER rev_task_lists_update AFTER UPDATE ON task_lists BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id IN (OLD.user_id, NEW.user_id);
END;
CREATE TRIGGER rev_task_lists_delete AFTER DELETE ON task_lists BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = OLD.user_id;
END;

CREATE TRIGGER rev_tasks_insert AFTER INSERT ON tasks BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = (SELECT user_id FROM task_lists WHERE id = NEW.list_id);
END;
CREATE TRIGGER rev_tasks_update AFTER UPDATE ON tasks BEGIN
    UPDATE users SET data_rev = data_rev + 1
    WHERE id IN (SELECT user_id FROM task_lists WHERE id IN (OLD.list_id, NEW.list_id));
END;
CREATE TRIGGER rev_tasks_delete AFTER DELETE ON tasks BEGIN
    UPDATE users SET data_rev = data_rev + 1 WHERE id = (SELECT user_id FROM task_lists WHERE id = OLD.list_id);
END;
