//! Speedrun history and per-run results, using the shared Rune card and typography tokens.

use std::collections::BTreeMap;

use app_core::tokens::{launcher as tk, Rgba, Theme, font};
use rune::{Key, KeyEvent, TextEdit, Tx, text_input};
use focus_engine::{FocusDb, SpeedrunTaskCompletion, Status, fmt};
use focus_ui::paint::color;
use notes_model::NotesDb;
use rune::{AppSpec, Color, Cx, El, Family, Icon, ScrollSpec, TextStyle, WindowOptions, WindowSpec, col, el, icon, row, text};

use crate::hub::{self, Cmd};

const SIZE: (f32, f32) = launcher::WINDOW_SIZE;
const WINDOW_RADIUS: f32 = 8.0;
const RESULTS_RADIUS: f32 = 6.67;
const RESULTS_PAD: f32 = 16.0;
const RESULTS_COLUMN: f32 = 90.0;
const ROW_RADIUS: f32 = 4.0;
const ROW_HEIGHT: f32 = 64.0;
const CONTROL_RADIUS: f32 = 4.0;

fn rgb(r: u8, g: u8, b: u8) -> Color {
    color(Rgba::rgba(r, g, b, 1.0))
}

static ICON_MINIMIZE: Icon = Icon::svg(
    "speedrun-minimize",
    r#"<svg viewBox="0 0 14 14" fill="none"><path d="M1 7h12" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/></svg>"#,
);
static ICON_CLOSE: Icon = Icon::svg(
    "speedrun-close",
    r#"<svg viewBox="0 0 14 14" fill="none"><path d="M2 2l10 10M12 2L2 12" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/></svg>"#,
);

#[derive(Default)]
pub(crate) struct History {
    runs: Vec<Run>,
    pub(crate) selected: Option<String>,
    search: TextEdit,
    cursor: usize,
    navigating: bool,
    actions: bool,
}

struct Run {
    id: String,
    title: String,
    note_id: Option<String>,
    date: i64,
    status: &'static str,
    tasks: Vec<SpeedrunTaskCompletion>,
}

impl History {
    pub(crate) fn load(db: &FocusDb, notes: &NotesDb, selected: Option<String>) -> Self {
        let note = |id: &str| notes.get(id).filter(|n| !n.is_deleted());
        let mut runs = BTreeMap::new();
        for saved in &db.speedrun_runs {
            runs.insert(saved.session_id.clone(), Run {
                id: saved.session_id.clone(),
                title: saved.list_title.clone(),
                note_id: note(&saved.note_id).map(|n| n.id.clone()),
                date: saved.ended_at,
                status: if saved.cancelled { "Cancelled" } else { "Completed" },
                tasks: Vec::new(),
            });
        }
        if let Some(session) = db.session.as_ref().filter(|s| s.status != Status::Completed)
            && let Some(run) = &session.speedrun
        {
            runs.insert(session.id.clone(), Run {
                id: session.id.clone(),
                title: run.list_title().to_owned(),
                note_id: note(&run.note_id).map(|n| n.id.clone()),
                date: session.started_at,
                status: if session.status == Status::Paused { "Paused" } else { "In progress" },
                tasks: Vec::new(),
            });
        }
        for task in &db.speedrun_task_history {
            let run = runs.entry(task.session_id.clone()).or_insert_with(|| {
                let source = note(&task.note_id);
                Run {
                    id: task.session_id.clone(),
                    title: source.map_or_else(|| "Todo List Speedrun".to_owned(), |n| notes_model::note_title(&n.markdown)),
                    note_id: source.map(|n| n.id.clone()),
                    date: task.completed_at,
                    status: "Earlier run",
                    tasks: Vec::new(),
                }
            });
            if run.status == "Earlier run" {
                run.date = run.date.max(task.completed_at);
            }
            run.tasks.push(task.clone());
        }
        let mut runs = runs.into_values().collect::<Vec<_>>();
        runs.sort_by_key(|run| std::cmp::Reverse(run.date));
        Self { runs, selected, ..Self::default() }
    }

    fn filtered(&self) -> impl Iterator<Item = &Run> {
        let q = self.search.text.trim().to_lowercase();
        self.runs.iter().filter(move |run| q.is_empty() || run.title.to_lowercase().contains(&q))
    }
}

pub(crate) fn spec() -> WindowSpec<History> {
    let spec = AppSpec {
        fonts: launcher::FONTS,
        on_key: Some(on_key),
        families: launcher::FAMILIES,
        ..AppSpec::new("Speedrun History", SIZE, History::default, view)
    };
    WindowSpec::new("speedrun-history", spec).options(WindowOptions {
        visible: false,
        borderless: true,
        transparent: true,
        min_size: Some((560.0, 380.0)),
        ..Default::default()
    })
}

/// Preview the production view without opening the coordinator or touching saved history.
#[cfg(debug_assertions)]
pub(crate) fn preview(results: bool) {
    let mut window = spec();
    window.options.visible = true;
    window.app.args(std::env::args().skip(2)).window_options(window.options)
        .init(move || {
            let runs = [
                ("Morning review", "Completed", 7),
                ("Inbox cleanup", "Completed", 4),
                ("Prepare design critique", "Completed", 6),
                ("Weekly planning", "Paused", 3),
                ("Project retrospective", "Completed", 5),
            ].into_iter().enumerate().map(|(i, (title, status, count))| {
                let id = format!("preview-{i}");
                let date = 1_746_787_800_000 - i as i64 * 86_400_000;
                let mut completed_at = date;
                let tasks = [
                    ("Review calendar", 94, 0),
                    ("Read team updates", 148, 12),
                    ("Triage priority messages", 192, 0),
                    ("Review yesterday’s notes", 126, 8),
                    ("Choose today’s priorities", 73, 0),
                    ("Block focus time", 64, 0),
                    ("Share the daily plan", 84, 0),
                ].into_iter().take(count).enumerate().rev().map(|(task_index, (task, active, pause))| {
                    let entry = SpeedrunTaskCompletion {
                        session_id: id.clone(), note_id: id.clone(), task_index, task: task.to_owned(),
                        elapsed_ms: active * 1000, paused_ms: Some(pause * 1000), completed_at,
                    };
                    completed_at -= (active + pause) * 1000;
                    entry
                }).collect::<Vec<_>>();
                Run { id: id.clone(), title: title.into(), note_id: Some(id), date, status,
                    tasks: tasks.into_iter().rev().collect() }
            }).collect();
            let mut state = History { runs, selected: results.then(|| "preview-0".to_owned()), ..History::default() };
            state.search.focused = !results;
            state
        }).run();
}

fn label(value: impl Into<String>, size: f32, weight: u16, tint: Rgba) -> El {
    text(value.into()).font(TextStyle::new(size, f32::from(weight))
        .family(Family::Named(font::UI[1])).lh((size * 1.35).round())).color(color(tint))
}

fn button(caption: &str, width: f32, theme: &Theme) -> El {
    row().role("button").label(caption).focusable(true)
        .size(width, 32.0).center().radius(CONTROL_RADIUS)
        .fill(color(theme.kbd)).hover_fill(color(theme.sel)).focus_ring(1.0, 1.0, color(theme.accent))
        .child(label(caption, 12.0, font::MEDIUM, theme.text))
}

fn date(ms: i64) -> String {
    let clock = dock::DockClock::from_epoch_ms(ms, crate::sys::utc_offset_minutes());
    format!("{} · {}", clock.date_text(), clock.time_text())
}

fn duration(ms: Option<i64>) -> String {
    ms.map_or_else(|| "—".to_owned(), fmt)
}

fn metadata(run: &Run) -> String {
    let count = run.tasks.len();
    let unit = if count == 1 { "task" } else { "tasks" };
    format!("{} · {} · {count} {unit} recorded", run.status, date(run.date))
}

fn view(state: &History, cx: &mut Cx<History>) -> El {
    let t = Theme::pick(cx.system_dark());
    let p = launcher::Pal::new(cx.system_dark());
    let pad = tk::PAD;
    let selected = state.selected.as_ref().and_then(|id| state.runs.iter().find(|run| &run.id == id));
    let radius = if selected.is_some() { RESULTS_RADIUS } else { WINDOW_RADIUS };
    let bg = if selected.is_some() { rgb(0x1A, 0x1A, 0x1A) } else { p.bg };
    let border = if selected.is_some() { rgb(0x34, 0x34, 0x34) } else { p.border };
    let mut card = col().key("history-card").pin(Some(pad), Some(pad), Some(pad), Some(pad))
        .radius(radius).fill(bg).border(tk::BORDER, border).role("dialog").label("Speedrun history");
    for shadow in p.shadow { card = card.box_shadow(shadow); }
    let inner = col().w_full().h_full().padding(tk::BORDER).clip_rounded(radius - tk::BORDER);
    let content = if let Some(run) = selected {
        inner.child(results(run))
    } else {
        let mut content = inner.child(search_bar(state, t, &p)).child(history(state, t)).child(footer(state, t, &p));
        if state.actions {
            let mut menu = col().pin(None, None, Some(8.0), Some(48.0)).w(216.0).padding(8.0)
                .radius(CONTROL_RADIUS).fill(p.panel).border(1.0, p.border).gap(4.0);
            if let Some(run) = state.filtered().nth(state.cursor) {
                let id = run.id.clone();
                menu = menu.child(button(action(run), 200.0, t).on_press(move |s: &mut History| {
                    s.actions = false;
                    s.selected = Some(id.clone());
                }));
            }
            menu = menu.child(button("Open Productivity Dock", 200.0, t).on_press(|_: &mut History| hub::send(Cmd::HistoryDock)))
                .child(button("Close history", 200.0, t).on_press(|_: &mut History| close()));
            content = content.child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_press(|s: &mut History| s.actions = false)).child(menu);
        }
        content
    };
    el().w_full().h_full().child(card.child(content))
}

fn close() {
    if let Some(h) = hub::hub() { h.speedrun_history.hide(); }
}

fn on_key(s: &mut History, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Escape {
        if s.actions { s.actions = false; }
        else if s.selected.take().is_some() { tx.focus("history-search", false); }
        else if hub::hub().is_none() { tx.quit(); }
        else { close(); }
        return true;
    }
    if let Some(id) = s.selected.as_deref() {
        if launcher::combo_matches(ev, "ctrl+o")
            && let Some(note_id) = s.runs.iter().find(|r| r.id == id).and_then(|r| r.note_id.clone())
        {
            hub::send(Cmd::SpeedrunSourceNote(note_id));
            return true;
        }
        return false;
    }
    if launcher::combo_matches(ev, "ctrl+k") {
        s.actions = !s.actions;
        return true;
    }
    match ev.key {
        Key::Tab => hub::send(Cmd::HistoryFiles(s.search.text.clone())),
        Key::Enter if !s.actions && (!s.navigating || s.filtered().next().is_none()) => hub::send(Cmd::HistoryDock),
        Key::Enter => {
            let id = s.filtered().nth(s.cursor).map(|r| r.id.clone());
            s.selected = id;
            s.actions = false;
        }
        Key::Down | Key::Up => {
            let last = s.filtered().count().saturating_sub(1);
            s.cursor = if ev.key == Key::Down { (s.cursor + 1).min(last) } else { s.cursor.saturating_sub(1) };
            s.navigating = true;
            if let Some(run) = s.filtered().nth(s.cursor) { tx.scroll_into_view(format!("speedrun-{}", run.id)); }
        }
        _ => return false,
    }
    true
}

fn search_bar(state: &History, t: &Theme, p: &launcher::Pal) -> El {
    use tk::searchbar as b;
    let style = TextStyle::new(b::INPUT_SIZE, 400.0).family(Family::Named(font::UI[1])).tracking(-0.185).lh(24.0);
    let placeholder = "Search for apps or commands…";
    row().h(b::HEIGHT).pl(20.0).pr(16.0).gap(b::GAP).center_y().window_drag()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.sep).border_layout()
        .child(row().w(b::LOGO_SLOT_W).center().child(launcher::raycast_logo(p, b::LOGO_SIZE)))
        .child(text_input(&state.search, style).key("history-search").label("Search speedruns").single_line()
            .grow(1.0).min_w(0.0).color(p.text).caret(p.text, p.accent.alpha(0.45))
            .placeholder(placeholder, p.placeholder).no_window_drag()
            .on_edit(|s: &mut History| &mut s.search)
            .on_input_change(|s: &mut History, tx| {
                s.cursor = 0;
                s.navigating = !s.search.text.is_empty();
                if let Some(run) = s.filtered().next() { tx.scroll_into_view(format!("speedrun-{}", run.id)); }
            }).on_input_key(on_key))
        .child(row().role("button").label("Search Files").h(b::HINT_HEIGHT).pl(b::HINT_PAD_LEFT)
            .pr(b::HINT_PAD_RIGHT).radius(CONTROL_RADIUS).gap(b::HINT_GAP).center_y().no_window_drag()
            .hover_fill(p.sel).on_press(|s: &mut History| hub::send(Cmd::HistoryFiles(s.search.text.clone())))
            .child(label("Search Files", b::HINT_SIZE, b::HINT_WEIGHT, t.text_2))
            .child(launcher::keycap(p, "tab", 400).radius(CONTROL_RADIUS)))
}

fn action(run: &Run) -> &'static str {
    match run.status { "In progress" | "Paused" => "View details", _ => "View results" }
}

fn history(state: &History, t: &Theme) -> El {
    let mut items = col().w_full();
    let mut runs = state.filtered().peekable();
    if runs.peek().is_none() {
        let message = if state.runs.is_empty() { "Start a Speedrun from a checklist in Notes." } else { "No matching Speedruns" };
        items = items.child(label(message, 13.0, font::REGULAR, t.text_2).ml(16.0));
    }
    for (i, run) in runs.enumerate() {
        let id = run.id.clone();
        let mut item = row().key(format!("speedrun-{}", run.id)).role("button").label(run.title.clone())
            .focusable(true).w_full().h(ROW_HEIGHT).px(16.0).py(12.0).gap(12.0).center_y().radius(ROW_RADIUS)
            .on_hover(move |s: &mut History| s.cursor = i)
            .on_press(move |s: &mut History| { s.cursor = i; s.selected = Some(id.clone()); })
            .child(col().grow(1.0).min_w(0.0).gap(4.0)
                .child(label(&run.title, 15.0, font::MEDIUM, t.text).truncate())
                .child(label(metadata(run), 12.0, font::REGULAR, t.text_2).truncate()))
            .child(row().w(72.0).justify_end().child(label(action(run), 12.0, font::MEDIUM, t.text_2)));
        if state.cursor == i { item = item.fill(color(t.sel)); }
        items = items.child(item);
    }
    let heading = text("Previous Speedruns").font(TextStyle::new(12.5, 500.0)
        .family(Family::Named(font::UI[1])).tracking(-0.062).lh(15.0)).color(color(t.text_2));
    col().w_full().grow(1.0).min_h(0.0).px(8.0).pt(12.0).pb(8.0).gap(8.0)
        .child(row().h(16.0).center_y().child(heading))
        .child(col().key("speedrun-history-list").w_full().grow(1.0).min_h(0.0)
            .scroll(ScrollSpec::default()).child(items))
}

fn footer(state: &History, t: &Theme, p: &launcher::Pal) -> El {
    use tk::footer as f;
    let control = |caption: &str, combo: &str, tint| row().role("button").label(caption)
        .h(f::BTN_HEIGHT).px(8.0).radius(CONTROL_RADIUS)
        .gap(f::BTN_GAP).center_y().hover_fill(p.sel).no_window_drag()
        .child(label(caption, f::BTN_SIZE, f::BTN_WEIGHT, tint))
        .child(combo.split('+').fold(row().gap(4.0).center_y(), |keys, k| {
            keys.child(launcher::keycap(p, k, f::KEY_WEIGHT).radius(CONTROL_RADIUS))
        }));
    let target = state.filtered().nth(state.cursor).filter(|_| state.navigating);
    let primary = if let Some(run) = target {
        let id = run.id.clone();
        control(action(run), "enter", t.text).on_press(move |s: &mut History| s.selected = Some(id.clone()))
    } else {
        control("Open Productivity Dock", "enter", t.text).on_press(|_: &mut History| hub::send(Cmd::HistoryDock))
    };
    row().key("history-footer").h(f::HEIGHT).px(8.0).justify_between().center_y().fill(p.footer).window_drag()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.sep).border_layout()
        .child(row().gap(12.0).center_y().min_w(0.0).shrink().child(launcher::notes_tile(18.0))
            .child(label("Speedrun history", f::LEFT_SIZE, f::LEFT_WEIGHT, t.text_2).shrink().truncate()))
        .child(row().gap(4.0).center_y().child(primary)
            .child(el().w(f::SEP_W).h(f::SEP_HEIGHT).mx(f::SEP_MARGIN_X).fill(p.footer_sep))
            .child(control("Actions", "ctrl+k", t.text_2).on_press(|s: &mut History| s.actions = !s.actions)))
}

fn results(run: &Run) -> El {
    let ink = rgb(0x0C, 0x0C, 0x0C);
    let text_primary = rgb(0xF2, 0xF2, 0xF2);
    let text_muted = rgb(0x9B, 0x9B, 0x9B);
    let active_green = rgb(0x59, 0xD4, 0x99);
    let title_bar = row()
        .key("speedrun-titlebar")
        .w_full()
        .h(32.0)
        .px(16.0)
        .center_y()
        .fill(rgb(0x30, 0x30, 0x30))
        .window_drag()
        .child(
            text("Raycast")
                .grow(1.0)
                .min_w(0.0)
                .font(TextStyle::new(10.0, 400.0).family(Family::Named(font::UI[1])).lh(12.22))
                .color(ink),
        )
        .child(
            row()
                .gap(20.0)
                .center_y()
                .child(
                    row()
                        .key("speedrun-minimize")
                        .role("button")
                        .label("Minimize")
                        .size(22.0, 22.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(Color::BLACK.alpha(0.08))
                        .no_window_drag()
                        .on_press(|_: &mut History| {
                            if let Some(h) = hub::hub() {
                                h.speedrun_history.minimize();
                            }
                        })
                        .child(icon(&ICON_MINIMIZE, 14.0).color(ink)),
                )
                .child(
                    row()
                        .key("speedrun-close")
                        .role("button")
                        .label("Close")
                        .size(22.0, 22.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(Color::BLACK.alpha(0.08))
                        .no_window_drag()
                        .on_press_tx(|_: &mut History, tx| {
                            if hub::hub().is_none() {
                                tx.quit();
                            } else {
                                close();
                            }
                        })
                        .child(icon(&ICON_CLOSE, 13.0).color(ink)),
                ),
        );

    let heading = col()
        .w_full()
        .gap(4.0)
        .child(
            text(&run.title)
                .w_full()
                .font(TextStyle::new(24.0, 500.0).family(Family::Named(font::UI[1])).lh(32.4))
                .color(text_primary)
                .truncate(),
        )
        .child(
            text(metadata(run))
                .w_full()
                .font(TextStyle::new(12.0, 400.0).family(Family::Named(font::UI[1])).lh(16.2))
                .color(text_muted)
                .truncate(),
        );

    let metrics = if run.tasks.is_empty() {
        row()
    } else {
        let active = run.tasks.iter().fold(0i64, |sum, task| sum.saturating_add(task.elapsed_ms));
        let paused = run.tasks.iter().try_fold(0i64, |sum, task| Some(sum.saturating_add(task.paused_ms?)));
        row()
            .w_full()
            .gap(8.0)
            .child(metric("Active", Some(active), active_green))
            .child(metric("Paused", paused, text_primary))
            .child(metric("Total", paused.map(|ms| active.saturating_add(ms)), text_primary))
    };

    col()
        .w_full()
        .h_full()
        .child(title_bar)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(RESULTS_PAD)
                .gap(16.0)
                .window_drag()
                .child(heading)
                .child(metrics)
                .child(task_list(run)),
        )
}

fn metric(name: &str, ms: Option<i64>, tint: Color) -> El {
    col()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .h(77.0)
        .padding(12.0)
        .gap(4.0)
        .radius(CONTROL_RADIUS)
        .fill(rgb(0x23, 0x23, 0x23))
        .child(
            text(name)
                .w_full()
                .font(TextStyle::new(12.0, 500.0).family(Family::Named(font::UI[1])).lh(16.2))
                .color(rgb(0xF2, 0xF2, 0xF2))
                .truncate(),
        )
        .child(
            text(duration(ms))
                .w_full()
                .font(TextStyle::new(24.0, 500.0).family(Family::Named(font::UI[1])).lh(32.4))
                .color(tint)
                .truncate(),
        )
}

fn task_list(run: &Run) -> El {
    let text_primary = rgb(0xF2, 0xF2, 0xF2);
    let text_muted = rgb(0x9B, 0x9B, 0x9B);
    let head_bg = Color::WHITE.alpha(0.039);
    let sep = Color::WHITE.alpha(0.09);

    if run.tasks.is_empty() {
        return text("No task times recorded for this run.")
            .font(TextStyle::new(13.0, 400.0).family(Family::Named(font::UI[1])).lh(17.55))
            .color(text_muted);
    }
    let cell = |value: String, tint: Color| {
        row()
            .w(RESULTS_COLUMN)
            .center_y()
            .child(
                text(value)
                    .font(TextStyle::new(13.0, 500.0).family(Family::Named(font::UI[1])).lh(17.55))
                    .color(tint)
                    .truncate(),
            )
    };
    let mut rows = col().w_full();
    for task in &run.tasks {
        rows = rows
            .child(
                row()
                    .key(format!("speedrun-task-{}", task.task_index))
                    .w_full()
                    .h(38.0)
                    .px(10.0)
                    .center_y()
                    .gap(8.0)
                    .child(
                        text(&task.task)
                            .grow(1.0)
                            .min_w(0.0)
                            .font(TextStyle::new(13.0, 400.0).family(Family::Named(font::UI[1])).lh(17.55))
                            .color(text_primary)
                            .truncate(),
                    )
                    .child(cell(fmt(task.elapsed_ms), text_primary))
                    .child(cell(duration(task.paused_ms), text_muted))
                    .child(cell(duration(task.paused_ms.map(|ms| ms.saturating_add(task.elapsed_ms))), text_primary)),
            )
            .child(el().w_full().h(1.0).fill(sep));
    }
    let mut table = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .px(10.0)
                .h(27.0)
                .center_y()
                .gap(8.0)
                .radius(ROW_RADIUS)
                .fill(head_bg)
                .child(
                    text("Task")
                        .grow(1.0)
                        .min_w(0.0)
                        .font(TextStyle::new(13.0, 500.0).family(Family::Named(font::UI[1])).lh(17.55))
                        .color(text_muted)
                        .truncate(),
                )
                .child(cell("Active".into(), text_muted))
                .child(cell("Paused".into(), text_muted))
                .child(cell("Total".into(), text_muted)),
        )
        .child(
            col()
                .key(format!("speedrun-tasks-{}", run.id))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .no_window_drag()
                .scroll(ScrollSpec::default())
                .child(rows),
        );
    if run.tasks.iter().any(|task| task.paused_ms.is_none()) {
        table = table.child(
            text("— Timing unavailable for an older record")
                .mt(6.0)
                .font(TextStyle::new(12.0, 400.0).family(Family::Named(font::UI[1])).lh(16.2))
                .color(text_muted),
        );
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_spacing_and_filtered_selection() {
        let mut history = History::default();
        for i in 0..6 {
            history.runs.push(Run {
                id: i.to_string(), title: format!("Review {i}"), note_id: None,
                date: 0, status: "Completed", tasks: Vec::new(),
            });
        }
        let mut rt = rune::Runtime::new(history, view, SIZE, rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let elements = rt.elements();
        let rect = |key: &str| elements.iter().find(|e| e.key.as_deref() == Some(key)).expect("layout element").rect;
        let [x, y, w, h] = rect("history-card");
        assert_eq!((w, h), (750.0, 474.0));
        let [left, top, width, height] = rect("speedrun-0");
        assert_eq!((left - x, top - y, width), (9.0, 101.0, 732.0));
        assert_eq!(height, 64.0);
        assert!((rect("speedrun-1")[1] - top - height).abs() < 0.1);
        assert_eq!(rect("history-footer")[1] - y, 432.0);
        let (x, y) = rt.find("history-search").expect("search field");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.paste("review 4");
        rt.frame(0.0);
        assert!(rt.find("speedrun-0").is_none());
        assert!(rt.find("speedrun-4").is_some());
        rt.key(Key::Enter.into());
        rt.frame(0.0);
        assert!(rt.find("speedrun-titlebar").is_some());
        assert!(rt.find("speedrun-minimize").is_some());
        assert!(rt.find("speedrun-close").is_some());
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Review 4")));
    }

    #[test]
    fn history_opens_a_cancelled_run_and_displays_partial_timing() {
        let db = FocusDb::from_json(r#"{
            "speedrunRuns":[{"sessionId":"run","noteId":"note","listTitle":"Monday checklist","endedAt":7000,"cancelled":true}],
            "speedrunTaskHistory":[
                {"sessionId":"run","noteId":"note","taskIndex":0,"task":"Write summary","elapsedMs":2000,"pausedMs":0,"completedAt":2000},
                {"sessionId":"run","noteId":"note","taskIndex":1,"task":"Review notes","elapsedMs":3000,"completedAt":7000}
            ]
        }"#);
        let notes = NotesDb::parse(r##"{"notes":[{"id":"note","markdown":"# Monday checklist"}]}"##);
        let history = History::load(&db, &notes, None);
        let mut rt = rune::Runtime::new(history, view, SIZE, rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find("speedrun-run").expect("history row");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        let elements = rt.elements();
        for label in ["Raycast", "Monday checklist", "Write summary", "Review notes", "00:05", "00:00", "—"] {
            assert!(elements.iter().any(|element| element.text.as_deref() == Some(label)), "missing {label}");
        }
        assert!(elements.iter().any(|element| element.text.as_deref().is_some_and(|text| text.starts_with("Cancelled"))));
    }
}
