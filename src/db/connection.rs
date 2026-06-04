//! Database open, migration, and first-run seeding.

use anyhow::{Context, Result};
use rusqlite::Connection;
use std::path::PathBuf;

/// Ordered migrations. Index 0 is applied when `user_version` is 0, index 1
/// when it is 1, and so on; after applying, `user_version` is bumped to the
/// migration count. To add a schema change, append a new
/// `include_str!("../../migrations/V2__*.sql")` entry here — each runs exactly
/// once, tracked via SQLite's `user_version` PRAGMA.
const MIGRATIONS: &[&str] = &[include_str!("../../migrations/V1__initial_schema.sql")];

/// Apply any migrations newer than the DB's current `user_version`.
fn run_migrations(conn: &mut Connection) -> Result<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let current = current as usize;
    if current >= MIGRATIONS.len() {
        return Ok(());
    }
    let tx = conn.transaction()?;
    for (idx, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        tx.execute_batch(sql)
            .with_context(|| format!("applying migration V{}", idx + 1))?;
    }
    // PRAGMA can't be parameterized; the value is a trusted constant.
    tx.execute_batch(&format!("PRAGMA user_version = {}", MIGRATIONS.len()))?;
    tx.commit()?;
    Ok(())
}

/// Resolve the on-disk DB path: `~/.local/share/dotoist/dotoist.db`.
pub fn default_db_path() -> Result<PathBuf> {
    let mut dir =
        dirs::data_dir().context("could not resolve a data directory for this platform")?;
    dir.push("dotoist");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating data dir {dir:?}"))?;
    dir.push("dotoist.db");
    Ok(dir)
}

/// Open (creating if needed) the DB at `path`, run migrations, enable foreign
/// keys, and seed sample data when the DB is empty.
pub fn open(path: &PathBuf) -> Result<Connection> {
    let mut conn = Connection::open(path).with_context(|| format!("opening database {path:?}"))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    run_migrations(&mut conn).context("running database migrations")?;
    seed_if_empty(&conn)?;
    Ok(conn)
}

/// Open an in-memory DB (used by tests).
#[cfg(test)]
pub fn open_in_memory() -> Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    run_migrations(&mut conn)?;
    Ok(conn)
}

/// Insert a small, Pokémon-flavored starter dataset the first time the app runs
/// (when no projects exist). Always ensures an Inbox project exists.
fn seed_if_empty(conn: &Connection) -> Result<()> {
    let project_count: i64 = conn.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))?;
    if project_count > 0 {
        return Ok(());
    }

    // Inbox is special: every loose task lands here.
    conn.execute(
        "INSERT INTO projects (name, color, position, is_inbox) VALUES ('Inbox', 'normal', 0, 1)",
        [],
    )?;
    let inbox_id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO projects (name, color, position, is_inbox) VALUES ('Gym Challenge', 'fire', 1, 0)",
        [],
    )?;
    let gym_id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO projects (name, color, position, is_inbox) VALUES ('Pokédex', 'water', 2, 0)",
        [],
    )?;
    let dex_id = conn.last_insert_rowid();

    for (name, color) in [
        ("urgent", "fire"),
        ("research", "psychic"),
        ("daily", "electric"),
    ] {
        conn.execute(
            "INSERT INTO labels (name, color) VALUES (?1, ?2)",
            rusqlite::params![name, color],
        )?;
    }
    let lbl_daily: i64 =
        conn.query_row("SELECT id FROM labels WHERE name='daily'", [], |r| r.get(0))?;
    let lbl_urgent: i64 = conn.query_row("SELECT id FROM labels WHERE name='urgent'", [], |r| {
        r.get(0)
    })?;

    let today = chrono::Local::now()
        .date_naive()
        .format("%Y-%m-%d")
        .to_string();

    // (project, parent, title, notes, priority, due, recurrence)
    type SeedTask<'a> = (
        i64,
        Option<i64>,
        &'a str,
        &'a str,
        i64,
        Option<&'a str>,
        Option<&'a str>,
    );
    let seed_tasks: &[SeedTask] = &[
        (
            inbox_id,
            None,
            "Welcome to DoToist!",
            "Press ? for keybindings. Press q to add a task.",
            4,
            Some(&today),
            None,
        ),
        (
            gym_id,
            None,
            "Defeat Roxanne (Rustboro Gym)",
            "Rock type — bring a Grass or Water mon.",
            1,
            Some(&today),
            None,
        ),
        (gym_id, None, "Train team to Lv. 20", "", 2, None, None),
        (
            dex_id,
            None,
            "Catch a Ralts on Route 102",
            "",
            3,
            Some(&today),
            None,
        ),
        (
            dex_id,
            None,
            "Heal team at Pokémon Center",
            "Daily upkeep.",
            4,
            Some(&today),
            Some("every day"),
        ),
    ];

    for (proj, parent, title, notes, prio, due, rec) in seed_tasks {
        conn.execute(
            "INSERT INTO tasks (project_id, parent_id, title, notes, priority, due_date, recurrence)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![proj, parent, title, notes, prio, due, rec],
        )?;
    }

    // A couple of subtasks under the gym task.
    let gym_task: i64 = conn.query_row(
        "SELECT id FROM tasks WHERE title LIKE 'Defeat Roxanne%'",
        [],
        |r| r.get(0),
    )?;
    for (sub, prio) in [("Stock up on Potions", 3), ("Save before the battle", 2)] {
        conn.execute(
            "INSERT INTO tasks (project_id, parent_id, title, priority) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![gym_id, gym_task, sub, prio],
        )?;
    }

    // Label a few tasks.
    conn.execute(
        "INSERT INTO task_labels (task_id, label_id)
         SELECT id, ?1 FROM tasks WHERE recurrence IS NOT NULL",
        [lbl_daily],
    )?;
    conn.execute(
        "INSERT INTO task_labels (task_id, label_id)
         SELECT id, ?1 FROM tasks WHERE priority = 1",
        [lbl_urgent],
    )?;

    Ok(())
}
