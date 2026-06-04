//! Right panel: selected-task detail (top) and the Trainer Card stats (bottom).

use chrono::{Local, NaiveDate};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use super::{panel, theme};
use crate::app::App;
use crate::app::state::Focus;
use crate::db::Task;
use crate::db::models::CompletionDay;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(8), Constraint::Length(18)])
        .split(area);

    render_detail(f, rows[0], app);
    render_trainer_card(f, rows[1], app);
}

fn render_detail(f: &mut Frame, area: Rect, app: &App) {
    let focused = matches!(app.focus, Focus::Detail);
    let block = panel("Pokédex Entry", focused);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let Some(task) = app.current_task() else {
        let hint = Paragraph::new(Line::from(Span::styled(
            " Select a task to inspect it.",
            Style::default().fg(theme::TEXT_MUTED),
        )));
        f.render_widget(hint, inner);
        return;
    };

    let today = Local::now().date_naive();
    let mut lines: Vec<Line> = vec![
        Line::from(Span::styled(
            task.title.clone(),
            Style::default()
                .fg(theme::TEXT)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];

    lines.push(field(
        "Route",
        app.current_project_name(task.project_id),
        theme::GRASS,
    ));
    lines.push(typed_field("Type", task));

    if let Some(due) = task.due_date.as_deref().and_then(parse) {
        let overdue = due < today && !task.completed;
        lines.push(field(
            "Due",
            &crate::dates::humanize(due, today),
            if overdue { theme::FIRE } else { theme::ICE },
        ));
    }
    if let Some(rec) = &task.recurrence {
        lines.push(field("Repeats", rec, theme::PSYCHIC));
    }
    lines.push(field(
        "Status",
        if task.completed {
            "Caught ◉"
        } else {
            "In the wild ◓"
        },
        if task.completed {
            theme::EMERALD
        } else {
            theme::SELECT
        },
    ));

    if !task.labels.is_empty() {
        let mut spans = vec![label_key("Labels")];
        for l in &task.labels {
            spans.push(Span::styled(
                format!("@{} ", l.name),
                Style::default().fg(theme::type_color(&l.color)),
            ));
        }
        lines.push(Line::from(spans));
    }

    let (done, total) = crate::db::queries::subtask_progress(&app.conn, task.id).unwrap_or((0, 0));
    if total > 0 {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            label_key("Subtasks"),
            Span::styled(format!("{done}/{total}  "), Style::default().fg(theme::ICE)),
            Span::styled(hp_bar(done, total, 12), Style::default().fg(theme::EMERALD)),
        ]));
    }

    if !task.notes.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "── Notes ──",
            Style::default().fg(theme::EMERALD_DARK),
        )));
        lines.push(Line::from(Span::styled(
            task.notes.clone(),
            Style::default().fg(theme::TEXT_DIM),
        )));
    }

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
}

fn render_trainer_card(f: &mut Frame, area: Rect, app: &App) {
    let block = panel("Trainer Card", false);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let s = &app.stats;
    let mut lines: Vec<Line> = Vec::new();

    lines.push(Line::from(vec![
        Span::styled("🔥 Streak  ", Style::default().fg(theme::FIRE)),
        Span::styled(
            format!(
                "{} day{}",
                s.streak_days,
                if s.streak_days == 1 { "" } else { "s" }
            ),
            Style::default()
                .fg(theme::TEXT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("   ◓ Today ", Style::default().fg(theme::SELECT)),
        Span::styled(
            s.completed_today.to_string(),
            Style::default().fg(theme::TEXT),
        ),
        Span::styled("   ◉ Total ", Style::default().fg(theme::EMERALD)),
        Span::styled(
            s.completed_total.to_string(),
            Style::default().fg(theme::TEXT),
        ),
    ]));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Catches",
        Style::default()
            .fg(theme::EMERALD_DARK)
            .add_modifier(Modifier::BOLD),
    )));
    lines.extend(completion_heatmap(&s.completion_days, inner.width));
    lines.push(Line::from(""));

    // Open tasks by priority (type-colored bars).
    let max = (*s.open_by_priority.iter().max().unwrap_or(&1)).max(1);
    let types = ["Fire", "Water", "Grass", "Normal"];
    let colors = [theme::FIRE, theme::WATER, theme::GRASS, theme::NORMAL];
    for i in 0..4 {
        let n = s.open_by_priority[i];
        let width = ((n as f64 / max as f64) * 16.0).round() as usize;
        lines.push(Line::from(vec![
            Span::styled(
                format!("P{} ", i + 1),
                Style::default().fg(colors[i]).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "█".repeat(width.max(if n > 0 { 1 } else { 0 })),
                Style::default().fg(colors[i]),
            ),
            Span::styled(
                format!(" {n} {}", types[i]),
                Style::default().fg(theme::TEXT_DIM),
            ),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(
            "Badges  ",
            Style::default()
                .fg(theme::EMERALD_DARK)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            badges(s.completed_total),
            Style::default().fg(theme::SELECT),
        ),
    ]));

    f.render_widget(Paragraph::new(lines), inner);
}

// --- helpers ---------------------------------------------------------------

fn label_key(k: &str) -> Span<'static> {
    Span::styled(
        format!("{k:<8} "),
        Style::default()
            .fg(theme::EMERALD_DARK)
            .add_modifier(Modifier::BOLD),
    )
}

fn field<'a>(key: &str, val: &str, color: ratatui::style::Color) -> Line<'a> {
    Line::from(vec![
        label_key(key),
        Span::styled(val.to_string(), Style::default().fg(color)),
    ])
}

fn typed_field<'a>(key: &str, task: &Task) -> Line<'a> {
    let c = theme::priority_color(task.priority);
    Line::from(vec![
        label_key(key),
        Span::styled(theme::priority_glyph(task.priority), Style::default().fg(c)),
        Span::styled(
            format!(" {} ({})", task.priority.type_name(), task.priority.label()),
            Style::default().fg(c),
        ),
    ])
}

/// A Pokémon-HP-bar-style fill for a fraction.
fn hp_bar(done: i64, total: i64, width: usize) -> String {
    if total == 0 {
        return " ".repeat(width);
    }
    let filled = ((done as f64 / total as f64) * width as f64).round() as usize;
    format!(
        "[{}{}]",
        "▰".repeat(filled),
        "▱".repeat(width.saturating_sub(filled))
    )
}

/// Earned gym badges scale with total completions (8 badges, Hoenn-style).
fn badges(total: i64) -> String {
    let thresholds = [1, 5, 10, 20, 35, 50, 75, 100];
    thresholds
        .iter()
        .map(|t| if total >= *t { '◆' } else { '◇' })
        .collect()
}

fn completion_heatmap(days: &[CompletionDay], width: u16) -> Vec<Line<'static>> {
    if days.is_empty() {
        return vec![Line::from(Span::styled(
            "No catches yet",
            Style::default().fg(theme::TEXT_MUTED),
        ))];
    }

    let max_weeks = ((width as usize).saturating_sub(2) / 2).clamp(4, 14);
    let weeks = (days.len() / 7).min(max_weeks).max(1);
    let visible_days = weeks * 7;
    let start = days.len().saturating_sub(visible_days);
    let visible = &days[start..];
    let today = Local::now().date_naive().format("%Y-%m-%d").to_string();

    (0..7)
        .map(|row| {
            let mut spans = Vec::with_capacity(weeks);
            for week in 0..weeks {
                let idx = week * 7 + row;
                if let Some(day) = visible.get(idx) {
                    let style = Style::default().fg(theme::contribution_color(day.count));
                    let (glyph, style) = if day.date == today {
                        ("▣ ", style.add_modifier(Modifier::BOLD))
                    } else {
                        ("■ ", style)
                    };
                    spans.push(Span::styled(glyph, style));
                }
            }
            Line::from(spans)
        })
        .collect()
}

fn parse(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}
