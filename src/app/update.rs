//! `App::update` — the sole mutator. Each message performs its DB writes, then
//! `reload` re-reads state so the UI always reflects the database.

use anyhow::Result;
use chrono::Local;

use super::message::Message;
use super::state::{
    ConfirmAction, ConfirmModal, Focus, InputKind, InputModal, Modal, Signal, View,
};
use super::{App, MUSIC_VOLUME_DEFAULT_STEPS, MUSIC_VOLUME_MAX_STEPS};
use crate::db::Priority;
use crate::quickadd::{self, QuickAdd};
use crate::recurrence::Recurrence;

impl App {
    pub fn update(&mut self, msg: Message) -> Result<()> {
        // While a modal is open, route input to it first.
        if self.modal.is_open() {
            return self.update_modal(msg);
        }

        match msg {
            Message::Quit => self.should_quit = true,

            Message::FocusNext => self.focus = self.focus.next(),
            Message::FocusPrev => self.focus = self.focus.prev(),

            Message::MoveUp => self.move_cursor(-1),
            Message::MoveDown => self.move_cursor(1),
            Message::MoveTop => self.move_to_edge(true),
            Message::MoveBottom => self.move_to_edge(false),
            Message::Activate => self.activate()?,

            Message::ToggleComplete => self.toggle_complete()?,
            Message::ToggleExpand => self.toggle_expand()?,
            Message::SetPriority(p) => self.set_priority(p)?,
            Message::ToggleShowCompleted => {
                self.show_completed = !self.show_completed;
                self.status = if self.show_completed {
                    "Showing completed tasks".into()
                } else {
                    "Hiding completed tasks".into()
                };
                self.reload()?;
            }
            Message::MusicVolumeDown => self.adjust_music_volume(-1),
            Message::MusicVolumeUp => self.adjust_music_volume(1),
            Message::ToggleMusicMuted => self.toggle_music_muted(),

            Message::OpenQuickAdd => self.open_input(
                InputKind::QuickAdd,
                "Quick Add",
                "title  #project  @label  p1-p4  tomorrow  every mon",
                String::new(),
            ),
            Message::OpenSubtask => {
                if let Some(t) = self.current_task() {
                    let parent = t.id;
                    self.open_input(
                        InputKind::Subtask { parent },
                        "Add Subtask",
                        "title  p1-p4  tomorrow",
                        String::new(),
                    );
                }
            }
            Message::OpenEdit => {
                if let Some(t) = self.current_task() {
                    let id = t.id;
                    let prefill = self.edit_prefill(t);
                    self.open_input(
                        InputKind::EditTask { id },
                        "Edit Task",
                        "title  #project  @label  p1-p4  date  every ...",
                        prefill,
                    );
                }
            }
            Message::OpenEditNotes => {
                if let Some(t) = self.current_task() {
                    let id = t.id;
                    let notes = t.notes.clone();
                    self.open_input(
                        InputKind::EditNotes { id },
                        "Edit Notes",
                        "free text",
                        notes,
                    );
                }
            }
            Message::OpenDuePrompt => {
                if let Some(t) = self.current_task() {
                    let id = t.id;
                    let cur = t.due_date.clone().unwrap_or_default();
                    self.open_input(
                        InputKind::DuePrompt { id },
                        "Set Due Date",
                        "today  tomorrow  next fri  in 3 days  (empty = clear)",
                        cur,
                    );
                }
            }
            Message::OpenProject => self.open_input(
                InputKind::Project,
                "Add Project",
                "project route name",
                String::new(),
            ),
            Message::OpenConfirmDelete => self.open_confirm_delete()?,
            Message::OpenSearch => self.open_input(
                InputKind::Search,
                "Search",
                "type to filter by title or notes",
                self.search_query.clone().unwrap_or_default(),
            ),
            Message::OpenHelp => {
                self.modal = Modal::Help;
                self.signals.push(Signal::ModalOpened);
            }

            // With no modal open, Esc clears an active search filter.
            Message::CloseModal => {
                if self.search_query.is_some() {
                    self.search_query = None;
                    self.status = "Search cleared.".into();
                    self.reload()?;
                }
            }

            // Other modal-only messages ignored when no modal is open.
            Message::SubmitModal
            | Message::ConfirmYes
            | Message::InputChar(_)
            | Message::InputBackspace
            | Message::InputLeft
            | Message::InputRight => {}
        }
        Ok(())
    }

    // ---- Modal routing -----------------------------------------------------

    fn update_modal(&mut self, msg: Message) -> Result<()> {
        match (&mut self.modal, msg) {
            (_, Message::CloseModal) => self.close_modal(),
            (Modal::Help, _) => self.close_modal(), // any key closes help

            (Modal::Confirm(c), Message::ConfirmYes)
            | (Modal::Confirm(c), Message::SubmitModal) => {
                let action = c.action.clone();
                self.close_modal();
                match action {
                    ConfirmAction::DeleteTask { id } => {
                        self.delete_task(id)?;
                        self.status = "Task released.".into();
                        self.reload()?;
                    }
                    ConfirmAction::DeleteProject { id } => {
                        self.delete_project(id)?;
                    }
                }
            }
            (Modal::Confirm(_), _) => {} // ignore other keys

            (Modal::Input(m), Message::InputChar(ch)) => {
                m.insert(ch);
                self.live_search();
                self.reload_if_search()?;
            }
            (Modal::Input(m), Message::InputBackspace) => {
                m.backspace();
                self.live_search();
                self.reload_if_search()?;
            }
            (Modal::Input(m), Message::InputLeft) => m.move_left(),
            (Modal::Input(m), Message::InputRight) => m.move_right(),
            (Modal::Input(_), Message::SubmitModal) => self.submit_input()?,
            (Modal::Input(_), _) => {}

            (Modal::None, _) => {}
        }
        Ok(())
    }

    fn open_input(&mut self, kind: InputKind, title: &str, hint: &str, prefill: String) {
        self.modal = Modal::Input(InputModal::new(kind, title, hint).with_text(prefill));
        self.signals.push(Signal::ModalOpened);
    }

    fn close_modal(&mut self) {
        // Clearing a search when its modal closes returns to the normal view.
        if let Modal::Input(m) = &self.modal
            && matches!(m.kind, InputKind::Search)
        {
            self.search_query = None;
        }
        self.modal = Modal::None;
        self.signals.push(Signal::ModalClosed);
        let _ = self.reload();
    }

    /// Keep the live search filter in sync while typing in the search box.
    fn live_search(&mut self) {
        if let Modal::Input(m) = &self.modal
            && matches!(m.kind, InputKind::Search)
        {
            let q = m.buffer.trim().to_string();
            self.search_query = if q.is_empty() { None } else { Some(q) };
        }
    }

    fn reload_if_search(&mut self) -> Result<()> {
        if let Modal::Input(m) = &self.modal
            && matches!(m.kind, InputKind::Search)
        {
            return self.reload();
        }
        Ok(())
    }

    fn submit_input(&mut self) -> Result<()> {
        let Modal::Input(m) = &self.modal else {
            return Ok(());
        };
        let kind = m.kind.clone();
        let buffer = m.buffer.clone();
        let today = Local::now().date_naive();

        match kind {
            InputKind::Search => {
                // Keep the filter; just drop the input box (search persists).
                self.modal = Modal::None;
                self.signals.push(Signal::ModalClosed);
                return Ok(());
            }
            InputKind::QuickAdd => {
                if !buffer.trim().is_empty() {
                    let qa = quickadd::parse(&buffer, today);
                    let project_id = self.target_project(&qa)?;
                    self.insert_task(&qa, project_id, None)?;
                    self.status = format!("Caught: {}", truncate(&qa.title, 40));
                }
            }
            InputKind::Subtask { parent } => {
                if !buffer.trim().is_empty() {
                    let qa = quickadd::parse(&buffer, today);
                    let project_id = self.parent_project(parent)?;
                    self.insert_task(&qa, project_id, Some(parent))?;
                    self.expanded.insert(parent);
                    self.status = "Subtask added.".into();
                }
            }
            InputKind::EditTask { id } => {
                if !buffer.trim().is_empty() {
                    let qa = quickadd::parse(&buffer, today);
                    self.apply_edit(id, &qa)?;
                    self.status = "Task updated.".into();
                }
            }
            InputKind::EditNotes { id } => {
                self.conn.execute(
                    "UPDATE tasks SET notes = ?1, updated_at = datetime('now') WHERE id = ?2",
                    rusqlite::params![buffer, id],
                )?;
                self.status = "Notes saved.".into();
            }
            InputKind::DuePrompt { id } => {
                let trimmed = buffer.trim();
                let due = if trimmed.is_empty() {
                    None
                } else {
                    crate::dates::parse_date_from(trimmed, today)
                        .map(|d| d.format("%Y-%m-%d").to_string())
                };
                if !trimmed.is_empty() && due.is_none() {
                    self.status = format!("Couldn't understand date: {trimmed}");
                } else {
                    self.conn.execute(
                        "UPDATE tasks SET due_date = ?1, updated_at = datetime('now') WHERE id = ?2",
                        rusqlite::params![due, id],
                    )?;
                    self.status = "Due date set.".into();
                }
            }
            InputKind::Project => {
                if let Some(view) = self.create_or_select_project(&buffer)? {
                    self.view = view;
                    self.search_query = None;
                    self.task_cursor = 0;
                    self.focus = Focus::Tasks;
                    self.signals.push(Signal::ViewChanged);
                }
            }
        }

        self.modal = Modal::None;
        self.signals.push(Signal::ModalClosed);
        self.reload()?;
        self.select_sidebar_view(self.view);
        Ok(())
    }

    // ---- Navigation --------------------------------------------------------

    fn move_cursor(&mut self, delta: isize) {
        match self.focus {
            Focus::Sidebar => {
                let len = self.sidebar_targets().len();
                self.sidebar_cursor = step(self.sidebar_cursor, delta, len);
            }
            _ => {
                let len = self.tasks.len();
                self.task_cursor = step(self.task_cursor, delta, len);
            }
        }
    }

    fn move_to_edge(&mut self, top: bool) {
        match self.focus {
            Focus::Sidebar => {
                self.sidebar_cursor = if top {
                    0
                } else {
                    self.sidebar_targets().len().saturating_sub(1)
                };
            }
            _ => {
                self.task_cursor = if top {
                    0
                } else {
                    self.tasks.len().saturating_sub(1)
                };
            }
        }
    }

    fn activate(&mut self) -> Result<()> {
        if self.focus == Focus::Sidebar {
            let targets = self.sidebar_targets();
            if let Some(&view) = targets.get(self.sidebar_cursor) {
                self.view = view;
                self.search_query = None;
                self.task_cursor = 0;
                self.focus = Focus::Tasks;
                self.signals.push(Signal::ViewChanged);
                self.reload()?;
            }
        }
        Ok(())
    }

    // ---- Music -------------------------------------------------------------

    fn adjust_music_volume(&mut self, delta: i8) {
        let next = (self.music_volume_steps as i16 + delta as i16)
            .clamp(0, MUSIC_VOLUME_MAX_STEPS as i16) as u8;
        self.music_volume_steps = next;
        self.music_muted = false;
        self.status = format!("Music volume: {}", self.music_volume_label());
    }

    fn toggle_music_muted(&mut self) {
        if self.music_muted {
            self.music_muted = false;
            if self.music_volume_steps == 0 {
                self.music_volume_steps = MUSIC_VOLUME_DEFAULT_STEPS;
            }
        } else {
            self.music_muted = true;
        }
        self.status = format!("Music volume: {}", self.music_volume_label());
    }

    // ---- Delete confirmations ---------------------------------------------

    fn open_confirm_delete(&mut self) -> Result<()> {
        if self.focus == Focus::Sidebar {
            self.open_confirm_delete_project()
        } else {
            self.open_confirm_delete_task();
            Ok(())
        }
    }

    fn open_confirm_delete_task(&mut self) {
        if let Some(t) = self.current_task() {
            self.modal = Modal::Confirm(ConfirmModal {
                action: ConfirmAction::DeleteTask { id: t.id },
                message: format!("Release \"{}\"? (y/n)", truncate(&t.title, 40)),
            });
            self.signals.push(Signal::ModalOpened);
        }
    }

    fn open_confirm_delete_project(&mut self) -> Result<()> {
        let targets = self.sidebar_targets();
        let Some(View::Project(id)) = targets.get(self.sidebar_cursor).copied() else {
            self.status = "Select a project route to delete.".into();
            return Ok(());
        };
        let Some(project) = self.projects.iter().find(|p| p.id == id).cloned() else {
            return Ok(());
        };
        if project.is_inbox {
            self.status = "Inbox cannot be deleted.".into();
            return Ok(());
        }

        let task_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE project_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        let task_word = if task_count == 1 { "task" } else { "tasks" };
        let message = if task_count > 0 {
            format!(
                "Delete route \"{}\" and release {task_count} {task_word}? (y/n)",
                truncate(&project.name, 34)
            )
        } else {
            format!("Delete route \"{}\"? (y/n)", truncate(&project.name, 44))
        };
        self.modal = Modal::Confirm(ConfirmModal {
            action: ConfirmAction::DeleteProject { id },
            message,
        });
        self.signals.push(Signal::ModalOpened);
        Ok(())
    }

    // ---- Task mutations ----------------------------------------------------

    fn toggle_complete(&mut self) -> Result<()> {
        let Some(task) = self.current_task() else {
            return Ok(());
        };
        let (id, completed, recurrence, due) = (
            task.id,
            task.completed,
            task.recurrence.clone(),
            task.due_date.clone(),
        );

        if completed {
            // Un-complete a one-off task.
            self.conn.execute(
                "UPDATE tasks SET completed = 0, completed_at = NULL WHERE id = ?1",
                [id],
            )?;
            self.status = "Task reopened.".into();
        } else if let Some(rule) = recurrence.as_deref().and_then(Recurrence::parse) {
            // Recurring: log a completed historical copy, advance the live task.
            self.log_recurring_completion(id)?;
            let base = due
                .as_deref()
                .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
                .unwrap_or_else(|| Local::now().date_naive());
            let next = rule.next(base).format("%Y-%m-%d").to_string();
            self.conn.execute(
                "UPDATE tasks SET due_date = ?1, updated_at = datetime('now') WHERE id = ?2",
                rusqlite::params![next, id],
            )?;
            self.status = format!("Done! Next up: {next}");
            self.signals.push(Signal::TaskCompleted);
        } else {
            self.conn.execute(
                "UPDATE tasks SET completed = 1, completed_at = datetime('now') WHERE id = ?1",
                [id],
            )?;
            self.status = "Gotcha! Task complete.".into();
            self.signals.push(Signal::TaskCompleted);
        }
        self.reload()
    }

    /// Insert a completed, non-recurring snapshot so streak/stats count the
    /// recurring task's completion without removing the live task.
    fn log_recurring_completion(&self, source_id: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO tasks (project_id, parent_id, title, notes, priority, due_date,
                                recurrence, completed, completed_at, position)
             SELECT project_id, parent_id, title, notes, priority, due_date,
                    NULL, 1, datetime('now'), position
             FROM tasks WHERE id = ?1",
            [source_id],
        )?;
        Ok(())
    }

    fn toggle_expand(&mut self) -> Result<()> {
        if let Some(t) = self.current_task() {
            let id = t.id;
            if self.expanded.contains(&id) {
                self.expanded.remove(&id);
            } else {
                self.expanded.insert(id);
            }
            self.reload()?;
        }
        Ok(())
    }

    fn set_priority(&mut self, p: u8) -> Result<()> {
        if let Some(t) = self.current_task() {
            let id = t.id;
            let prio = Priority::from_i64(p as i64).as_i64();
            self.conn.execute(
                "UPDATE tasks SET priority = ?1, updated_at = datetime('now') WHERE id = ?2",
                rusqlite::params![prio, id],
            )?;
            self.status = format!("Priority set to P{p}.");
            self.reload()?;
        }
        Ok(())
    }

    fn delete_task(&self, id: i64) -> Result<()> {
        // Subtasks cascade via the FK.
        self.conn.execute("DELETE FROM tasks WHERE id = ?1", [id])?;
        Ok(())
    }

    fn delete_project(&mut self, id: i64) -> Result<()> {
        let name = self
            .projects
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Project".into());
        let rows = self
            .conn
            .execute("DELETE FROM projects WHERE id = ?1 AND is_inbox = 0", [id])?;
        if rows == 0 {
            self.status = "Inbox cannot be deleted.".into();
            return self.reload();
        }

        if self.view == View::Project(id) {
            self.view = View::Inbox;
            self.search_query = None;
            self.task_cursor = 0;
            self.signals.push(Signal::ViewChanged);
        }
        self.expanded.clear();
        self.status = format!("Project deleted: {}", truncate(&name, 40));
        self.reload()?;
        self.select_sidebar_view(self.view);
        Ok(())
    }

    // ---- Insert / edit helpers --------------------------------------------

    fn create_or_select_project(&mut self, name: &str) -> Result<Option<View>> {
        let name = name.trim();
        if name.is_empty() {
            self.status = "Project name required.".into();
            return Ok(None);
        }

        if let Ok((id, is_inbox)) = self.conn.query_row(
            "SELECT id, is_inbox FROM projects WHERE name = ?1 COLLATE NOCASE LIMIT 1",
            [name],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)? != 0)),
        ) {
            self.status = format!("Project already exists: {}", truncate(name, 40));
            return Ok(Some(if is_inbox {
                View::Inbox
            } else {
                View::Project(id)
            }));
        }

        let position: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM projects WHERE is_inbox = 0",
            [],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO projects (name, color, position) VALUES (?1, 'grass', ?2)",
            rusqlite::params![name, position],
        )?;
        let id = self.conn.last_insert_rowid();
        self.status = format!("Project added: {}", truncate(name, 40));
        Ok(Some(View::Project(id)))
    }

    fn insert_task(&self, qa: &QuickAdd, project_id: i64, parent: Option<i64>) -> Result<()> {
        let priority = qa.priority.unwrap_or(Priority::P4).as_i64();
        let position = self.next_position(project_id, parent)?;
        self.conn.execute(
            "INSERT INTO tasks (project_id, parent_id, title, priority, due_date, recurrence, position)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                project_id,
                parent,
                qa.title,
                priority,
                qa.due.map(|d| d.format("%Y-%m-%d").to_string()),
                qa.recurrence,
                position
            ],
        )?;
        let task_id = self.conn.last_insert_rowid();
        self.set_labels(task_id, &qa.labels)?;
        Ok(())
    }

    fn apply_edit(&self, id: i64, qa: &QuickAdd) -> Result<()> {
        let priority = qa.priority.unwrap_or(Priority::P4).as_i64();
        // If the edit names a project, move the task there.
        let mut sql = String::from(
            "UPDATE tasks SET title = ?1, priority = ?2, due_date = ?3, recurrence = ?4,
             updated_at = datetime('now')",
        );
        if qa.project.is_some() {
            sql.push_str(", project_id = ?5");
        }
        sql.push_str(" WHERE id = ?6");

        let due = qa.due.map(|d| d.format("%Y-%m-%d").to_string());
        if let Some(name) = &qa.project {
            let pid = self.resolve_project(name)?;
            self.conn.execute(
                &sql,
                rusqlite::params![qa.title, priority, due, qa.recurrence, pid, id],
            )?;
        } else {
            // Param ?5 unused; bind id at ?6 position by reusing a NULL placeholder.
            let sql = sql.replace(", project_id = ?5", "");
            self.conn.execute(
                &sql.replace("?6", "?5"),
                rusqlite::params![qa.title, priority, due, qa.recurrence, id],
            )?;
        }
        // Replace labels with the edited set (only if any were specified).
        if !qa.labels.is_empty() {
            self.conn
                .execute("DELETE FROM task_labels WHERE task_id = ?1", [id])?;
            self.set_labels(id, &qa.labels)?;
        }
        Ok(())
    }

    fn set_labels(&self, task_id: i64, names: &[String]) -> Result<()> {
        for name in names {
            let label_id = self.resolve_label(name)?;
            self.conn.execute(
                "INSERT OR IGNORE INTO task_labels (task_id, label_id) VALUES (?1, ?2)",
                rusqlite::params![task_id, label_id],
            )?;
        }
        Ok(())
    }

    fn next_position(&self, project_id: i64, parent: Option<i64>) -> Result<i64> {
        let max: i64 = match parent {
            Some(p) => self.conn.query_row(
                "SELECT COALESCE(MAX(position), -1) FROM tasks WHERE parent_id = ?1",
                [p],
                |r| r.get(0),
            )?,
            None => self.conn.query_row(
                "SELECT COALESCE(MAX(position), -1) FROM tasks WHERE project_id = ?1 AND parent_id IS NULL",
                [project_id],
                |r| r.get(0),
            )?,
        };
        Ok(max + 1)
    }

    /// Project a new top-level task should land in, honoring an explicit
    /// `#project` token, else the current view, else Inbox.
    fn target_project(&self, qa: &QuickAdd) -> Result<i64> {
        if let Some(name) = &qa.project {
            return self.resolve_project(name);
        }
        match self.view {
            View::Project(id) => Ok(id),
            View::Inbox => crate::db::queries::inbox_project_id(&self.conn),
            _ => crate::db::queries::inbox_project_id(&self.conn),
        }
    }

    fn parent_project(&self, parent: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT project_id FROM tasks WHERE id = ?1",
            [parent],
            |r| r.get(0),
        )?)
    }

    fn resolve_project(&self, name: &str) -> Result<i64> {
        if let Ok(id) = self.conn.query_row(
            "SELECT id FROM projects WHERE name = ?1 COLLATE NOCASE",
            [name],
            |r| r.get::<_, i64>(0),
        ) {
            return Ok(id);
        }
        let position: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM projects",
            [],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO projects (name, color, position) VALUES (?1, 'grass', ?2)",
            rusqlite::params![name, position],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    fn resolve_label(&self, name: &str) -> Result<i64> {
        if let Ok(id) = self.conn.query_row(
            "SELECT id FROM labels WHERE name = ?1 COLLATE NOCASE",
            [name],
            |r| r.get::<_, i64>(0),
        ) {
            return Ok(id);
        }
        self.conn.execute(
            "INSERT INTO labels (name, color) VALUES (?1, 'electric')",
            [name],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Build a quick-add line that reproduces a task, for pre-filling Edit.
    fn edit_prefill(&self, task: &crate::db::Task) -> String {
        let mut parts = vec![task.title.clone()];
        if task.priority != Priority::P4 {
            parts.push(task.priority.label().to_lowercase());
        }
        if let Some(rec) = &task.recurrence {
            parts.push(rec.clone());
        } else if let Some(due) = &task.due_date {
            parts.push(due.clone());
        }
        for l in &task.labels {
            parts.push(format!("@{}", l.name));
        }
        parts.join(" ")
    }
}

// ---- Free helpers ----------------------------------------------------------

fn step(cursor: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let max = len as isize - 1;
    (cursor as isize + delta).clamp(0, max) as usize
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let head: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_in_memory;

    fn test_app() -> Result<App> {
        let conn = open_in_memory()?;
        conn.execute(
            "INSERT INTO projects (name, color, position, is_inbox)
             VALUES ('Inbox', 'normal', 0, 1)",
            [],
        )?;
        App::new(conn)
    }

    #[test]
    fn adds_project_and_selects_it() -> Result<()> {
        let mut app = test_app()?;

        app.update(Message::OpenProject)?;
        for ch in "Route 101".chars() {
            app.update(Message::InputChar(ch))?;
        }
        app.update(Message::SubmitModal)?;

        let project = app
            .projects
            .iter()
            .find(|p| p.name == "Route 101")
            .expect("project should be inserted");
        let view = View::Project(project.id);
        assert_eq!(app.view, view);
        assert_eq!(app.sidebar_targets().get(app.sidebar_cursor), Some(&view));
        assert_eq!(app.status, "Project added: Route 101");
        Ok(())
    }

    #[test]
    fn deleting_selected_project_cascades_tasks_and_falls_back_to_inbox() -> Result<()> {
        let mut app = test_app()?;
        app.conn.execute(
            "INSERT INTO projects (name, color, position) VALUES ('Route 102', 'grass', 1)",
            [],
        )?;
        let project_id = app.conn.last_insert_rowid();
        app.conn.execute(
            "INSERT INTO tasks (project_id, title) VALUES (?1, 'Catch a Seedot')",
            [project_id],
        )?;
        app.reload()?;
        app.view = View::Project(project_id);
        app.focus = Focus::Sidebar;
        app.select_sidebar_view(View::Project(project_id));

        app.update(Message::OpenConfirmDelete)?;
        assert!(matches!(app.modal, Modal::Confirm(_)));
        app.update(Message::ConfirmYes)?;

        assert_eq!(app.view, View::Inbox);
        assert!(!app.projects.iter().any(|p| p.id == project_id));
        let task_count: i64 = app
            .conn
            .query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))?;
        assert_eq!(task_count, 0);
        assert_eq!(app.status, "Project deleted: Route 102");
        Ok(())
    }
}
