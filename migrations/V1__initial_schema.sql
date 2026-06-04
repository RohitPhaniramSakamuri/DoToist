-- DoToist V1 initial schema
-- Migration-friendly: managed by rusqlite_migration via the user_version PRAGMA.
-- Future changes go in new V2__*.sql files appended to the Migrations vec.

PRAGMA foreign_keys = ON;

CREATE TABLE projects (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT    NOT NULL,
    color      TEXT    NOT NULL DEFAULT 'grass',
    position   INTEGER NOT NULL DEFAULT 0,
    is_inbox   INTEGER NOT NULL DEFAULT 0,
    created_at TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE labels (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT    NOT NULL UNIQUE,
    color      TEXT    NOT NULL DEFAULT 'electric',
    created_at TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE tasks (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id   INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    parent_id    INTEGER REFERENCES tasks(id) ON DELETE CASCADE,
    title        TEXT    NOT NULL,
    notes        TEXT    NOT NULL DEFAULT '',
    priority     INTEGER NOT NULL DEFAULT 4,   -- 1=Fire(P1) .. 4=Normal(P4)
    due_date     TEXT,                         -- ISO 8601 date (YYYY-MM-DD), NULL = no date
    recurrence   TEXT,                         -- e.g. 'every day', 'every mon'; NULL = one-off
    completed    INTEGER NOT NULL DEFAULT 0,
    completed_at TEXT,
    position     INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT    NOT NULL DEFAULT (datetime('now')),
    updated_at   TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE task_labels (
    task_id  INTEGER NOT NULL REFERENCES tasks(id)  ON DELETE CASCADE,
    label_id INTEGER NOT NULL REFERENCES labels(id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, label_id)
);

CREATE INDEX idx_tasks_project ON tasks(project_id);
CREATE INDEX idx_tasks_parent  ON tasks(parent_id);
CREATE INDEX idx_tasks_due     ON tasks(due_date);
CREATE INDEX idx_tasks_done    ON tasks(completed);
