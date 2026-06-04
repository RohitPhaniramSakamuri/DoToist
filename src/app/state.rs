//! UI-facing state types: current view, panel focus, and modal state.

/// Which collection of tasks the center panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Today,
    Upcoming,
    Inbox,
    Project(i64),
    Label(i64),
}

/// Which of the three panels has keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Tasks,
    Detail,
}

impl Focus {
    pub fn next(self) -> Self {
        match self {
            Focus::Sidebar => Focus::Tasks,
            Focus::Tasks => Focus::Detail,
            Focus::Detail => Focus::Sidebar,
        }
    }
    pub fn prev(self) -> Self {
        match self {
            Focus::Sidebar => Focus::Detail,
            Focus::Tasks => Focus::Sidebar,
            Focus::Detail => Focus::Tasks,
        }
    }
}

/// What kind of text the input modal is collecting.
#[derive(Debug, Clone)]
pub enum InputKind {
    /// Quick-add a top-level task to the current view's project.
    QuickAdd,
    /// Add a subtask under the given parent task.
    Subtask { parent: i64 },
    /// Re-parse and overwrite an existing task from a quick-add line.
    EditTask { id: i64 },
    /// Edit the free-text notes of a task.
    EditNotes { id: i64 },
    /// Set/clear a task's due date from a natural-language phrase.
    DuePrompt { id: i64 },
    /// Create a new project.
    Project,
    /// Live search filter.
    Search,
}

/// A single-line text input overlay.
#[derive(Debug, Clone)]
pub struct InputModal {
    pub kind: InputKind,
    pub title: String,
    pub hint: String,
    pub buffer: String,
    pub cursor: usize,
}

impl InputModal {
    pub fn new(kind: InputKind, title: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            kind,
            title: title.into(),
            hint: hint.into(),
            buffer: String::new(),
            cursor: 0,
        }
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.buffer = text.into();
        self.cursor = self.buffer.chars().count();
        self
    }

    pub fn insert(&mut self, c: char) {
        let byte = byte_index(&self.buffer, self.cursor);
        self.buffer.insert(byte, c);
        self.cursor += 1;
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let start = byte_index(&self.buffer, self.cursor - 1);
        let end = byte_index(&self.buffer, self.cursor);
        self.buffer.replace_range(start..end, "");
        self.cursor -= 1;
    }

    pub fn move_left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn move_right(&mut self) {
        let len = self.buffer.chars().count();
        if self.cursor < len {
            self.cursor += 1;
        }
    }
}

fn byte_index(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}

/// The action a yes/no confirmation will perform.
#[derive(Debug, Clone)]
pub enum ConfirmAction {
    DeleteTask { id: i64 },
    DeleteProject { id: i64 },
}

/// A yes/no confirmation overlay.
#[derive(Debug, Clone)]
pub struct ConfirmModal {
    pub action: ConfirmAction,
    pub message: String,
}

/// The active modal, if any.
#[derive(Debug, Clone, Default)]
pub enum Modal {
    #[default]
    None,
    Input(InputModal),
    Confirm(ConfirmModal),
    Help,
}

impl Modal {
    pub fn is_open(&self) -> bool {
        !matches!(self, Modal::None)
    }
    pub fn is_text_input(&self) -> bool {
        matches!(self, Modal::Input(_))
    }
}

/// Lightweight signals the renderer turns into animations. Drained each frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    ViewChanged,
    ModalOpened,
    ModalClosed,
    TaskCompleted,
}
