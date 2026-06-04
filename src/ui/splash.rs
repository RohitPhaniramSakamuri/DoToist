//! Animated splash title screen (the tachyonfx sweep-in is applied in `main`).

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::theme;

const LOGO: &[&str] = &[
    "  ____        _____         _     _   ",
    " |  _ \\  ___ |_   _|__  ___| |_  | |_ ",
    " | | | |/ _ \\  | |/ _ \\/ __| __| | __|",
    " | |_| | (_) | | | (_) \\__ \\ |_  | |_ ",
    " |____/ \\___/  |_|\\___/|___/\\__|  \\__|",
];

pub fn render(f: &mut Frame, area: Rect) {
    f.render_widget(
        ratatui::widgets::Block::default().style(Style::default().bg(theme::BG)),
        area,
    );

    // Subtle vertical gradient through the emerald range.
    let gradient = [
        theme::EMERALD,
        theme::GRASS,
        theme::GRASS,
        theme::EMERALD_DARK,
        theme::EMERALD_DARK,
    ];
    let mut lines: Vec<Line> = vec![Line::from("")];
    for (i, row) in LOGO.iter().enumerate() {
        let color = gradient.get(i).copied().unwrap_or(theme::EMERALD_DARK);
        lines.push(Line::from(Span::styled(
            row.to_string(),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "◓  A wild task manager appeared!  ◓",
        Style::default()
            .fg(theme::SELECT)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "press any key to begin",
        Style::default().fg(theme::TEXT_DIM),
    )));

    // Vertically center.
    let height = lines.len() as u16;
    let y = area.y + area.height.saturating_sub(height) / 2;
    let target = Rect::new(area.x, y, area.width, height.min(area.height));
    f.render_widget(Paragraph::new(lines).alignment(Alignment::Center), target);
}
