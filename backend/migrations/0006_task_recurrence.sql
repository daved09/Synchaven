-- Recurring tasks: RFC 5545 RRULE (without `RRULE:`, like events.rrule); NULL = one-off.
-- Checking off a recurring task moves its due date to the next occurrence instead of completing it.
ALTER TABLE tasks ADD COLUMN rrule TEXT;
-- Time zone the rule is computed in (keeps the local time of timed tasks across DST; all-day: what "today" is)
ALTER TABLE tasks ADD COLUMN timezone TEXT NOT NULL DEFAULT 'UTC';
