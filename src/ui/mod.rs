//! Rendering. `draw` lays out the three panels plus header/status bars and
//! overlays any active modal. Pure view code — no DB or state mutation.

pub mod detail;
pub mod effects;
pub mod help;
pub mod modals;
pub mod sidebar;
pub mod splash;
pub mod tasklist;
pub mod theme;

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};

use crate::app::App;
use crate::app::state::{Focus, Modal};

/// A standard panel block: rounded by default, double emerald border + bold
/// title when focused (echoing the Emerald dialog box).
pub fn panel(title: &str, focused: bool) -> Block<'_> {
    let (border_color, border_type) = if focused {
        (theme::EMERALD, BorderType::Double)
    } else {
        (theme::BORDER, BorderType::Rounded)
    };
    let title_style = if focused {
        Style::default()
            .fg(theme::EMERALD)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::TEXT_DIM)
    };
    Block::default()
        .borders(Borders::ALL)
        .border_type(border_type)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(format!(" {title} "), title_style))
        .style(Style::default().bg(theme::BG))
}

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    // Paint the whole background.
    f.render_widget(Block::default().style(Style::default().bg(theme::BG)), area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // header
            Constraint::Min(5),    // body
            Constraint::Length(1), // status
        ])
        .split(area);

    draw_header(f, rows[0], app);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(26), // sidebar
            Constraint::Min(30),    // tasks
            Constraint::Length(40), // detail
        ])
        .split(rows[1]);

    sidebar::render(f, cols[0], app);
    tasklist::render(f, cols[1], app);
    detail::render(f, cols[2], app);

    draw_status(f, rows[2], app);

    // Overlays.
    match &app.modal {
        Modal::None => {}
        Modal::Help => help::render(f, area),
        Modal::Input(m) => modals::render_input(f, area, m),
        Modal::Confirm(c) => modals::render_confirm(f, area, c),
    }
}

fn draw_header(f: &mut Frame, area: Rect, app: &App) {
    let date = chrono::Local::now().format("%a %b %-d").to_string();
    let title = app.view_title();
    let line = Line::from(vec![
        Span::styled(" ◓ ", Style::default().fg(theme::FIRE)),
        Span::styled(
            "DoToist",
            Style::default()
                .fg(theme::EMERALD)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ·  ", Style::default().fg(theme::TEXT_MUTED)),
        Span::styled(
            title,
            Style::default()
                .fg(theme::SELECT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ·  ", Style::default().fg(theme::TEXT_MUTED)),
        Span::styled(
            format!("Streak {}🔥", app.stats.streak_days),
            Style::default().fg(theme::FIRE),
        ),
    ]);
    f.render_widget(
        Paragraph::new(line).style(Style::default().bg(theme::NAVY)),
        area,
    );
    // Right-aligned date.
    let dline = Line::from(Span::styled(
        format!("{date} "),
        Style::default().fg(theme::ICE),
    ))
    .alignment(ratatui::layout::Alignment::Right);
    f.render_widget(
        Paragraph::new(dline).style(Style::default().bg(theme::NAVY)),
        area,
    );
}

fn draw_status(f: &mut Frame, area: Rect, app: &App) {
    let hints = match app.focus {
        Focus::Sidebar => "↑↓ move · ⏎ open · p add route · d del route · m/[] music · ? help",
        _ => "↑↓ move · c done · x subtasks · e edit · d del · q add · m/[] music · ? help",
    };
    let status = Span::styled(
        format!(" {} ", app.status),
        Style::default()
            .fg(theme::INK)
            .bg(theme::SELECT)
            .add_modifier(Modifier::BOLD),
    );
    let hint = Span::styled(format!("  {hints}"), Style::default().fg(theme::TEXT_DIM));
    let music = Span::styled(
        format!("  Music {}", app.music_volume_label()),
        Style::default().fg(theme::TEXT_DIM),
    );
    f.render_widget(
        Paragraph::new(Line::from(vec![status, hint, music])).style(Style::default().bg(theme::BG)),
        area,
    );
}
