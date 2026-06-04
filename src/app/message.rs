//! Every user intent, decoupled from key bindings (mapping lives in `main`).

/// Messages are the only way to mutate `App` (handled in `update`).
#[derive(Debug, Clone)]
pub enum Message {
    Quit,

    // Focus / navigation
    FocusNext,
    FocusPrev,
    MoveUp,
    MoveDown,
    MoveTop,
    MoveBottom,
    /// Activate the focused sidebar entry (switch view).
    Activate,

    // Task actions
    ToggleComplete,
    ToggleExpand,
    SetPriority(u8),
    ToggleShowCompleted,
    MusicVolumeDown,
    MusicVolumeUp,
    ToggleMusicMuted,

    // Modals
    OpenQuickAdd,
    OpenSubtask,
    OpenEdit,
    OpenEditNotes,
    OpenDuePrompt,
    OpenProject,
    OpenConfirmDelete,
    OpenSearch,
    OpenHelp,

    // Modal interaction
    CloseModal,
    SubmitModal,
    ConfirmYes,
    InputChar(char),
    InputBackspace,
    InputLeft,
    InputRight,
}
