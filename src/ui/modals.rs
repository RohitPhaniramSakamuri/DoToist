//! Overlay dialogs styled as Emerald's cream text boxes (double green border).

use ratatui::Frame;
use ratatui::layout::{Alignment, Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};

use super::theme;
use crate::app::state::{ConfirmModal, InputModal};

/// Centered rect of the given absolute width/height (clamped to `area`).
pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    Rect::new(x, y, w, h)
}

/// The signature cream dialog box.
fn dialog<'a>(title: &'a str) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(theme::EMERALD_DARK))
        .title(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(theme::EMERALD_DARK)
                .add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(theme::CREAM).fg(theme::INK))
}

pub fn render_input(f: &mut Frame, area: Rect, m: &InputModal) {
    let rect = centered(area, 64.min(area.width.saturating_sub(4)).max(20), 6);
    f.render_widget(Clear, rect);
    let block = dialog(&m.title);
    let inner = block.inner(rect);
    f.render_widget(block, rect);

    let lines = vec![
        Line::from(Span::styled(
            &m.hint,
            Style::default().fg(theme::EMERALD_DARK),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("▶ ", Style::default().fg(theme::FIRE)),
            Span::styled(
                &m.buffer,
                Style::default().fg(theme::INK).add_modifier(Modifier::BOLD),
            ),
        ]),
    ];
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(theme::CREAM)),
        inner,
    );

    // Real terminal cursor at the edit position ("▶ " prefix = 2 cols).
    let cx = inner.x + 2 + m.cursor as u16;
    let cy = inner.y + 2;
    if cx < inner.right() && cy < inner.bottom() {
        f.set_cursor_position(Position::new(cx, cy));
    }
}

pub fn render_confirm(f: &mut Frame, area: Rect, c: &ConfirmModal) {
    let rect = centered(area, 64.min(area.width.saturating_sub(4)).max(20), 5);
    f.render_widget(Clear, rect);
    let block = dialog("Confirm");
    let inner = block.inner(rect);
    f.render_widget(block, rect);

    let lines = vec![
        Line::from(Span::styled(
            &c.message,
            Style::default().fg(theme::INK).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "[y]",
                Style::default()
                    .fg(theme::FIRE)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" confirm   ", Style::default().fg(theme::INK)),
            Span::styled(
                "[n/Esc]",
                Style::default()
                    .fg(theme::EMERALD_DARK)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" cancel", Style::default().fg(theme::INK)),
        ]),
    ];
    f.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .style(Style::default().bg(theme::CREAM)),
        inner,
    );
}
