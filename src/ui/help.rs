//! Keybinding cheat-sheet overlay (cream dialog box).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};

use super::modals::centered;
use super::theme;

const KEY_COL_WIDTH: usize = 22;

const BINDINGS: &[(&str, &str)] = &[
    ("↑/↓ j/k", "Move cursor"),
    ("g / G", "Jump to top / bottom"),
    ("Tab / S-Tab", "Cycle panels"),
    ("⏎", "Open sidebar item"),
    ("q", "Quick-add task"),
    ("p", "Add project"),
    ("s", "Add subtask"),
    ("e", "Edit task"),
    ("n", "Edit notes"),
    ("t", "Set due date"),
    ("c", "Complete / reopen"),
    ("x", "Expand subtasks"),
    ("1-4", "Set priority P1-P4"),
    ("d", "Delete task/project"),
    ("[ / ]", "Music volume"),
    ("m", "Mute music"),
    ("/", "Search"),
    ("C", "Toggle completed"),
    ("? ", "This help"),
    ("Q / Ctrl-C / Ctrl-Esc", "Quit"),
];

pub fn render(f: &mut Frame, area: Rect) {
    let rect = centered(area, 62, (BINDINGS.len() as u16) + 4);
    f.render_widget(Clear, rect);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(theme::EMERALD_DARK))
        .title(Span::styled(
            " ◓ Trainer Handbook ",
            Style::default()
                .fg(theme::EMERALD_DARK)
                .add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(theme::CREAM).fg(theme::INK));
    let inner = block.inner(rect);
    f.render_widget(block, rect);

    let lines: Vec<Line> = BINDINGS
        .iter()
        .map(|(k, d)| {
            Line::from(vec![
                Span::styled(
                    format!(" {k:<width$}", width = KEY_COL_WIDTH),
                    Style::default()
                        .fg(theme::FIRE)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" {d}"), Style::default().fg(theme::INK)),
            ])
        })
        .collect();

    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(theme::CREAM)),
        inner,
    );
}
