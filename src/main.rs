//! DoToist — a Pokémon-Emerald-themed TUI task manager.

mod app;
mod dates;
mod db;
mod music;
mod quickadd;
mod recurrence;
mod ui;

use std::path::PathBuf;
use std::time::Instant;

use anyhow::Result;
use clap::Parser;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use tachyonfx::{Duration as FxDuration, Effect, EffectRenderer};

use app::App;
use app::message::Message;
use app::state::Modal;

/// A super-aesthetic, Pokémon-themed CLI task manager.
#[derive(Parser, Debug)]
#[command(name = "dotoist", version, about)]
struct Cli {
    /// Use an alternate database file (default: ~/.local/share/dotoist/dotoist.db).
    #[arg(long)]
    db: Option<PathBuf>,
    /// Skip the animated splash screen.
    #[arg(long)]
    no_splash: bool,
}

const FRAME_BUDGET_MS: u64 = 16; // ~60 fps

fn main() -> Result<()> {
    let cli = Cli::parse();
    let db_path = match cli.db {
        Some(p) => p,
        None => db::default_db_path()?,
    };
    let conn = db::open(&db_path)?;
    let mut app = App::new(conn)?;
    let mut music = match music::MusicPlayer::start(app.music_volume_percent()) {
        Ok(player) => Some(player),
        Err(err) => {
            app.status = format!("Music unavailable: {err:#}");
            None
        }
    };

    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &mut app, cli.no_splash, &mut music);
    ratatui::restore();
    result
}

fn run(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    no_splash: bool,
    music: &mut Option<music::MusicPlayer>,
) -> Result<()> {
    let mut effects: Vec<Effect> = Vec::new();
    let mut last = Instant::now();

    if !no_splash {
        run_splash(terminal)?;
        last = Instant::now();
    }

    while !app.should_quit {
        // --- timing ---
        let now = Instant::now();
        let dt = FxDuration::from_millis((now - last).as_millis() as u32);
        last = now;

        // --- input ---
        if event::poll(std::time::Duration::from_millis(FRAME_BUDGET_MS))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && let Some(msg) = map_key(app, key)
        {
            app.update(msg)?;
            sync_music(app, music);
        }

        // --- signals -> effects ---
        for sig in app.signals.drain(..).collect::<Vec<_>>() {
            if let Some(eff) = ui::effects::for_signal(sig) {
                effects.push(eff);
            }
        }

        // --- render ---
        let area = terminal.get_frame().area();
        terminal.draw(|f| {
            ui::draw(f, app);
            for eff in effects.iter_mut() {
                f.render_effect(eff, area, dt);
            }
        })?;
        effects.retain(|e| !e.done());
    }
    Ok(())
}

fn sync_music(app: &mut App, music: &mut Option<music::MusicPlayer>) {
    if let Some(player) = music.as_mut() {
        player.set_volume(app.music_volume_percent());
    }
}

/// Animated startup splash. Returns when a key is pressed or the sweep settles.
fn run_splash(terminal: &mut DefaultTerminal) -> Result<()> {
    let mut effect = ui::effects::splash();
    let start = Instant::now();
    let mut last = Instant::now();

    loop {
        let now = Instant::now();
        let dt = FxDuration::from_millis((now - last).as_millis() as u32);
        last = now;

        let area = terminal.get_frame().area();
        terminal.draw(|f| {
            ui::splash::render(f, area);
            f.render_effect(&mut effect, area, dt);
        })?;

        if event::poll(std::time::Duration::from_millis(FRAME_BUDGET_MS))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            break;
        }
        // Auto-advance once the effect is done (with a brief hold).
        if effect.done() && start.elapsed().as_millis() > 1400 {
            break;
        }
        if start.elapsed().as_secs() > 6 {
            break; // safety
        }
    }
    Ok(())
}

/// Translate a key press into a `Message`, honoring the active modal.
fn map_key(app: &App, key: KeyEvent) -> Option<Message> {
    use KeyCode::*;

    // Global quit.
    if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, Char('c') | Esc) {
        return Some(Message::Quit);
    }

    // Text input modal: most keys are text.
    if app.modal.is_text_input() {
        return match key.code {
            Esc => Some(Message::CloseModal),
            Enter => Some(Message::SubmitModal),
            Backspace => Some(Message::InputBackspace),
            Left => Some(Message::InputLeft),
            Right => Some(Message::InputRight),
            Char(c) => Some(Message::InputChar(c)),
            _ => None,
        };
    }

    // Confirm modal: y/Enter confirms, anything else cancels.
    if matches!(app.modal, Modal::Confirm(_)) {
        return match key.code {
            Char('y') | Char('Y') | Enter => Some(Message::ConfirmYes),
            _ => Some(Message::CloseModal),
        };
    }

    // Help overlay: any key closes it.
    if matches!(app.modal, Modal::Help) {
        return Some(Message::CloseModal);
    }

    // Normal mode.
    match key.code {
        Char('Q') => Some(Message::Quit),
        Char('q') | Char('a') => Some(Message::OpenQuickAdd),
        Char('p') => Some(Message::OpenProject),
        Char('s') => Some(Message::OpenSubtask),
        Char('e') => Some(Message::OpenEdit),
        Char('n') => Some(Message::OpenEditNotes),
        Char('t') => Some(Message::OpenDuePrompt),
        Char('d') => Some(Message::OpenConfirmDelete),
        Char('c') => Some(Message::ToggleComplete),
        Char('x') => Some(Message::ToggleExpand),
        Char('C') => Some(Message::ToggleShowCompleted),
        Char('[') => Some(Message::MusicVolumeDown),
        Char(']') => Some(Message::MusicVolumeUp),
        Char('m') => Some(Message::ToggleMusicMuted),
        Char('/') => Some(Message::OpenSearch),
        Char('?') => Some(Message::OpenHelp),
        Char('1') => Some(Message::SetPriority(1)),
        Char('2') => Some(Message::SetPriority(2)),
        Char('3') => Some(Message::SetPriority(3)),
        Char('4') => Some(Message::SetPriority(4)),
        Char('j') | Down => Some(Message::MoveDown),
        Char('k') | Up => Some(Message::MoveUp),
        Char('g') | Home => Some(Message::MoveTop),
        Char('G') | End => Some(Message::MoveBottom),
        Tab | Char('l') | Right => Some(Message::FocusNext),
        BackTab | Char('h') | Left => Some(Message::FocusPrev),
        Enter => Some(Message::Activate),
        Esc => Some(Message::CloseModal), // clears an active search
        _ => None,
    }
}
