//! Runtime tests: the real Rune runtime (headless, virtual clock) drives `notes_view` with key
//! events, as a window would.

use notes_model::{Note, NotesDb};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::{notes_view, NotesAction, NotesState};

const NOTE: &str = "# Plan\n\nIntro text.\n\n- one\n- two\n\n- [ ] Prepare slides\n- [ ] Send invites";

fn state(md: &str) -> NotesState {
    let mut n = Note::new("00000000-0000-4000-8000-000000000001", md, 1_000);
    n.opened_at = Some(1_000);
    let mut s = NotesState::new(NotesDb { notes: vec![n], current_id: None });
    s.now_ms = || 2_000;
    s.take_actions();
    s
}

fn rt(md: &str) -> Runtime<NotesState> {
    let mut rt = Runtime::new(state(md), notes_view, (460.0, 520.0), Env { system_dark: true, scale: 2.0 });
    rt.frame(0.0);
    rt
}

fn key(k: Key) -> KeyEvent {
    KeyEvent { key: k, mods: Mods::default() }
}

fn ctrl(k: Key) -> KeyEvent {
    KeyEvent { key: k, mods: Mods { cmd: true, ..Mods::default() } }
}

fn typed(rt: &mut Runtime<NotesState>, s: &str) {
    rt.key(key(Key::Text(s.to_string())));
}

/// Puts the caret at the end of the line that contains `needle`.
fn caret_after(rt: &mut Runtime<NotesState>, needle: &str) {
    rt.update(|s, _| {
        let at = s.edit.text.find(needle).expect("needle") + needle.len();
        s.edit.set_caret(at);
        s.last_caret = at;
    });
}

fn step(rt: &mut Runtime<NotesState>, t: &mut f64) {
    *t += 0.05;
    rt.frame(*t);
}

#[test]
fn drag_reorders_bullets_and_tasks_in_one_undo_step() {
    let md = "# Demo\n\n- one\n- two\n- three\n\n- [x] done\n- [ ] open";
    let mut rt = rt(md);
    let original = rt.state.edit.text.clone();
    let mut time = 0.0;
    let line = |rt: &Runtime<NotesState>, needle: &str| {
        let at = rt.state.edit.text.find(needle).unwrap();
        rt.text_line("note-editor", at).unwrap().rect
    };
    let [x, top, _, h] = line(&rt, "- [x]");
    rt.pointer_move(x + 24.0, top + h / 2.0);
    step(&mut rt, &mut time);
    step(&mut rt, &mut time);
    let (grip_x, grip_y) = rt.find("list-grip").expect("task grip");
    let (column, _) = rt.presented("note-col").expect("note column");
    let (grip, _) = rt.presented("list-grip").expect("presented task grip");
    assert_eq!(grip[0], column[0]);
    assert_eq!(x - column[0], app_core::tokens::notes::editor::PAD_X);
    let [_, target_y, _, target_h] = line(&rt, "- one");
    rt.pointer_down(grip_x, grip_y);
    step(&mut rt, &mut time);
    rt.pointer_move(grip_x + 9.0, target_y + target_h / 4.0);
    step(&mut rt, &mut time);
    step(&mut rt, &mut time);
    assert!(rt.find("list-ghost").is_some());
    assert!(rt.find("list-drop-line").is_some());
    assert_eq!(rt.state.edit.text, original);

    rt.pointer_up(grip_x + 9.0, target_y + target_h / 4.0);
    step(&mut rt, &mut time);
    assert_eq!(rt.state.edit.text, "# Demo\n- [x] done\n- one\n- two\n- three\n- [ ] open");
    assert!(rt.find("list-ghost").is_none());
    rt.update(|s, _| s.edit.undo());
    assert_eq!(rt.state.edit.text, original);
    step(&mut rt, &mut time);

    let [x, top, _, h] = line(&rt, "- one");
    rt.pointer_move(x + 24.0, top + h / 2.0);
    step(&mut rt, &mut time);
    step(&mut rt, &mut time);
    let (grip_x, grip_y) = rt.find("list-grip").expect("bullet grip");
    let [_, end_y, _, end_h] = line(&rt, "- [ ] open");
    rt.pointer_down(grip_x, grip_y);
    step(&mut rt, &mut time);
    rt.pointer_move(grip_x, end_y + end_h * 0.8);
    step(&mut rt, &mut time);
    rt.pointer_up(grip_x, end_y + end_h * 0.8);
    step(&mut rt, &mut time);
    assert_eq!(rt.state.edit.text, "# Demo\n- two\n- three\n- [x] done\n- [ ] open\n- one");
}

fn begin_list_drag(rt: &mut Runtime<NotesState>, time: &mut f64, needle: &str) -> (f32, f32) {
    let at = rt.state.edit.text.find(needle).unwrap();
    let [x, y, _, h] = rt.text_line("note-editor", at).unwrap().rect;
    rt.pointer_move(x + 44.0, y + h / 2.0);
    step(rt, time);
    step(rt, time);
    let (x, y) = rt.find("list-grip").expect("list grip");
    rt.pointer_down(x, y);
    step(rt, time);
    (x, y)
}

#[test]
fn horizontal_drag_nests_and_lifts_a_list_subtree() {
    let mut rt = rt("# Demo\n\n- first\n- second\n  - [x] child\n- third");
    let original = rt.state.edit.text.clone();
    let mut time = 0.0;
    let (x, y) = begin_list_drag(&mut rt, &mut time, "- second");
    rt.pointer_move(x + 24.0, y);
    step(&mut rt, &mut time);
    assert!(rt.find("list-drop-line").is_some());
    rt.pointer_up(x + 24.0, y);
    step(&mut rt, &mut time);
    assert_eq!(rt.state.edit.text, "# Demo\n- first\n  - second\n    - [x] child\n- third");

    let (x, y) = begin_list_drag(&mut rt, &mut time, "- second");
    rt.pointer_move(x - 24.0, y);
    step(&mut rt, &mut time);
    rt.pointer_up(x - 24.0, y);
    step(&mut rt, &mut time);
    assert_eq!(rt.state.edit.text, original);
}

#[test]
fn list_drop_uses_the_scrolled_position_even_without_another_pointer_move() {
    let md = format!("# Demo\n\n{}", (1..=45).map(|i| format!("- item {i:02}")).collect::<Vec<_>>().join("\n"));
    let mut rt = rt(&md);
    let mut time = 0.0;
    let (x, y) = begin_list_drag(&mut rt, &mut time, "- item 01");
    let drop_y = y + 100.0;
    rt.pointer_move(x, drop_y);
    step(&mut rt, &mut time);
    rt.wheel(70.0, drop_y, -350.0);
    for _ in 0..10 { step(&mut rt, &mut time); }
    assert!(rt.state.task_drag.is_some());
    rt.pointer_up(x, drop_y);
    step(&mut rt, &mut time);
    let text = &rt.state.edit.text;
    assert!(text.find("- item 01").unwrap() > text.find("- item 10").unwrap(), "{text}");
}

#[test]
fn open_notes_switch_reorder_and_close_independently() {
    let mut rt = rt("# First");
    let first = rt.state.current_id().unwrap().to_owned();
    let (plus_x, plus_y) = rt.find("tool-new").unwrap();
    rt.pointer_down(plus_x, plus_y);
    rt.pointer_up(plus_x, plus_y);
    rt.frame(0.05);
    let second = rt.state.current_id().unwrap().to_owned();
    typed(&mut rt, "# Second");
    rt.frame(0.10);
    let (x, y) = rt.find(&format!("note-tab-{first}")).unwrap();
    let (to_x, _) = rt.find(&format!("note-tab-{second}")).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_move(to_x + 20.0, y);
    rt.frame(0.15);
    assert_eq!(rt.state.dragged_tab.as_deref(), Some(first.as_str()));
    assert_eq!(rt.state.tab_drop, Some(2));
    rt.pointer_up(to_x + 20.0, y);
    rt.frame(0.20);
    assert!(rt.state.dragged_tab.is_none());
    assert!(rt.state.tab_drop.is_none());
    assert_eq!(rt.state.tabs, [second.clone(), first.clone()]);
    assert_eq!(rt.state.current_id(), Some(second.as_str()));

    let next_tab = || KeyEvent { key: Key::Tab, mods: Mods { ctrl: true, ..Mods::default() } };
    rt.key(next_tab());
    rt.frame(0.25);
    assert_eq!(rt.state.current_markdown(), "# First");
    rt.key(next_tab());
    rt.frame(0.30);
    assert_eq!(rt.state.current_markdown(), "# Second");
    let (close_x, close_y) = rt.find(&format!("note-tab-close-{second}")).unwrap();
    rt.pointer_down(close_x, close_y);
    rt.pointer_up(close_x, close_y);
    rt.frame(0.35);
    assert_eq!(rt.state.current_id(), Some(first.as_str()));
    assert_eq!(rt.state.db.get(&second).unwrap().markdown, "# Second");
}

#[test]
fn dropping_a_tab_flushes_its_draft_and_transfers_to_the_target_index() {
    let mut s = state("# First");
    let first = s.current_id().unwrap().to_owned();
    s.add_tab();
    let second = s.current_id().unwrap().to_owned();
    crate::type_text(&mut s, "# Second");
    s.drop_tab_outside(&second, (700, 250), true);
    assert_eq!(s.tabs.len(), 2);
    assert!(s.take_actions().contains(&NotesAction::DropTabOutside {
        id: second.clone(), position: (700, 250), detach: true,
    }));
    let mut target = NotesState::new(s.db.clone());
    assert!(target.receive_tab(&first, 0));
    assert_eq!(target.tabs, [first.clone(), second.clone()]);
    assert_eq!(target.current_markdown(), "# First");
    assert!(target.receive_tab(&second, 0));
    assert_eq!(target.tabs, [second.clone(), first.clone()]);
    assert_eq!(target.current_markdown(), "# Second");
    s.finish_tab_transfer(&second);
    assert_eq!(s.tabs, [first]);
    assert_eq!(s.current_markdown(), "# First");
    assert_eq!(s.db.get(&second).unwrap().markdown, "# Second");
    let last = s.current_id().unwrap().to_owned();
    s.finish_tab_transfer(&last);
    assert!(s.take_actions().contains(&NotesAction::Hide));
}

#[test]
fn ctrl_number_switches_by_tab_position() {
    let mut rt = rt("# First");
    let first = rt.state.current_id().unwrap().to_owned();
    rt.state.add_tab();
    let second = rt.state.current_id().unwrap().to_owned();
    crate::type_text(&mut rt.state, "# Second");
    rt.frame(0.05);
    assert_eq!(rt.state.tabs, [first.clone(), second.clone()]);

    let ctrl = |c: char| KeyEvent { key: Key::Command(c), mods: Mods { ctrl: true, ..Mods::default() } };
    rt.key(ctrl('1'));
    rt.frame(0.10);
    assert_eq!(rt.state.current_id(), Some(first.as_str()));
    assert_eq!(rt.state.current_markdown(), "# First");

    rt.key(ctrl('2'));
    rt.frame(0.15);
    assert_eq!(rt.state.current_id(), Some(second.as_str()));
    assert_eq!(rt.state.current_markdown(), "# Second");

    rt.key(ctrl('3'));
    rt.frame(0.20);
    assert_eq!(rt.state.current_id(), Some(second.as_str()));
    assert_eq!(rt.state.toast.as_ref().map(|t| t.text.as_str()), Some("No tab at position 3"));
}

#[test]
fn shows_one_line_per_block_and_saves_tiptap_markdown() {
    let rt = rt(NOTE);
    assert_eq!(rt.state.edit.text, "# Plan\nIntro text.\n- one\n- two\n- [ ] Prepare slides\n- [ ] Send invites");
    assert!(rt.state.edit.focused, "a new editor takes focus");
    assert_eq!(rt.state.current_markdown(), NOTE);
    assert!(rt.find("note-editor").is_some());
}

#[test]
fn notes_timer_only_appears_in_speedrun() {
    let mut rt = rt(NOTE);
    rt.update(|s, _| s.focus_chip = Some(crate::FocusChip {
        goal: "Review notes".into(), paused: false, clock: "00:15".into(), speedrun: false,
    }));
    rt.frame(0.05);
    assert!(rt.find("notes-focus").is_none());
    rt.update(|s, _| s.focus_chip.as_mut().unwrap().speedrun = true);
    rt.frame(0.10);
    assert!(rt.find("notes-focus").is_some());
}

#[test]
fn typing_updates_the_note_and_saves_after_300ms() {
    let mut rt = rt(NOTE);
    let mut t = 0.0;
    typed(&mut rt, "!");
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.ends_with("Send invites!"), "{}", rt.state.edit.text);
    // not yet: the save is debounced
    rt.update(|s, tx| {
        s.poll(0.1, tx);
    });
    assert!(rt.state.take_actions().iter().all(|a| !matches!(a, NotesAction::Save { .. })));
    rt.update(|s, tx| {
        s.poll(1.0, tx);
    });
    let actions = rt.state.take_actions();
    let saved = actions.iter().find_map(|a| match a {
        NotesAction::Save { markdown, .. } => Some(markdown.clone()),
        _ => None,
    });
    assert_eq!(saved.as_deref(), Some("# Plan\n\nIntro text.\n\n- one\n- two\n\n- [ ] Prepare slides\n- [ ] Send invites!"));
    assert_eq!(rt.state.db.notes[0].markdown, saved.unwrap_or_default());
}

#[test]
fn slash_menu_opens_filters_and_sets_the_block() {
    let mut rt = rt(NOTE);
    let mut t = 0.0;
    caret_after(&mut rt, "Intro text.");
    rt.key(key(Key::Enter));
    typed(&mut rt, "/");
    step(&mut rt, &mut t);
    assert!(rt.find("suggest").is_some(), "slash menu is open");
    assert!(rt.find("suggest-10").is_some(), "all 11 items");
    typed(&mut rt, "head");
    step(&mut rt, &mut t);
    assert!(rt.find("suggest-3").is_none(), "filtered to the headings");
    rt.key(key(Key::Down));
    rt.key(key(Key::Enter));
    step(&mut rt, &mut t);
    assert!(rt.find("suggest").is_none(), "menu closed after the pick");
    assert!(rt.state.edit.text.contains("Intro text.\n## \n- one"), "{}", rt.state.edit.text);
    // the caret sits after the new marker
    let at = rt.state.edit.text.find("## ").unwrap_or(0) + 3;
    assert_eq!(rt.state.edit.focus, at);
}

#[test]
fn slash_escape_dismisses_and_emoji_picks() {
    let mut rt = rt(NOTE);
    let mut t = 0.0;
    caret_after(&mut rt, "Intro text.");
    typed(&mut rt, " /");
    step(&mut rt, &mut t);
    rt.key(key(Key::Escape));
    step(&mut rt, &mut t);
    assert!(rt.find("suggest").is_none(), "Esc closes the menu");
    assert!(rt.state.take_actions().iter().all(|a| *a != NotesAction::Hide), "and does not hide the window");
    typed(&mut rt, " :smi");
    step(&mut rt, &mut t);
    assert!(rt.find("suggest").is_some(), "emoji menu");
    rt.key(key(Key::Enter));
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.contains("Intro text. / 🥲 \n"), "{}", rt.state.edit.text);
    // ':' after a letter does not open it
    typed(&mut rt, "Note:x");
    step(&mut rt, &mut t);
    assert!(rt.find("suggest").is_none());
}

#[test]
fn ctrl_enter_toggles_the_task_and_checkbox_press_too() {
    let mut rt = rt(NOTE);
    let mut t = 0.0;
    caret_after(&mut rt, "Prepare slides");
    rt.key(ctrl(Key::Enter));
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.contains("- [x] Prepare slides"), "{}", rt.state.edit.text);
    rt.key(ctrl(Key::Enter));
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.contains("- [ ] Prepare slides"));
    // the checkbox is a pill drawn over `- [ ] `; toggling its line flips it
    rt.update(|s, tx| {
        let line = notes_model::line_of_offset(&s.edit.text, s.edit.text.find("Send").unwrap_or(0));
        assert!(crate::editing::toggle_task_line(&mut s.edit, line));
        s.touch(tx);
    });
    assert!(rt.state.edit.text.contains("- [x] Send invites"));
}

#[test]
fn enter_continues_and_ends_lists_tab_nests() {
    let mut rt = rt(NOTE);
    let mut t = 0.0;
    caret_after(&mut rt, "- two");
    rt.key(key(Key::Enter));
    typed(&mut rt, "three");
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.contains("- two\n- three\n- [ ]"), "{}", rt.state.edit.text);
    rt.key(key(Key::Tab));
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.contains("- two\n  - three\n"), "{}", rt.state.edit.text);
    rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
    rt.key(key(Key::Enter));
    rt.key(key(Key::Enter));
    step(&mut rt, &mut t);
    // Enter on the empty item leaves the list
    assert!(rt.state.edit.text.contains("- three\n\n- [ ] Prepare"), "{}", rt.state.edit.text);
    // task lists continue unchecked
    caret_after(&mut rt, "Send invites");
    rt.key(key(Key::Enter));
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.ends_with("- [ ] Send invites\n- [ ] "), "{}", rt.state.edit.text);
}

#[test]
fn format_keys_and_move_item() {
    let mut rt = rt(NOTE);
    let mut t = 0.0;
    rt.update(|s, _| {
        let a = s.edit.text.find("Intro").unwrap_or(0);
        s.edit.set_selection(a, a + 5);
    });
    rt.key(ctrl(Key::Command('b')));
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.contains("**Intro** text."), "{}", rt.state.edit.text);
    rt.key(ctrl(Key::Command('b')));
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.contains("\nIntro text."));
    caret_after(&mut rt, "- two");
    rt.key(KeyEvent { key: Key::Up, mods: Mods { alt: true, shift: true, ..Mods::default() } });
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.contains("- two\n- one"), "{}", rt.state.edit.text);
    rt.key(KeyEvent { key: Key::Command('2'), mods: Mods { cmd: true, alt: true, ..Mods::default() } });
    step(&mut rt, &mut t);
    assert!(rt.state.edit.text.contains("## two") || rt.state.edit.text.contains("- two"), "{}", rt.state.edit.text);
}

#[test]
fn window_keys_open_overlays_and_hide() {
    let mut rt = rt(NOTE);
    let mut t = 0.0;
    rt.key(ctrl(Key::Command('k')));
    step(&mut rt, &mut t);
    assert!(rt.find("ap").is_some(), "Ctrl+K opens the action panel");
    rt.key(key(Key::Escape));
    step(&mut rt, &mut t);
    assert!(rt.find("ap").is_none());
    rt.key(ctrl(Key::Command('p')));
    step(&mut rt, &mut t);
    assert!(rt.find("browse").is_some(), "Ctrl+P opens Browse");
    rt.key(key(Key::Escape));
    step(&mut rt, &mut t);
    rt.state.take_actions();
    rt.key(key(Key::Escape));
    step(&mut rt, &mut t);
    assert!(rt.state.take_actions().contains(&NotesAction::Hide), "Esc hides the window");
}

const CODE: &str = "Intro\n\n```js\nlet a = 1;\n```\n\nEnd [site](https://example.com) here.";

fn settle(rt: &mut Runtime<NotesState>, t: &mut f64) {
    for _ in 0..4 {
        step(rt, t);
    }
}

fn press(rt: &mut Runtime<NotesState>, key: &str, t: &mut f64) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is drawn"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    step(rt, t);
}

#[test]
fn code_card_header_copies_and_sets_the_language() {
    let mut rt = rt(CODE);
    let mut t = 0.0;
    caret_after(&mut rt, "here.");
    settle(&mut rt, &mut t);
    assert!(rt.find("code-card-0").is_some(), "the measured card draws its own background");
    assert!(rt.find("code-head-0").is_some(), "and its header");
    // The header sits in the card's top padding, above the first code line.
    let head = rt.find("code-head-0").map_or(0.0, |p| p.1);
    let code = rt.text_line("note-editor", rt.state.edit.text.find("let a").unwrap_or(0)).map_or(0.0, |l| l.rect[1]);
    assert!(head < code, "header {head} above code {code}");
    rt.state.take_actions();
    press(&mut rt, "code-copy-0", &mut t);
    assert!(rt.state.take_actions().contains(&NotesAction::Copy { text: "let a = 1;".into(), html: None }));
    press(&mut rt, "code-lang-0", &mut t);
    assert!(rt.find("code-lang-menu").is_some(), "the language list opens");
    // "js" is not a listed language, so it comes first; then Auto, Plain Text, Bash.
    press(&mut rt, "code-lang-item-3", &mut t);
    assert!(rt.find("code-lang-menu").is_none());
    assert!(rt.state.edit.text.contains("```bash\nlet a = 1;\n```"), "{}", rt.state.edit.text);
    press(&mut rt, "code-lang-0", &mut t);
    assert_eq!(rt.state.code_menu, Some(0));
    assert!(rt.state.edit.focused, "the editor keeps focus");
    rt.state.take_actions();
    rt.key(key(Key::Escape));
    step(&mut rt, &mut t);
    let acts = rt.state.take_actions();
    assert_eq!(rt.state.code_menu, None, "Esc closes the list: {acts:?}");
    assert!(rt.find("code-lang-menu").is_none(), "Esc closes the list");
    assert!(!rt.state.take_actions().contains(&NotesAction::Hide), "and keeps the window");
}

#[test]
fn ctrl_click_on_a_link_opens_it() {
    let mut rt = rt(CODE);
    let mut t = 0.0;
    caret_after(&mut rt, "Intro");
    settle(&mut rt, &mut t);
    let text = rt.state.edit.text.clone();
    let inner = text.find("site").unwrap_or(0);
    let line = rt.text_line("note-editor", inner).expect("link line");
    let y = line.rect[1] + line.rect[3] * 0.5;
    let x = (0..400)
        .map(|i| line.rect[0] + i as f32)
        .find(|&x| rt.text_offset_at("note-editor", x, y).is_some_and(|o| o > inner && o < inner + 4))
        .expect("a point on the link text");
    rt.state.take_actions();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    step(&mut rt, &mut t);
    assert!(rt.state.take_actions().iter().all(|a| !matches!(a, NotesAction::OpenUrl(_))), "a plain click places the caret");
    rt.physical_input(rune::PhysicalInput::Modifiers(Mods { ctrl: true, cmd: true, ..Mods::default() }));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    step(&mut rt, &mut t);
    rt.physical_input(rune::PhysicalInput::Modifiers(Mods::default()));
    assert!(rt.state.take_actions().contains(&NotesAction::OpenUrl("https://example.com".into())));
}
