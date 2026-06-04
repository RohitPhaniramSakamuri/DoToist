//! Read queries. Each view has its own function so the `db` layer stays
//! independent of the app's `View` enum.

use anyhow::Result;
use rusqlite::Connection;

use super::models::{Label, Project, Stats, Task};

const TASK_COLS: &str = "id, project_id, parent_id, title, notes, priority, \
    due_date, recurrence, completed, completed_at, position";

pub fn list_projects(conn: &Connection) -> Result<Vec<Project>> {
    let mut stmt = conn.prepare("SELECT * FROM projects ORDER BY is_inbox DESC, position, id")?;
    let rows = stmt.query_map([], Project::from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn list_labels(conn: &Connection) -> Result<Vec<Label>> {
    let mut stmt = conn.prepare("SELECT * FROM labels ORDER BY name")?;
    let rows = stmt.query_map([], Label::from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn inbox_project_id(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT id FROM projects WHERE is_inbox = 1 LIMIT 1",
        [],
        |r| r.get(0),
    )?)
}

/// Attach each task's labels (small N, so a per-task query is fine).
fn attach_labels(conn: &Connection, tasks: &mut [Task]) -> Result<()> {
    let mut stmt = conn.prepare(
        "SELECT l.* FROM labels l
         JOIN task_labels tl ON tl.label_id = l.id
         WHERE tl.task_id = ?1 ORDER BY l.name",
    )?;
    for t in tasks.iter_mut() {
        let rows = stmt.query_map([t.id], Label::from_row)?;
        t.labels = rows.collect::<rusqlite::Result<_>>()?;
    }
    Ok(())
}

fn collect(conn: &Connection, sql: &str, params: &[&dyn rusqlite::ToSql]) -> Result<Vec<Task>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params, Task::from_row)?;
    let mut tasks: Vec<Task> = rows.collect::<rusqlite::Result<_>>()?;
    attach_labels(conn, &mut tasks)?;
    Ok(tasks)
}

fn done_clause(show_completed: bool) -> &'static str {
    if show_completed {
        ""
    } else {
        "AND completed = 0"
    }
}

/// Top-level (non-subtask) tasks due today or overdue.
pub fn today_tasks(conn: &Connection, show_completed: bool) -> Result<Vec<Task>> {
    let sql = format!(
        "SELECT {TASK_COLS} FROM tasks
         WHERE parent_id IS NULL AND due_date IS NOT NULL
           AND date(due_date) <= date('now','localtime') {}
         ORDER BY completed, priority, due_date, position, id",
        done_clause(show_completed)
    );
    collect(conn, &sql, &[])
}

/// Top-level tasks with a future due date.
pub fn upcoming_tasks(conn: &Connection, show_completed: bool) -> Result<Vec<Task>> {
    let sql = format!(
        "SELECT {TASK_COLS} FROM tasks
         WHERE parent_id IS NULL AND due_date IS NOT NULL
           AND date(due_date) > date('now','localtime') {}
         ORDER BY due_date, priority, position, id",
        done_clause(show_completed)
    );
    collect(conn, &sql, &[])
}

pub fn project_tasks(
    conn: &Connection,
    project_id: i64,
    show_completed: bool,
) -> Result<Vec<Task>> {
    let sql = format!(
        "SELECT {TASK_COLS} FROM tasks
         WHERE parent_id IS NULL AND project_id = ?1 {}
         ORDER BY completed, position, priority, id",
        done_clause(show_completed)
    );
    collect(conn, &sql, &[&project_id])
}

pub fn label_tasks(conn: &Connection, label_id: i64, show_completed: bool) -> Result<Vec<Task>> {
    let sql = format!(
        "SELECT {TASK_COLS} FROM tasks
         WHERE parent_id IS NULL AND id IN
           (SELECT task_id FROM task_labels WHERE label_id = ?1) {}
         ORDER BY completed, priority, due_date, id",
        done_clause(show_completed)
    );
    collect(conn, &sql, &[&label_id])
}

/// Full-text-ish search over title and notes.
pub fn search_tasks(conn: &Connection, query: &str) -> Result<Vec<Task>> {
    let like = format!("%{query}%");
    let sql = format!(
        "SELECT {TASK_COLS} FROM tasks
         WHERE parent_id IS NULL AND (title LIKE ?1 OR notes LIKE ?1)
         ORDER BY completed, priority, id"
    );
    collect(conn, &sql, &[&like])
}

/// Direct subtasks of a task.
pub fn subtasks(conn: &Connection, parent_id: i64, show_completed: bool) -> Result<Vec<Task>> {
    let sql = format!(
        "SELECT {TASK_COLS} FROM tasks
         WHERE parent_id = ?1 {} ORDER BY position, id",
        done_clause(show_completed)
    );
    collect(conn, &sql, &[&parent_id])
}

pub fn subtask_progress(conn: &Connection, parent_id: i64) -> Result<(i64, i64)> {
    let done: i64 = conn.query_row(
        "SELECT COUNT(*) FROM tasks WHERE parent_id = ?1 AND completed = 1",
        [parent_id],
        |r| r.get(0),
    )?;
    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM tasks WHERE parent_id = ?1",
        [parent_id],
        |r| r.get(0),
    )?;
    Ok((done, total))
}

/// Trainer Card aggregates, including a consecutive-day completion streak.
pub fn stats(conn: &Connection) -> Result<Stats> {
    let mut s = Stats {
        completed_total: conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE completed = 1",
            [],
            |r| r.get(0),
        )?,
        ..Stats::default()
    };
    s.completed_today = conn.query_row(
        "SELECT COUNT(*) FROM tasks
         WHERE completed = 1 AND date(completed_at) = date('now','localtime')",
        [],
        |r| r.get(0),
    )?;
    for (i, p) in (1..=4).enumerate() {
        s.open_by_priority[i] = conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE completed = 0 AND priority = ?1",
            [p],
            |r| r.get(0),
        )?;
    }

    // Streak: walk back day by day while each day has >= 1 completion.
    let mut stmt = conn.prepare(
        "SELECT DISTINCT date(completed_at) FROM tasks
         WHERE completed = 1 AND completed_at IS NOT NULL
         ORDER BY date(completed_at) DESC",
    )?;
    let days: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<_>>()?;
    s.streak_days = compute_streak(&days);
    Ok(s)
}

/// Given completion dates (descending, `YYYY-MM-DD`), count consecutive days
/// ending today or yesterday.
fn compute_streak(days: &[String]) -> i64 {
    use chrono::{Duration, NaiveDate};
    let today = chrono::Local::now().date_naive();
    let parsed: Vec<NaiveDate> = days
        .iter()
        .filter_map(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .collect();
    if parsed.is_empty() {
        return 0;
    }
    // Anchor: the streak only counts if it reaches today or yesterday.
    let mut expected = today;
    if parsed[0] != today && parsed[0] != today - Duration::days(1) {
        return 0;
    }
    if parsed[0] == today - Duration::days(1) {
        expected = today - Duration::days(1);
    }
    let mut streak = 0;
    for d in parsed {
        if d == expected {
            streak += 1;
            expected -= Duration::days(1);
        } else if d < expected {
            break;
        }
    }
    streak
}
