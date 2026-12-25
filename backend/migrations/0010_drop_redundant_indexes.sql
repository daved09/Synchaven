-- Covered by other indexes that start with the same column.
DROP INDEX idx_events_calendar; -- idx_events_uid(calendar_id, uid)
DROP INDEX idx_tasks_list; -- idx_tasks_order(list_id, parent_id, position)
DROP INDEX idx_task_lists_user; -- idx_task_lists_order(user_id, position)
