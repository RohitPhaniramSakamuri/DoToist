# ◓ DoToist

A **super-aesthetic, Pokémon-Emerald-themed** terminal task manager — a CLI take
on Todoist, built in Rust with [ratatui](https://ratatui.rs) and animated with
[tachyonfx](https://crates.io/crates/tachyonfx). Local-first, stored in SQLite.

```
 ____        _____         _     _
|  _ \  ___ |_   _|__  ___| |_  | |_
| | | |/ _ \  | |/ _ \/ __| __| | __|
| |_| | (_) | | | (_) \__ \ |_  | |_
|____/ \___/  |_|\___/|___/\__|  \__|
   A wild task manager appeared!
```

## Features

- **Three-panel TUI**: Trainer Menu (nav/projects/labels) · task list · Pokédex
  entry + Trainer Card.
- **Views**: Today, Upcoming, Inbox, per-project ("routes"), per-label.
- **Full task CRUD** with priorities **P1–P4 mapped to Pokémon types**
  (Fire/Water/Grass/Normal), subtasks, labels, notes, and due dates.
- **Quick-add natural language**: `ship build tomorrow p1 #Work @urgent every mon`
  parses title, date, priority, project, labels, and recurrence in one line.
- **Recurring tasks** (`every day`, `every weekday`, `every mon`, `every 3 days`,
  `every week`, `every month`) — completing one logs the completion and advances
  to the next occurrence, Todoist-style.
- **Search** (`/`), show/hide completed, and a **Trainer Card** with a completion
  **streak**, today/total counts, a GitHub-style catch heatmap, a type-colored
  priority breakdown, and earned gym **badges**.
- **Animations** (tachyonfx): splash sweep-in, modal coalesce, view slide-in, and
  a "Gotcha!" completion sweep.

## Install & run

```bash
cargo run --release
# options:
cargo run --release -- --no-splash          # skip the splash
cargo run --release -- --db /path/to.db     # use an alternate database
```

The database lives at `~/.local/share/dotoist/dotoist.db` and is seeded with a
small Hoenn-flavored starter set on first launch.

Background music uses `ffmpeg` and `ffplay`; install the `ffmpeg` package if
music is unavailable on launch.

## Keybindings

| Key | Action | Key | Action |
|-----|--------|-----|--------|
| `↑/↓` `j/k` | Move | `c` | Complete / reopen |
| `g` `G` | Top / bottom | `x` | Expand subtasks |
| `Tab` `h/l` | Cycle panels | `1`–`4` | Set priority |
| `⏎` | Open sidebar item | `t` | Set due date |
| `q` / `a` | Quick-add | `p` | Add project |
| `s` | Add subtask | `n` | Edit notes |
| `e` | Edit task | `d` | Delete task/project |
| `/` | Search | `C` | Toggle completed |
| `[` `]` | Music volume | `m` | Mute music |
| `?` | Help | `Esc` | Close / clear search |
| `Q` `Ctrl-C` `Ctrl-Esc` | Quit |  |  |

## Architecture

Elm-style single source of truth. `App` (in `src/app/`) owns all state including
the `rusqlite::Connection`; **`App::update(Message)` is the only place DB writes
happen**, and every write is followed by a reload so the UI always mirrors the
database. A ~60 fps crossterm loop in `src/main.rs` maps keys → `Message` →
`update` → render, ticking tachyonfx effects each frame.

```
migrations/V1__initial_schema.sql   schema (projects, labels, tasks, task_labels)
src/db/        connection + migrations + seed · models · read queries
src/app/       state · message · update (all writes)
src/ui/        theme · sidebar · tasklist · detail · modals · splash · help · effects
src/dates.rs   natural-language date parsing
src/recurrence.rs  recurrence rules + next-occurrence
src/quickadd.rs    one-line quick-add parser
```

### Migrations

Schema changes are migration-friendly via SQLite's `user_version` PRAGMA. To add
one, drop a `migrations/V2__*.sql` file and append it to the `MIGRATIONS` array
in `src/db/connection.rs`; it runs exactly once.

## Development

```bash
cargo test            # unit tests (dates, recurrence, quick-add)
cargo clippy          # lints (clean)
cargo fmt             # format
```
