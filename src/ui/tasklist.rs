//! Center panel: the task list for the current view, with inline subtasks.

use chrono::{Local, NaiveDate};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, Paragraph};

use super::{panel, theme};
use crate::app::App;
use crate::app::state::Focus;
use crate::db::Task;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let focused = matches!(app.focus, Focus::Tasks);
    let title = format!(
        "{}  ({})",
        app.view_title(),
        app.tasks.iter().filter(|t| !t.completed).count()
    );
    let block = panel(&title, focused);
    let inner = block.inner(area);
    f.render_widget(block, area);

    if app.tasks.is_empty() {
        let empty = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                "  ◓  No tasks here!",
                Style::default()
                    .fg(theme::TEXT_DIM)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "  Press q to catch a new one.",
                Style::default().fg(theme::TEXT_MUTED),
            )),
        ]);
        f.render_widget(empty, inner);
        return;
    }

    let today = Local::now().date_naive();
    let mut items: Vec<ListItem> = Vec::new();

    for (i, task) in app.tasks.iter().enumerate() {
        let selected = focused && i == app.task_cursor;
        items.push(task_row(task, app, selected, today, false));

        if app.expanded.contains(&task.id)
            && let Some(subs) = app.subtasks.get(&task.id)
        {
            for sub in subs {
                items.push(task_row(sub, app, false, today, true));
            }
        }
    }

    f.render_widget(List::new(items), inner);
}

fn task_row<'a>(
    task: &Task,
    app: &App,
    selected: bool,
    today: NaiveDate,
    sub: bool,
) -> ListItem<'a> {
    let base = if selected {
        Style::default()
            .fg(theme::INK)
            .bg(theme::SELECT)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::TEXT)
    };

    let mut spans: Vec<Span> = Vec::new();

    // Indent + tree glyph for subtasks.
    spans.push(Span::styled(
        if sub { "   └ " } else { " " }.to_string(),
        base,
    ));

    // Checkbox / pokeball.
    let (check, check_color) = if task.completed {
        ("◉", theme::EMERALD)
    } else {
        ("◓", theme::priority_color(task.priority))
    };
    spans.push(Span::styled(
        check,
        if selected {
            base
        } else {
            Style::default().fg(check_color)
        },
    ));

    // Priority pip (skip for default P4 to reduce noise).
    if !task.completed && task.priority != crate::db::Priority::P4 {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            theme::priority_glyph(task.priority),
            if selected {
                base
            } else {
                Style::default().fg(theme::priority_color(task.priority))
            },
        ));
    }

    // Title (strikethrough-dim when done).
    let title_style = if task.completed {
        base.fg(if selected {
            theme::INK
        } else {
            theme::TEXT_MUTED
        })
        .add_modifier(Modifier::CROSSED_OUT)
    } else {
        base
    };
    spans.push(Span::styled(format!(" {}", task.title), title_style));

    // Subtask progress badge.
    if !sub {
        let (done, total) =
            crate::db::queries::subtask_progress(&app.conn, task.id).unwrap_or((0, 0));
        if total > 0 {
            spans.push(Span::styled(
                format!("  ⊞ {done}/{total}"),
                if selected {
                    base
                } else {
                    Style::default().fg(theme::ICE)
                },
            ));
        }
    }

    // Recurrence marker.
    if task.recurrence.is_some() {
        spans.push(Span::styled(
            "  ⟳",
            if selected {
                base
            } else {
                Style::default().fg(theme::PSYCHIC)
            },
        ));
    }

    // Due chip.
    if let Some(due) = task.due_date.as_deref().and_then(parse) {
        let overdue = due < today && !task.completed;
        let color = if overdue { theme::FIRE } else { theme::ICE };
        spans.push(Span::styled(
            format!("  {}", crate::dates::humanize(due, today)),
            if selected {
                base
            } else {
                Style::default().fg(color)
            },
        ));
    }

    // Labels.
    for l in &task.labels {
        spans.push(Span::styled(
            format!("  @{}", l.name),
            if selected {
                base
            } else {
                Style::default().fg(theme::type_color(&l.color))
            },
        ));
    }

    ListItem::new(Line::from(spans).style(base))
}

fn parse(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}
