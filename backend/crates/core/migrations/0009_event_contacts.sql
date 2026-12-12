-- Contacts linked to an event (e.g. the people you meet), in the order they were added. The web UI shows them
-- in the event details with buttons to call or message them. Unlike events.contact_id (birthday events), the
-- event stays a normal, editable event; the link disappears with the event or the contact.
CREATE TABLE event_contacts (
    event_id   TEXT NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    position   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (event_id, contact_id)
);
CREATE INDEX idx_event_contacts_contact ON event_contacts(contact_id);

-- Change counter (0007): linking or unlinking a contact is a change to the event's owner
CREATE TRIGGER rev_event_contacts_insert AFTER INSERT ON event_contacts BEGIN
    UPDATE users SET data_rev = data_rev + 1
    WHERE id = (SELECT c.user_id FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE e.id = NEW.event_id);
END;
CREATE TRIGGER rev_event_contacts_delete AFTER DELETE ON event_contacts BEGIN
    UPDATE users SET data_rev = data_rev + 1
    WHERE id = (SELECT c.user_id FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE e.id = OLD.event_id);
END;
