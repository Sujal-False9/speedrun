//! The Notes Action Panel (NotesApp.tsx:299-467) and the window-level shortcuts it carries.

use notes_model::{clean_markdown, BlockKind, BlockStyle};
use rune::{Chord, KeyEvent};

use crate::editing::{self, Inline};
use crate::state::{FocusLink, ImageActionKind, NotesAction, NotesState};

/// One action of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    NewNote,
    FocusOnTask,
    FocusSession,
    Browse,
    Pin,
    QuickLook,
    CopyImage,
    SaveImageAs,
    AddImage,
    AddLink,
    ToggleTask,
    MoveUp,
    MoveDown,
    Heading(u8),
    Inline(Inline),
    Block(BlockStyle),
    ToggleBar,
    CopyMarkdown,
    CopyHtml,
    Export,
    Back,
    Forward,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Delete,
    DeleteAll,
    Restore,
    Purge,
}

#[derive(Debug, Clone)]
pub struct ActionItem {
    pub act: Act,
    pub title: String,
    pub shortcut: Option<&'static str>,
    /// Handled by the editor's own keymap: listed, but not matched at window level.
    pub editor_key: bool,
    pub destructive: bool,
}

fn item(act: Act, title: impl Into<String>, shortcut: Option<&'static str>) -> ActionItem {
    ActionItem { act, title: title.into(), shortcut, editor_key: false, destructive: false }
}

fn editor_item(act: Act, title: &str, shortcut: &'static str) -> ActionItem {
    ActionItem { act, title: format!("Format: {title}"), shortcut: Some(shortcut), editor_key: true, destructive: false }
}

/// The `rc-image://` URL when the selection is exactly one image line (a ProseMirror NodeSelection).
pub(crate) fn selected_image(s: &NotesState) -> Option<String> {
    let (a, b) = s.edit.range();
    if a == b {
        return None;
    }
    let blocks = notes_model::parse_blocks(&s.edit.text);
    blocks.iter().find_map(|blk| match &blk.kind {
        BlockKind::Image { url, .. } if blk.content.start == a && blk.content.end == b => Some(url.clone()),
        _ => None,
    })
}

/// editor.ts `currentTask`: the caret's task text.
pub(crate) fn current_task(s: &NotesState) -> Option<String> {
    notes_model::current_task(&s.edit.text, editing::caret_line(&s.edit))
}

/// The toolbar title (NotesApp.tsx:264-279): the first block's text, else `noteTitle`.
pub(crate) fn title(s: &NotesState) -> String {
    let t = notes_model::note_title(&s.current_markdown());
    if t.is_empty() { "Untitled".into() } else { t }
}

/// The actions for the open note, in panel order.
pub fn actions(s: &NotesState) -> Vec<ActionItem> {
    if s.read_only() {
        let mut purge = item(Act::Purge, "Delete Permanently", None);
        purge.destructive = true;
        return vec![
            item(Act::Restore, "Restore Note", Some("ctrl+shift+r")),
            item(Act::CopyMarkdown, "Copy as Markdown", Some("ctrl+shift+c")),
            item(Act::Browse, "Browse Notes", Some("ctrl+p")),
            item(Act::NewNote, "New Note", Some("ctrl+n")),
            purge,
        ];
    }
    let task = current_task(s);
    let kind = editing::caret_kind(&s.edit);
    let in_task = matches!(kind, BlockKind::Task { .. });
    let in_list = in_task || matches!(kind, BlockKind::Bullet { .. } | BlockKind::Ordered { .. });
    let pinned = s.current_note().is_some_and(notes_model::Note::is_pinned);
    let mut v = vec![item(Act::NewNote, "New Note", Some("ctrl+n"))];
    if task.is_some() {
        v.push(item(Act::FocusOnTask, "Focus on Task", Some("ctrl+alt+f")));
    }
    let focus_title = if s.focus_chip.is_some() { "Edit Focus Session" } else { "Start Focus Session" };
    v.push(item(Act::FocusSession, focus_title, if task.is_some() { None } else { Some("ctrl+alt+f") }));
    v.push(item(Act::Browse, "Browse Notes", Some("ctrl+p")));
    v.push(item(Act::Pin, if pinned { "Unpin Note" } else { "Pin Note" }, Some("ctrl+shift+p")));
    if selected_image(s).is_some() {
        v.push(item(Act::QuickLook, "Quick Look", Some("ctrl+y")));
        v.push(item(Act::CopyImage, "Copy Image", None));
        v.push(item(Act::SaveImageAs, "Save Image As…", None));
    }
    v.push(item(Act::AddImage, "Add Image…", None));
    v.push(item(Act::AddLink, "Add Link", Some("ctrl+l")));
    if in_task {
        let mut t = item(Act::ToggleTask, "Toggle Task", Some("ctrl+enter"));
        t.editor_key = true;
        v.push(t);
    }
    if in_list {
        for (act, title, key) in [(Act::MoveUp, "Move List Item Up", "alt+shift+arrowup"), (Act::MoveDown, "Move List Item Down", "alt+shift+arrowdown")] {
            let mut m = item(act, title, Some(key));
            m.editor_key = true;
            v.push(m);
        }
    }
    v.extend([
        editor_item(Act::Heading(1), "Heading 1", "ctrl+alt+1"),
        editor_item(Act::Heading(2), "Heading 2", "ctrl+alt+2"),
        editor_item(Act::Heading(3), "Heading 3", "ctrl+alt+3"),
        editor_item(Act::Inline(Inline::Bold), "Bold", "ctrl+b"),
        editor_item(Act::Inline(Inline::Italic), "Italic", "ctrl+i"),
        editor_item(Act::Inline(Inline::Strike), "Strikethrough", "ctrl+shift+s"),
        editor_item(Act::Inline(Inline::Underline), "Underline", "ctrl+u"),
        editor_item(Act::Inline(Inline::Code), "Inline Code", "ctrl+e"),
        editor_item(Act::Block(BlockStyle::Code), "Code Block", "ctrl+alt+c"),
        editor_item(Act::Block(BlockStyle::Quote), "Blockquote", "ctrl+shift+b"),
        editor_item(Act::Block(BlockStyle::Ordered), "Ordered List", "ctrl+shift+7"),
        editor_item(Act::Block(BlockStyle::Bullet), "Bullet List", "ctrl+shift+8"),
        editor_item(Act::Block(BlockStyle::Task), "Task List", "ctrl+shift+9"),
    ]);
    v.push(item(Act::ToggleBar, if s.show_format_bar { "Hide Format Bar" } else { "Show Format Bar" }, Some("ctrl+shift+f")));
    v.push(item(Act::CopyMarkdown, "Copy as Markdown", Some("ctrl+shift+c")));
    v.push(item(Act::CopyHtml, "Copy as HTML", None));
    v.push(item(Act::Export, "Export as Markdown…", Some("ctrl+shift+e")));
    v.push(item(Act::Back, "Go Back", Some("ctrl+[")));
    v.push(item(Act::Forward, "Go Forward", Some("ctrl+]")));
    v.push(item(Act::ZoomIn, "Zoom In", Some("ctrl+=")));
    v.push(item(Act::ZoomOut, "Zoom Out", Some("ctrl+-")));
    v.push(item(Act::ZoomReset, "Actual Size", Some("ctrl+0")));
    let mut del = item(Act::Delete, "Delete Note", Some("ctrl+shift+backspace"));
    del.destructive = true;
    let mut all = item(Act::DeleteAll, "Delete All Notes", None);
    all.destructive = true;
    v.push(del);
    v.push(all);
    v
}

/// launcher `ui.tsx` `isCombo` for Rune keys: exactly these modifiers and this key.
pub fn is_combo(ev: &KeyEvent, combo: &str) -> bool {
    let spec = combo.replace("arrowup", "up").replace("arrowdown", "down");
    Chord::parse(&spec).is_ok_and(|c| c.matches(ev))
}

/// Keycap labels for a combo (launcher `ui.tsx` `Shortcut`): `ctrl` -> `Ctrl`, `enter` -> the
/// return glyph (`None`), other keys upper-cased as `k.toUpperCase()` does.
pub fn keycaps(combo: &str) -> Vec<Option<String>> {
    combo
        .split('+')
        .map(|k| match k {
            "enter" => None,
            "ctrl" => Some("Ctrl".into()),
            "shift" => Some("Shift".into()),
            "alt" => Some("Alt".into()),
            "win" => Some("⊞".into()),
            "backspace" => Some("⌫".into()),
            "space" => Some("Space".into()),
            "tab" => Some("Tab".into()),
            "escape" => Some("Esc".into()),
            k => Some(k.to_uppercase()),
        })
        .collect()
}

/// Runs one action (NotesApp.tsx `runAction`).
pub fn run(s: &mut NotesState, act: Act) {
    let editable = !s.read_only();
    match act {
        Act::NewNote => s.new_note(),
        Act::FocusOnTask => {
            if let (Some(task), Some(id)) = (current_task(s), s.current.clone()) {
                s.flush();
                s.emit(NotesAction::StartFocus { goal: task.clone(), link: Some(FocusLink { note_id: id, task: Some(task) }) });
            }
        }
        Act::FocusSession => {
            if s.focus_chip.is_some() {
                s.emit(NotesAction::EditFocus);
            } else {
                let link = s.current.clone().map(|id| FocusLink { note_id: id, task: None });
                let goal = title(s);
                s.emit(NotesAction::StartFocus { goal, link });
            }
        }
        Act::Browse => crate::overlays::open_browse(s),
        Act::Pin => s.toggle_pin_current(),
        Act::QuickLook | Act::CopyImage | Act::SaveImageAs => {
            if let Some(url) = selected_image(s) {
                let kind = match act {
                    Act::QuickLook => ImageActionKind::QuickLook,
                    Act::CopyImage => ImageActionKind::Copy,
                    _ => ImageActionKind::SaveAs,
                };
                s.emit(NotesAction::ImageAction { kind, url });
                if kind == ImageActionKind::Copy {
                    s.toast("Image copied", false);
                }
            }
        }
        Act::AddImage => s.emit(NotesAction::PickImages),
        Act::AddLink => crate::overlays::open_link(s),
        Act::ToggleBar => s.toggle_format_bar(),
        Act::CopyMarkdown => {
            let md = clean_markdown(&s.current_markdown());
            s.emit(NotesAction::Copy { text: md, html: None });
            s.toast("Copied as Markdown", false);
        }
        Act::CopyHtml => {
            let md = s.current_markdown();
            s.emit(NotesAction::Copy { text: crate::html::plain_text(&md), html: Some(crate::html::to_html(&md)) });
            s.toast("Copied as HTML", false);
        }
        Act::Export => {
            let t = title(s);
            let md = clean_markdown(&s.current_markdown());
            s.emit(NotesAction::Export { title: t, markdown: md });
        }
        Act::Back => s.go_history(true),
        Act::Forward => s.go_history(false),
        Act::ZoomIn => s.change_zoom(1),
        Act::ZoomOut => s.change_zoom(-1),
        Act::ZoomReset => s.change_zoom(0),
        Act::Delete => s.delete_current(),
        Act::DeleteAll => s.delete_all(),
        Act::Restore => {
            if let Some(id) = s.current.clone() {
                s.restore(&id);
                s.toast("Note restored", false);
            }
        }
        Act::Purge => {
            if let Some(id) = s.current.clone() {
                s.previewing_deleted = false;
                s.purge(&id);
                s.toast("Note deleted permanently", false);
            }
        }
        Act::ToggleTask | Act::MoveUp | Act::MoveDown | Act::Heading(_) | Act::Inline(_) | Act::Block(_) if editable => {
            run_editor(s, act);
        }
        _ => {}
    }
}

/// Formatting commands (`editor.chain().focus()…`): the editor takes focus back.
pub(crate) fn run_editor(s: &mut NotesState, act: Act) {
    if s.read_only() {
        return;
    }
    let before = s.edit.text.clone();
    match act {
        Act::ToggleTask => {
            editing::toggle_task(&mut s.edit);
        }
        Act::MoveUp => {
            editing::move_item(&mut s.edit, true);
        }
        Act::MoveDown => {
            editing::move_item(&mut s.edit, false);
        }
        Act::Heading(n) => {
            editing::toggle_heading(&mut s.edit, n);
        }
        Act::Inline(k) => editing::toggle_inline(&mut s.edit, k),
        Act::Block(style) => {
            editing::toggle_block(&mut s.edit, style);
        }
        _ => return,
    }
    s.edit.focused = true;
    if s.edit.text != before {
        s.touch_now();
    }
}

/// The window-level shortcut for `ev`, if an action that is not editor-handled has it
/// (NotesApp.tsx:516-520).
pub(crate) fn shortcut_action(s: &NotesState, ev: &KeyEvent) -> Option<Act> {
    actions(s).into_iter().find(|a| !a.editor_key && a.shortcut.is_some_and(|k| is_combo(ev, k))).map(|a| a.act)
}

/// The editor's own formatting keys (tiptap keymaps + FormatBar's listed shortcuts).
pub(crate) fn editor_shortcut(ev: &KeyEvent) -> Option<Act> {
    const KEYS: [(&str, Act); 17] = [
        ("ctrl+enter", Act::ToggleTask),
        ("alt+shift+arrowup", Act::MoveUp),
        ("alt+shift+arrowdown", Act::MoveDown),
        ("ctrl+alt+0", Act::Heading(0)),
        ("ctrl+alt+1", Act::Heading(1)),
        ("ctrl+alt+2", Act::Heading(2)),
        ("ctrl+alt+3", Act::Heading(3)),
        ("ctrl+b", Act::Inline(Inline::Bold)),
        ("ctrl+i", Act::Inline(Inline::Italic)),
        ("ctrl+shift+s", Act::Inline(Inline::Strike)),
        ("ctrl+u", Act::Inline(Inline::Underline)),
        ("ctrl+e", Act::Inline(Inline::Code)),
        ("ctrl+alt+c", Act::Block(BlockStyle::Code)),
        ("ctrl+shift+b", Act::Block(BlockStyle::Quote)),
        ("ctrl+shift+7", Act::Block(BlockStyle::Ordered)),
        ("ctrl+shift+8", Act::Block(BlockStyle::Bullet)),
        ("ctrl+shift+9", Act::Block(BlockStyle::Task)),
    ];
    KEYS.iter().find(|(k, _)| is_combo(ev, k)).map(|(_, a)| *a)
}
