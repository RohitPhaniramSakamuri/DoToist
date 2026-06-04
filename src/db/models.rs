//! Data models mirroring the V1 schema, with `rusqlite` row mappers.

use rusqlite::Row;

/// A task list. Projects map to Pokémon "routes" in the UI.
/// Some columns are loaded for completeness even if not every field is read yet.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Project {
    pub id: i64,
    pub name: String,
    /// Theme color key (see `ui::theme`), e.g. "fire", "water", "grass".
    pub color: String,
    pub position: i64,
    pub is_inbox: bool,
}

impl Project {
    pub fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("name")?,
            color: row.get("color")?,
            position: row.get("position")?,
            is_inbox: row.get::<_, i64>("is_inbox")? != 0,
        })
    }
}

/// A reusable tag applied to tasks.
#[derive(Debug, Clone)]
pub struct Label {
    pub id: i64,
    pub name: String,
    pub color: String,
}

impl Label {
    pub fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("name")?,
            color: row.get("color")?,
        })
    }
}

/// Priority levels, mapped to Pokémon types in the UI.
/// P1=Fire (most urgent) .. P4=Normal (default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    P1,
    P2,
    P3,
    P4,
}

impl Priority {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Priority::P1,
            2 => Priority::P2,
            3 => Priority::P3,
            _ => Priority::P4,
        }
    }

    pub fn as_i64(self) -> i64 {
        match self {
            Priority::P1 => 1,
            Priority::P2 => 2,
            Priority::P3 => 3,
            Priority::P4 => 4,
        }
    }

    /// Pokémon type name used for theming this priority.
    pub fn type_name(self) -> &'static str {
        match self {
            Priority::P1 => "Fire",
            Priority::P2 => "Water",
            Priority::P3 => "Grass",
            Priority::P4 => "Normal",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Priority::P1 => "P1",
            Priority::P2 => "P2",
            Priority::P3 => "P3",
            Priority::P4 => "P4",
        }
    }
}

/// A single task (or subtask, when `parent_id` is set).
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Task {
    pub id: i64,
    pub project_id: i64,
    pub parent_id: Option<i64>,
    pub title: String,
    pub notes: String,
    pub priority: Priority,
    /// ISO date `YYYY-MM-DD`, parsed lazily by callers.
    pub due_date: Option<String>,
    pub recurrence: Option<String>,
    pub completed: bool,
    pub completed_at: Option<String>,
    pub position: i64,
    /// Populated by joins where needed; not a column.
    pub labels: Vec<Label>,
}

impl Task {
    pub fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            project_id: row.get("project_id")?,
            parent_id: row.get("parent_id")?,
            title: row.get("title")?,
            notes: row.get("notes")?,
            priority: Priority::from_i64(row.get("priority")?),
            due_date: row.get("due_date")?,
            recurrence: row.get("recurrence")?,
            completed: row.get::<_, i64>("completed")? != 0,
            completed_at: row.get("completed_at")?,
            position: row.get("position")?,
            labels: Vec::new(),
        })
    }
}

/// One day in the completion heatmap.
#[derive(Debug, Clone)]
pub struct CompletionDay {
    /// ISO date `YYYY-MM-DD`.
    pub date: String,
    /// Count of top-level tasks that would have appeared in Today when caught.
    pub count: i64,
}

/// Aggregate stats shown on the Trainer Card.
#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub streak_days: i64,
    pub completed_today: i64,
    pub completed_total: i64,
    /// Chronological completion history used by the GitHub-style heatmap.
    pub completion_days: Vec<CompletionDay>,
    /// Open task counts per priority (P1..P4).
    pub open_by_priority: [i64; 4],
}
