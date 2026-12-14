//! Detached editors share the Notes store while keeping separate window and tab state.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, atomic::{AtomicUsize, Ordering}};

use notes_model::NotesDb;
use notes_ui::{NotesState, TabDropGeometry};
use rune::{AppHandle, AppSpec, ImageCache, WindowHandle, WindowOptions, WindowSpec};

use crate::{actions, hub, shell, storage};

type WindowId = Option<u64>;

#[derive(Default)]
struct Editors {
    db: NotesDb,
    revision: u64,
    next_id: u64,
    snapshots: HashMap<WindowId, (u64, NotesDb)>,
    windows: HashMap<u64, (AppHandle<NotesState>, WindowHandle)>,
    tab_strips: HashMap<WindowId, TabDropGeometry>,
    drop_marker: Option<(WindowId, usize)>,
    last_focused: WindowId,
}

static EDITORS: LazyLock<Mutex<Editors>> = LazyLock::new(|| Mutex::new(Editors::default()));

fn editors() -> std::sync::MutexGuard<'static, Editors> {
    EDITORS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn initialize(db: NotesDb) {
    let mut editors = editors();
    editors.snapshots.insert(None, (0, db.clone()));
    editors.db = db;
}

pub fn app_handle(id: WindowId) -> Option<AppHandle<NotesState>> {
    match id {
        None => hub::hub().map(|h| h.notes.clone()),
        Some(id) => editors().windows.get(&id).map(|(app, _)| app.clone()),
    }
}

pub fn window_handle(id: u64) -> Option<WindowHandle> {
    editors().windows.get(&id).map(|(_, window)| window.clone())
}

pub fn detached_editors() -> Vec<AppHandle<NotesState>> {
    editors().windows.values().map(|(app, _)| app.clone()).collect()
}

pub fn set_always_on_top(on: bool) {
    let windows: Vec<_> = editors().windows.values().map(|(_, window)| window.clone()).collect();
    for window in windows {
        window.set_always_on_top(on);
    }
    if let Some(h) = hub::hub() {
        h.notes_win.set_always_on_top(on);
    }
}

pub fn shared_notes() -> NotesDb {
    editors().db.clone()
}

pub fn remember_focus(s: &NotesState) {
    editors().last_focused = s.detached_window;
}

pub fn start_launcher_speedrun(request_id: u64) {
    let last = editors().last_focused;
    if let Some(editor) = app_handle(last).filter(|app| app.is_visible())
        .or_else(|| app_handle(None).filter(|app| app.is_visible()))
    {
        editor.update_if(move |s, _| {
            let note_id = s.current_note().filter(|n| !n.is_deleted()).map(|n| n.id.as_str());
            send_speedrun(request_id, note_id, &s.current_markdown());
            false
        });
    } else {
        // A hidden editor need not wake for this command. Its last flush is in the shared store.
        let editors = editors();
        let db = &editors.db;
        let note = db.initial_note_id().and_then(|id| db.get(id));
        send_speedrun(request_id, note.map(|n| n.id.as_str()), note.map_or("", |n| n.markdown.as_str()));
    }
}

fn send_speedrun(request_id: u64, note_id: Option<&str>, markdown: &str) {
    hub::send(hub::Cmd::LauncherSpeedrun {
        request_id,
        note_id: note_id.unwrap_or_default().to_owned(),
        list_title: notes_model::note_title(markdown),
        tasks: note_id.map_or_else(Vec::new, |_| notes_model::unchecked_tasks(markdown)),
    });
}

pub fn publish_tab_strip(s: &NotesState) {
    let mut editors = editors();
    if let Some(strip) = s.tab_drop_geometry() {
        editors.tab_strips.insert(s.detached_window, strip);
    } else {
        editors.tab_strips.remove(&s.detached_window);
    }
}

fn drop_target(source: WindowId, point: (i32, i32)) -> Option<(WindowId, usize)> {
    let h = hub::hub()?;
    let editors = editors();
    let mut candidates: Vec<_> = editors.windows.iter().map(|(&id, (app, win))| (Some(id), app, win)).collect();
    candidates.sort_by_key(|(id, _, _)| std::cmp::Reverse(*id));
    candidates.push((None, &h.notes, &h.notes_win));
    candidates.into_iter().find_map(|(id, app, window)| {
        if id == source || !app.is_visible() {
            return None;
        }
        let place = window.placement()?;
        let strip = editors.tab_strips.get(&id)?;
        let x = (point.0 - place.content_position.0) as f32 / place.scale as f32;
        let y = (point.1 - place.content_position.1) as f32 / place.scale as f32;
        let [left, top, width, height] = strip.strip;
        (x >= left && x < left + width && y >= top && y < top + height)
            .then(|| (id, strip.midpoints.iter().take_while(|&&mid| mid <= x).count()))
    })
}

fn set_drop_marker(next: Option<(WindowId, usize)>) {
    let previous = std::mem::replace(&mut editors().drop_marker, next);
    if previous == next { return; }
    if let Some((id, _)) = previous
        && next.is_none_or(|(target, _)| target != id)
        && let Some(app) = app_handle(id)
    {
        app.update_if(|s, _| s.set_incoming_tab_drop(None));
    }
    if let Some((id, index)) = next && let Some(app) = app_handle(id) {
        app.update_if(move |s, _| s.set_incoming_tab_drop(Some(index)));
    }
}

pub fn drop_tab(source: &mut NotesState, note: String, point: (i32, i32), detach: bool) {
    let source_id = source.detached_window;
    if let Some((id, index)) = drop_target(source_id, point)
        && let Some(target) = app_handle(id)
    {
        target.update(move |s, tx| {
            hub::drain_notes(s);
            if !s.receive_tab(&note, index) { return; }
            hub::drain_notes(s);
            tx.focus("note-editor", false);
            match id {
                Some(id) => {
                    if let Some(window) = window_handle(id) { window.focus(); }
                }
                None => {
                    if let Some(h) = hub::hub() { h.notes_win.focus(); }
                }
            }
            if let Some(source) = app_handle(source_id) {
                source.update(move |s, _| {
                    s.finish_tab_transfer(&note);
                    hub::drain_notes(s);
                });
            }
        });
    } else if detach && source.has_other_tabs(&note) {
        source.finish_tab_transfer(&note);
        hub::drain_notes(source);
        open(source, &note, point);
    }
}

pub fn show_tab_preview(source: WindowId, preview: Option<notes_ui::TabDragPreview>) {
    let Some(h) = hub::hub() else { return };
    let overlay = &h.tab_preview;
    let Some(mut preview) = preview else {
        set_drop_marker(None);
        overlay.hide();
        return;
    };
    let target = preview.outside.then(|| drop_target(source, preview.position)).flatten();
    set_drop_marker(target);
    preview.detaching |= target.is_some();
    let (px, py) = preview.position;
    let Some(display) = rune::displays().into_iter().find(|d| {
        px >= d.position.0 && py >= d.position.1
            && px < d.position.0 + d.size.0 as i32 && py < d.position.1 + d.size.1 as i32
    }) else {
        overlay.hide();
        return;
    };
    let (width, height) = notes_ui::TAB_PREVIEW_SIZE;
    let scale = display.scale as f32;
    let pointer_x = (px - display.position.0) as f32 / scale;
    let pointer_y = (py - display.position.1) as f32 / scale;
    let display_width = display.size.0 as f32 / scale;
    let display_height = display.size.1 as f32 / scale;
    let x = if pointer_x + width + 10.0 <= display_width {
        pointer_x + 10.0
    } else {
        (pointer_x - width - 10.0).max(0.0)
    };
    let y = (pointer_y - height / 2.0).clamp(0.0, (display_height - height).max(0.0));
    overlay.set_display(display.id.map_or(rune::DisplayTarget::Primary, rune::DisplayTarget::Id));
    overlay.set_placement(Some(rune::OverlayPlacement::Rect { x, y, width, height }));
    overlay.update_if(move |state, _| {
        let repaint = state.as_ref().is_none_or(|old| {
            old.title != preview.title || old.detaching != preview.detaching
                || old.dark != preview.dark || old.accent != preview.accent
        });
        *state = Some(preview);
        repaint
    });
    overlay.show();
}

/// Apply only the fields changed by this editor since its last sync. A save in one window
/// cannot replace a different note or undo a pin/open timestamp from another window.
fn merge(shared: &mut NotesDb, before: &NotesDb, after: &NotesDb) {
    shared.notes.retain(|note| before.get(&note.id).is_none() || after.get(&note.id).is_some());
    for note in after.notes.iter().rev() {
        match before.get(&note.id) {
            None if shared.get(&note.id).is_none() => shared.notes.insert(0, note.clone()),
            Some(old) if old != note => {
                if let Some(dest) = shared.notes.iter_mut().find(|n| n.id == note.id) {
                    if old.markdown != note.markdown {
                        dest.markdown.clone_from(&note.markdown);
                        dest.updated_at = note.updated_at;
                    }
                    if old.pinned_at != note.pinned_at { dest.pinned_at = note.pinned_at; }
                    if old.deleted_at != note.deleted_at { dest.deleted_at = note.deleted_at; }
                    if old.opened_at != note.opened_at { dest.opened_at = note.opened_at; }
                }
            }
            _ => {}
        }
    }
    if before.current_id != after.current_id {
        shared.current_id = after.current_id.clone();
    }
}

pub fn sync(s: &mut NotesState, changed: bool) -> bool {
    let mut editors = editors();
    let id = s.detached_window;
    if !changed && editors.snapshots.get(&id).is_some_and(|(rev, _)| *rev == editors.revision) {
        return false;
    }
    if changed && let Some((_, before)) = editors.snapshots.remove(&id) {
        merge(&mut editors.db, &before, &s.db);
        editors.revision += 1;
        hub::send(hub::Cmd::NotesDb(editors.db.clone()));
        for (&window, (handle, _)) in &editors.windows {
            if Some(window) != id { handle.wake(); }
        }
        if id.is_some() && let Some(h) = hub::hub() { h.notes.wake(); }
    }
    let db = editors.db.clone();
    let rev = editors.revision;
    editors.snapshots.insert(id, (rev, db.clone()));
    drop(editors);
    if s.db == db { return false; }
    s.set_notes(db);
    true
}

pub fn open(source: &NotesState, note_id: &str, point: (i32, i32)) {
    let (id, mut db) = {
        let mut editors = editors();
        if editors.db.get(note_id).is_none() { return; }
        editors.next_id += 1;
        let id = editors.next_id;
        let db = editors.db.clone();
        let rev = editors.revision;
        editors.snapshots.insert(Some(id), (rev, db.clone()));
        (id, db)
    };
    db.current_id = Some(note_id.to_owned());
    let (zoom, format_bar, dark, accent) = (source.zoom, source.show_format_bar, source.dark, source.accent);
    let focus_chip = source.focus_chip.clone();
    let spec = AppSpec {
        fonts: notes_ui::FONTS,
        families: notes_ui::FAMILIES,
        poll: Some(shell::notes_poll),
        ..AppSpec::new("Raycast Notes", (460.0, 520.0), || NotesState::new(NotesDb::default()), notes_ui::notes_view)
    };
    let mut handle = None;
    let spec = WindowSpec::new(format!("notes-detached-{id}"), spec)
        .options(WindowOptions {
            borderless: true, transparent: true, resizable: true, always_on_top: true,
            min_size: Some((320.0, 220.0)), ..Default::default()
        })
        .map_app(|app| {
            handle = Some(app.handle());
            app.init(move || {
                let mut s = NotesState::new(db);
                s.detached_window = Some(id);
                s.zoom = zoom;
                s.show_format_bar = format_bar;
                s.dark = dark;
                s.accent = accent;
                s.focus_chip = focus_chip;
                let cache = ImageCache::new(Arc::new(move || {
                    if let Some(app) = app_handle(Some(id)) { app.wake(); }
                }));
                s.set_image_source(cache, |url| actions::image_name(url).and_then(storage::image_path));
                s
            })
            .on_focus(|s, focused, _| {
                if focused { remember_focus(s); } else { s.on_blur(); }
                hub::drain_notes(s);
            })
            .on_close(|s, _| {
                s.flush();
                hub::drain_notes(s);
                if let Some(id) = s.detached_window {
                    let mut editors = editors();
                    editors.windows.remove(&id);
                    editors.snapshots.remove(&Some(id));
                    editors.tab_strips.remove(&Some(id));
                }
            })
        });
    let window = rune::open_window(spec);
    let (mut x, mut y) = (point.0 - 48, point.1 - 18);
    if let Some(display) = rune::displays().into_iter().find(|d| {
        point.0 >= d.position.0 && point.1 >= d.position.1
            && point.0 < d.position.0 + d.size.0 as i32 && point.1 < d.position.1 + d.size.1 as i32
    }) {
        let ((left, top), (width, height)) = display.work_area();
        x = x.clamp(left, left + (width as i32 - (460.0 * display.scale) as i32).max(0));
        y = y.clamp(top, top + (height as i32 - (520.0 * display.scale) as i32).max(0));
    }
    window.set_position((x, y));
    window.focus();
    if let Some(handle) = handle { editors().windows.insert(id, (handle, window)); }
}

pub fn flush_for_quit() {
    let mut apps = detached_editors();
    if let Some(main) = app_handle(None) { apps.push(main); }
    let remaining = Arc::new(AtomicUsize::new(apps.len()));
    for app in apps {
        let remaining = remaining.clone();
        app.update(move |s, _| {
            s.flush();
            hub::drain_notes(s);
            if remaining.fetch_sub(1, Ordering::AcqRel) == 1 {
                hub::send(hub::Cmd::QuitFlushed(editors().db.clone()));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notes_model::Note;

    #[test]
    fn detached_saves_merge_without_reverting_other_notes() {
        let first = Note::new("one", "First", 1);
        let second = Note::new("two", "Second", 1);
        let initial = NotesDb { notes: vec![first, second], current_id: Some("one".into()) };
        let mut shared = initial.clone();
        shared.notes[0].markdown = "Edited first".into();
        shared.notes[1].pinned_at = Some(2);
        let mut detached = initial.clone();
        detached.notes[1].markdown = "Edited second".into();
        merge(&mut shared, &initial, &detached);
        assert_eq!(shared.notes[0].markdown, "Edited first");
        assert_eq!(shared.notes[1].markdown, "Edited second");
        assert_eq!(shared.notes[1].pinned_at, Some(2));
    }
}
