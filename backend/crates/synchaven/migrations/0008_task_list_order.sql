-- Own order of a user's task lists (columns of the task board, order in the sidebar). Smaller first; ties by
-- creation time and name.
ALTER TABLE task_lists ADD COLUMN position INTEGER NOT NULL DEFAULT 0;

-- Start with the order shown so far: by creation time, then name
UPDATE task_lists SET position = (
    SELECT rn FROM (
        SELECT id, ROW_NUMBER() OVER (PARTITION BY user_id ORDER BY created_at, name) AS rn FROM task_lists
    ) o WHERE o.id = task_lists.id
);
CREATE INDEX idx_task_lists_order ON task_lists(user_id, position);
