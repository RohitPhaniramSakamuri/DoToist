//! Application state — the single source of truth. `App` owns the DB
//! connection; all writes funnel through `update`.

pub mod message;
pub mod state;
pub mod update;

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use rusqlite::Connection;

use crate::db::{self, Label, Project, Stats, Task};
use state::{Focus, Modal, Signal, View};

pub const MUSIC_VOLUME_STEP: u8 = 10;
pub const MUSIC_VOLUME_MAX_STEPS: u8 = 10;
pub const MUSIC_VOLUME_DEFAULT_STEPS: u8 = 4;

pub struct App {
    pub conn: Connection,

    // Loaded reference data
    pub projects: Vec<Project>,
    pub labels: Vec<Label>,
    pub stats: Stats,

    // Current view & selection
    pub view: View,
    pub focus: Focus,
    pub tasks: Vec<Task>,
    pub task_cursor: usize,
    pub sidebar_cursor: usize,

    // Subtasks
    pub expanded: HashSet<i64>,
    pub subtasks: HashMap<i64, Vec<Task>>,

    // Modes
    pub show_completed: bool,
    pub search_query: Option<String>,
    pub modal: Modal,
    pub music_volume_steps: u8,
    pub music_muted: bool,

    // UX
    pub status: String,
    pub should_quit: bool,
    pub signals: Vec<Signal>,
}

impl App {
    pub fn new(conn: Connection) -> Result<Self> {
        let mut app = Self {
            conn,
            projects: Vec::new(),
            labels: Vec::new(),
            stats: Stats::default(),
            view: View::Today,
            focus: Focus::Tasks,
            tasks: Vec::new(),
            task_cursor: 0,
            sidebar_cursor: 0,
            expanded: HashSet::new(),
            subtasks: HashMap::new(),
            show_completed: false,
            search_query: None,
            modal: Modal::None,
            music_volume_steps: MUSIC_VOLUME_DEFAULT_STEPS,
            music_muted: false,
            status: "Welcome, Trainer! Press ? for help.".into(),
            should_quit: false,
            signals: Vec::new(),
        };
        app.reload()?;
        Ok(app)
    }

    /// Ordered list of selectable sidebar views (must match `ui::sidebar`).
    pub fn sidebar_targets(&self) -> Vec<View> {
        let mut v = vec![View::Today, View::Upcoming, View::Inbox];
        v.extend(
            self.projects
                .iter()
                .filter(|p| !p.is_inbox)
                .map(|p| View::Project(p.id)),
        );
        v.extend(self.labels.iter().map(|l| View::Label(l.id)));
        v
    }

    /// Refresh reference data, the current view's tasks, expanded subtasks,
    /// and stats from the DB. Cursors are clamped to valid ranges.
    pub fn reload(&mut self) -> Result<()> {
        self.projects = db::queries::list_projects(&self.conn)?;
        self.labels = db::queries::list_labels(&self.conn)?;
        self.stats = db::queries::stats(&self.conn)?;

        self.tasks = if let Some(q) = &self.search_query {
            db::queries::search_tasks(&self.conn, q)?
        } else {
            match self.view {
                View::Today => db::queries::today_tasks(&self.conn, self.show_completed)?,
                View::Upcoming => db::queries::upcoming_tasks(&self.conn, self.show_completed)?,
                View::Inbox => {
                    let id = db::queries::inbox_project_id(&self.conn)?;
                    db::queries::project_tasks(&self.conn, id, self.show_completed)?
                }
                View::Project(id) => {
                    db::queries::project_tasks(&self.conn, id, self.show_completed)?
                }
                View::Label(id) => db::queries::label_tasks(&self.conn, id, self.show_completed)?,
            }
        };

        // Reload subtasks for any expanded, still-present parents.
        let present: HashSet<i64> = self.tasks.iter().map(|t| t.id).collect();
        self.expanded.retain(|id| present.contains(id));
        self.subtasks.clear();
        let expanded: Vec<i64> = self.expanded.iter().copied().collect();
        for id in expanded {
            let subs = db::queries::subtasks(&self.conn, id, self.show_completed)?;
            self.subtasks.insert(id, subs);
        }

        self.clamp_cursors();
        Ok(())
    }

    fn clamp_cursors(&mut self) {
        if self.task_cursor >= self.tasks.len() {
            self.task_cursor = self.tasks.len().saturating_sub(1);
        }
        let targets = self.sidebar_targets().len();
        if self.sidebar_cursor >= targets {
            self.sidebar_cursor = targets.saturating_sub(1);
        }
    }

    pub fn current_task(&self) -> Option<&Task> {
        self.tasks.get(self.task_cursor)
    }

    pub fn current_project_name(&self, id: i64) -> &str {
        self.projects
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.as_str())
            .unwrap_or("?")
    }

    pub fn view_title(&self) -> String {
        if let Some(q) = &self.search_query {
            return format!("Search: {q}");
        }
        match self.view {
            View::Today => "Today".into(),
            View::Upcoming => "Upcoming".into(),
            View::Inbox => "Inbox".into(),
            View::Project(id) => self.current_project_name(id).to_string(),
            View::Label(id) => self
                .labels
                .iter()
                .find(|l| l.id == id)
                .map(|l| format!("@{}", l.name))
                .unwrap_or_else(|| "Label".into()),
        }
    }

    pub fn select_sidebar_view(&mut self, view: View) {
        if let Some(idx) = self.sidebar_targets().iter().position(|&v| v == view) {
            self.sidebar_cursor = idx;
        }
    }

    pub fn music_volume_percent(&self) -> u8 {
        if self.music_muted {
            0
        } else {
            self.music_volume_steps * MUSIC_VOLUME_STEP
        }
    }

    pub fn music_volume_label(&self) -> String {
        let volume = self.music_volume_percent();
        if volume == 0 {
            "off".into()
        } else {
            format!("{volume}%")
        }
    }
}
