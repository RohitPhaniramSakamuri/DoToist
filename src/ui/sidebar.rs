//! Left panel: navigation (Today / Upcoming / Inbox), projects, and labels.
//! The selectable-row order must match `App::sidebar_targets`.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem};

use super::{panel, theme};
use crate::app::App;
use crate::app::state::{Focus, View};

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let focused = app.focus == Focus::Sidebar;
    let block = panel("Trainer Menu", focused);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let targets = app.sidebar_targets();
    let cursor = app.sidebar_cursor;
    let mut items: Vec<ListItem> = Vec::new();

    // We render headers interleaved, so track which target index each row maps
    // to and highlight the selected one.
    let mut ti = 0usize; // index into `targets`

    items.push(header("NAVIGATION"));
    for (icon, label) in [("◓", "Today"), ("◇", "Upcoming"), ("✉", "Inbox")] {
        items.push(nav_row(
            icon,
            label,
            selected(focused, cursor, ti),
            &targets,
            ti,
            app,
        ));
        ti += 1;
    }

    items.push(ListItem::new(Line::from("")));
    items.push(header("ROUTES (PROJECTS)"));
    for p in &app.projects {
        if p.is_inbox {
            // Inbox already shown under navigation; skip its project row but
            // keep the target index aligned.
            ti += 1;
            continue;
        }
        let color = theme::type_color(&p.color);
        items.push(project_row(&p.name, color, selected(focused, cursor, ti)));
        ti += 1;
    }

    items.push(ListItem::new(Line::from("")));
    items.push(header("LABELS"));
    for l in &app.labels {
        let color = theme::type_color(&l.color);
        items.push(label_row(&l.name, color, selected(focused, cursor, ti)));
        ti += 1;
    }

    f.render_widget(List::new(items), inner);
}

fn selected(focused: bool, cursor: usize, target_idx: usize) -> bool {
    focused && cursor == target_idx
}

fn header(text: &str) -> ListItem<'static> {
    ListItem::new(Line::from(Span::styled(
        format!(" {text}"),
        Style::default()
            .fg(theme::EMERALD_DARK)
            .add_modifier(Modifier::BOLD),
    )))
}

fn row_style(sel: bool) -> Style {
    if sel {
        Style::default()
            .fg(theme::INK)
            .bg(theme::SELECT)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::TEXT)
    }
}

fn nav_row<'a>(
    icon: &str,
    label: &str,
    sel: bool,
    targets: &[View],
    ti: usize,
    app: &App,
) -> ListItem<'a> {
    let count = nav_count(targets.get(ti).copied(), app);
    let cstr = count.map(|c| format!(" {c}")).unwrap_or_default();
    line_row(format!(" {icon} {label}"), cstr, sel, theme::TEXT)
}

fn project_row<'a>(name: &str, color: ratatui::style::Color, sel: bool) -> ListItem<'a> {
    line_row(format!(" ● {name}"), String::new(), sel, color)
}

fn label_row<'a>(name: &str, color: ratatui::style::Color, sel: bool) -> ListItem<'a> {
    line_row(format!(" @ {name}"), String::new(), sel, color)
}

fn line_row<'a>(
    text: String,
    right: String,
    sel: bool,
    icon_color: ratatui::style::Color,
) -> ListItem<'a> {
    let base = row_style(sel);
    // Color the leading glyph unless selected (selection wins for contrast).
    let glyph_style = if sel { base } else { base.fg(icon_color) };
    let mut spans = vec![Span::styled(text, glyph_style)];
    if !right.is_empty() {
        spans.push(Span::styled(right, base.fg(theme::TEXT_DIM)));
    }
    ListItem::new(Line::from(spans).style(base))
}

fn nav_count(view: Option<View>, app: &App) -> Option<i64> {
    let view = view?;
    let n: i64 = match view {
        View::Today => app
            .conn
            .query_row(
                "SELECT COUNT(*) FROM tasks WHERE parent_id IS NULL AND completed = 0
                 AND due_date IS NOT NULL AND date(due_date) <= date('now','localtime')",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0),
        View::Inbox => app
            .conn
            .query_row(
                "SELECT COUNT(*) FROM tasks t JOIN projects p ON p.id = t.project_id
                 WHERE p.is_inbox = 1 AND t.parent_id IS NULL AND t.completed = 0",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0),
        _ => return None,
    };
    (n > 0).then_some(n)
}
