//! Keyboard handling: the window's capture-phase shortcuts (NotesApp.tsx:484-521) and the editor's
//! keymap (editor.ts `NotesKeymap`, tiptap's list/format keys, the suggestion menus).

use rune::{ClipboardContent, Key, KeyEvent, Tx};

use crate::actions::{self, is_combo, Act};
use crate::editing;
use crate::state::NotesState;
use crate::suggest;

/// The window handler, ahead of the editor (`addEventListener('keydown', onKey, true)`).
/// Skipped while Browse, Actions or the link prompt is open: they take their own keys.
pub(crate) fn window_key(s: &mut NotesState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.overlay.is_open() {
        return false;
    }
    s.clock = tx.clock();
    if !s.is_glass() {
        if is_combo(ev, "ctrl+t") {
            s.add_tab();
            return true;
        }
        if is_combo(ev, "ctrl+w") && let Some(id) = s.current_id().map(str::to_owned) {
            s.close_tab(&id);
            return true;
        }
        if is_combo(ev, "ctrl+tab") || is_combo(ev, "ctrl+shift+tab") {
            s.cycle_tab(ev.mods.shift);
            return true;
        }
    }
    if ev.key == Key::Escape && ev.mods == Default::default() && s.glass_menu {
        // GlassSettings' capture-phase Escape closes the popover without hiding the window.
        s.set_glass_menu(false);
        return true;
    }
    if ev.key == Key::Escape && ev.mods == Default::default() && s.code_menu.is_some() {
        // The language select's popup closes first, as a native select's does.
        s.code_menu = None;
        return true;
    }
    if ev.key == Key::Escape && ev.mods == Default::default() {
        if s.edit.focused && suggest::detect(&s.edit, s.suggest.dismissed).is_some() {
            return false; // the slash or emoji menu closes first
        }
        // FormatBar's own Escape listener closes its menu; NotesApp's still hides the window
        // (both listen on window, and neither stops the other).
        s.fb_menu = None;
        s.hide();
        return true;
    }
    if is_combo(ev, "ctrl+k") {
        crate::overlays::open_actions(s);
        return true;
    }
    for n in 1..=9u8 {
        if is_combo(ev, &format!("ctrl+{n}")) {
            match s.tabs.get(usize::from(n) - 1).cloned() {
                Some(id) => {
                    s.open(&id, crate::state::Nav::Push);
                    tx.focus("note-editor", false);
                }
                None => s.toast(format!("No tab at position {n}"), true),
            }
            return true;
        }
    }
    if is_combo(ev, "ctrl++") {
        s.change_zoom(1);
        return true;
    }
    if let Some(act) = actions::shortcut_action(s, ev) {
        actions::run(s, act);
        return true;
    }
    false
}

fn plain(ev: &KeyEvent) -> bool {
    ev.mods == Default::default()
}

/// The editor field's keys, before Rune's own editing.
pub(crate) fn editor_key(s: &mut NotesState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.read_only() {
        return false;
    }
    s.clock = tx.clock();
    if let Some(sug) = suggest::detect(&s.edit, s.suggest.dismissed) {
        let n = sug.items.len();
        if s.suggest.query != sug.query {
            s.suggest.query = sug.query.clone();
            s.suggest.sel = 0;
        }
        match ev.key {
            Key::Down | Key::Up if plain(ev) => {
                if n > 0 {
                    let i = s.suggest.sel.min(n - 1);
                    s.suggest.sel = if ev.key == Key::Down { (i + 1) % n } else { (i + n - 1) % n };
                    tx.scroll_into_view(format!("suggest-{}", s.suggest.sel));
                }
                return true;
            }
            Key::Enter | Key::Tab if plain(ev) && n > 0 => {
                let i = s.suggest.sel.min(n - 1);
                suggest::pick(s, &sug, i);
                s.touch(tx);
                return true;
            }
            Key::Escape if plain(ev) => {
                s.suggest.dismissed = Some(sug.range.start);
                return true;
            }
            _ => {}
        }
    }
    let before = s.edit.text.clone();
    let handled = if let Some(act) = actions::editor_shortcut(ev) {
        if act == Act::ToggleTask && !matches!(editing::caret_kind(&s.edit), notes_model::BlockKind::Task { .. }) {
            // Off a task, Mod-Enter falls through to tiptap's HardBreak.
            editing::insert_text(&mut s.edit, "\n");
        } else {
            actions::run_editor(s, act);
        }
        true
    } else {
        match ev.key {
            Key::Enter if plain(ev) => {
                editing::enter(&mut s.edit);
                true
            }
            Key::Tab if plain(ev) || (ev.mods.shift && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd) => editing::indent(&mut s.edit, ev.mods.shift),
            Key::Backspace if plain(ev) => editing::backspace(&mut s.edit),
            _ => false,
        }
    };
    if handled {
        s.last_caret = s.edit.focus;
        if s.edit.text != before {
            s.touch(tx);
        }
    }
    handled
}

/// After Rune changed the text (typing, paste, cut, undo).
pub(crate) fn editor_changed(s: &mut NotesState, tx: &mut Tx) {
    if !s.edit.marks().is_empty() {
        s.edit.set_marks(Vec::new());
    }
    if let Some(sug) = suggest::detect(&s.edit, s.suggest.dismissed)
        && s.suggest.query != sug.query
    {
        s.suggest.query = sug.query;
        s.suggest.sel = 0;
    }
    s.touch(tx);
}

/// After the caret or selection moved.
pub(crate) fn editor_selection(s: &mut NotesState, _tx: &mut Tx) {
    editing::snap_caret(&mut s.edit, s.last_caret);
    s.last_caret = s.edit.focus;
    if s.suggest.dismissed.is_some() && suggest::detect(&s.edit, None).is_none() {
        s.suggest.dismissed = None;
    }
}

/// A pasted image goes to the app to store (NoteEditor.tsx:45-59); text pastes as usual.
pub(crate) fn editor_paste(s: &mut NotesState, content: &ClipboardContent, _tx: &mut Tx) -> bool {
    if s.read_only() {
        return false;
    }
    match content.image() {
        Some(img) if content.text().is_empty() => {
            s.emit(crate::NotesAction::SaveImage { png: img.png().to_vec() });
            true
        }
        _ => false,
    }
}
