//! Keyboard navigation, filtering and actions, driven through `rune::Runtime` (real key events,
//! the real view) and, where no key is involved, straight on `LauncherState`.

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::data::*;
use crate::demo;
use crate::forms::FormField;
use crate::model::*;
use crate::state::LauncherState;
use crate::view::view;

struct Rig {
    rt: Runtime<LauncherState>,
    t: f64,
}

impl Rig {
    fn new() -> Rig {
        Rig::with(|_| {})
    }

    fn with(setup: impl FnOnce(&mut LauncherState)) -> Rig {
        let mut s = LauncherState::new();
        demo::seed(&mut s);
        setup(&mut s);
        let mut rt = Runtime::new(s, view, crate::WINDOW_SIZE, Env::new(true, 2.0));
        rt.frame(0.0);
        Rig { rt, t: 0.0 }
    }

    fn frame(&mut self) {
        self.t += 1.0 / 60.0;
        self.rt.frame(self.t);
    }

    fn press(&mut self, key: Key, mods: Mods) {
        self.rt.key(KeyEvent { key, mods });
        self.frame();
    }

    fn key(&mut self, key: Key) {
        self.press(key, Mods::default());
    }

    fn ctrl(&mut self, c: char) {
        self.press(Key::Command(c), CTRL);
    }

    fn typed(&mut self, text: &str) {
        for ch in text.chars() {
            self.key(Key::Text(ch.to_string()));
        }
    }

    fn s(&self) -> &LauncherState {
        &self.rt.state
    }

    fn actions(&mut self) -> Vec<LauncherAction> {
        self.rt.state.take_actions().into_iter().map(|o| o.action).collect()
    }

    fn titles(&self) -> Vec<String> {
        self.s().list_model().flat().iter().map(|i| i.title.clone()).collect()
    }

    fn selected(&self) -> String {
        self.s().selected_item().map(|i| i.id).unwrap_or_default()
    }
}

const CTRL: Mods = Mods { shift: false, cmd: true, alt: false, ctrl: true, logo: false };
const CTRL_SHIFT: Mods = Mods { shift: true, cmd: true, alt: false, ctrl: true, logo: false };

#[test]
fn ask_ai_is_searchable_and_opens_with_enter() {
    let mut r = Rig::new();
    r.typed("ask ai");
    assert_eq!(r.selected(), "ask-ai");
    r.key(Key::Enter);
    assert!(r.actions().iter().any(|a| matches!(a, LauncherAction::OpenChat)));
}

#[test]
fn arrows_move_the_selection_and_wrap() {
    let mut r = Rig::new();
    assert_eq!(r.selected(), "dock");
    r.key(Key::Down);
    assert_eq!(r.selected(), "notes-toggle");
    r.key(Key::Up);
    r.key(Key::Up);
    assert_eq!(r.selected(), "focus-toggle", "Up from the first row wraps to the last");
    r.key(Key::Down);
    assert_eq!(r.selected(), "dock", "Down from the last row wraps to the first");
}

#[test]
fn typing_filters_and_resets_the_selection() {
    let mut r = Rig::new();
    r.key(Key::Down);
    r.key(Key::Down);
    assert_eq!(r.s().selected_index(), 2);
    r.typed("half");
    assert_eq!(r.s().query(), "half");
    assert_eq!(r.s().selected_index(), 0, "a new query selects the first row");
    let titles = r.titles();
    assert_eq!(&titles[..4], ["Left Half", "Right Half", "Top Half", "Bottom Half"], "{titles:?}");
    assert!(titles.iter().any(|t| t == "Search Google"), "fallbacks follow the results");
}

#[test]
fn enter_runs_the_primary_action_and_snap_needs_a_window() {
    let mut r = Rig::new();
    r.typed("left half");
    r.key(Key::Enter);
    assert!(r.actions().iter().all(|a| !matches!(a, LauncherAction::Snap(_))), "no active window, nothing to move");
    assert_eq!(r.s().toast_ref().map(|t| (t.text.as_str(), t.style)), Some(("There is no window to move", ToastStyle::Failure)));

    let mut r = Rig::with(|s| s.show(ShowInfo { hidden_for_ms: 0, active: Some(ActiveWindow { title: "Doc".into(), app: "Notepad".into() }) }));
    r.typed("left half");
    r.key(Key::Enter);
    let acts = r.actions();
    assert!(acts.contains(&LauncherAction::Snap("left-half".into())), "{acts:?}");
    assert!(acts.iter().any(|a| matches!(a, LauncherAction::SaveUsage(_))), "running a command tracks its use");
}

#[test]
fn escape_goes_back_without_hiding_and_backspace_goes_back() {
    let mut r = Rig::new();
    r.rt.paste("hello");
    r.frame();
    r.key(Key::Escape);
    assert_eq!(r.s().query(), "", "Esc on root clears the search query");
    assert!(r.actions().is_empty(), "Esc does not hide the launcher");
    r.key(Key::Escape);
    assert!(r.actions().is_empty(), "Esc on empty root stays open; toggle hotkey closes it");

    r.rt.state.push(ViewId::Clipboard, ViewParams::default());
    r.frame();
    assert_eq!(r.s().stack_len(), 2);
    r.key(Key::Backspace);
    assert_eq!(r.s().stack_len(), 1, "Backspace on an empty field pops the view");
    r.rt.state.push(ViewId::Emoji, ViewParams::default());
    r.frame();
    r.key(Key::Escape);
    assert_eq!(r.s().stack_len(), 1, "Esc pops back to the previous view");
    assert!(r.actions().is_empty(), "Esc does not hide the launcher");
}

#[test]
fn escape_pops_nested_views_step_by_step() {
    let mut r = Rig::new();
    r.rt.state.push(ViewId::Clipboard, ViewParams::default());
    r.rt.state.push(ViewId::Emoji, ViewParams::default());
    r.frame();
    assert_eq!(r.s().stack_len(), 3);
    r.key(Key::Escape);
    assert_eq!(r.s().stack_len(), 2);
    assert!(r.actions().is_empty());
    r.key(Key::Escape);
    assert_eq!(r.s().stack_len(), 1);
    assert!(r.actions().is_empty());
    r.key(Key::Escape);
    assert_eq!(r.s().stack_len(), 1);
    assert!(r.actions().is_empty());
}

#[test]
fn tab_opens_file_search_with_the_query() {
    let mut r = Rig::new();
    r.typed("report ");
    r.key(Key::Tab);
    assert_eq!(r.s().view(), ViewId::Files);
    assert_eq!(r.s().query(), "report");
    assert_eq!(r.s().params().query.as_deref(), Some("report"));
}

#[test]
fn ctrl_k_opens_the_action_panel_which_filters_and_runs() {
    let mut r = Rig::new();
    r.typed("raycast notes");
    r.ctrl('k');
    assert!(r.s().panel_open());
    let all: Vec<String> = r.s().panel_actions().iter().map(|a| a.title.clone()).collect();
    assert_eq!(all, ["Toggle Notes Window", "Add to Favorites"]);
    // The panel has its own filter, case-insensitive substring on the title.
    r.typed("FAV");
    let filtered: Vec<String> = r.s().panel_actions().iter().map(|a| a.title.clone()).collect();
    assert_eq!(filtered, ["Add to Favorites"]);
    r.typed("zzz");
    assert!(r.s().panel_actions().is_empty());
    r.key(Key::Backspace);
    r.key(Key::Backspace);
    r.key(Key::Backspace);
    r.key(Key::Enter);
    assert!(!r.s().panel_open(), "running an action closes the panel");
    assert_eq!(r.s().toast_ref().map(|t| t.text.as_str()), Some("Added to Favorites"));
    assert!(r.s().favorites.is_favorite("notes-toggle"));
}

#[test]
fn escape_closes_the_panel_before_hiding() {
    let mut r = Rig::new();
    r.ctrl('k');
    assert!(r.s().panel_open());
    r.key(Key::Escape);
    assert!(!r.s().panel_open());
    assert!(r.actions().is_empty(), "the first Esc only closes the panel");
    r.ctrl('k');
    r.ctrl('k');
    assert!(!r.s().panel_open(), "Ctrl K toggles");
    r.key(Key::Escape);
    assert!(r.actions().is_empty(), "Esc on root does not hide the launcher");
}

#[test]
fn panel_arrows_wrap_and_shortcuts_work_inside_it() {
    let mut r = Rig::new();
    r.typed("raycast notes");
    r.ctrl('k');
    assert_eq!(r.s().panel_index(), Some(0));
    r.key(Key::Up);
    assert_eq!(r.s().panel_index(), Some(1), "Up from the first wraps");
    r.key(Key::Down);
    assert_eq!(r.s().panel_index(), Some(0));
    r.ctrl('f');
    assert!(!r.s().panel_open());
    assert!(r.s().favorites.is_favorite("notes-toggle"), "an action shortcut runs from the panel");
}

#[test]
fn favorites_shortcuts_toggle_and_reorder() {
    let mut r = Rig::new();
    // Dock is selected on an empty query.
    r.ctrl('f');
    assert_eq!(r.s().favorites.ids(), ["dock"]);
    assert!(matches!(r.actions().last(), Some(LauncherAction::SaveFavorites(ids)) if ids == &["dock".to_string()]));
    r.key(Key::Down);
    r.ctrl('f');
    assert_eq!(r.s().favorites.ids(), ["dock", "notes-toggle"]);
    let titles = r.s().list_model().sections.iter().map(|s| s.title.clone().unwrap_or_default()).collect::<Vec<_>>();
    assert_eq!(titles, ["Favorites", "Suggestions"]);
    // Move the second favourite up (Ctrl Shift Up) while it is selected.
    let sel = r.selected();
    assert_eq!(sel, "notes-toggle");
    r.press(Key::Up, CTRL_SHIFT);
    assert_eq!(r.s().favorites.ids(), ["notes-toggle", "dock"]);
    // The selection stays on its row, so it now sits on "dock"; select the top row and try again.
    assert_eq!(r.selected(), "dock");
    r.key(Key::Up);
    assert_eq!(r.selected(), "notes-toggle");
    r.press(Key::Up, CTRL_SHIFT);
    assert_eq!(r.s().favorites.ids(), ["notes-toggle", "dock"], "moving the first favourite up does nothing");
}

#[test]
fn calculator_row_comes_first_and_copies_without_commas() {
    let mut r = Rig::new();
    r.typed("1000 * 12");
    let model = r.s().list_model();
    let first = &model.sections[0];
    assert_eq!(first.title.as_deref(), Some("Calculator"));
    assert_eq!(first.items[0].title, "12,000");
    r.key(Key::Enter);
    let acts = r.actions();
    assert!(acts.contains(&LauncherAction::Copy("12000".into())), "{acts:?}");
    r.press(Key::Enter, CTRL);
    assert!(r.actions().contains(&LauncherAction::Paste("12000".into())), "Ctrl Enter pastes the answer");
}

#[test]
fn clipboard_view_filters_on_text_and_source() {
    let mut r = Rig::with(|s| s.push(ViewId::Clipboard, ViewParams::default()));
    assert_eq!(r.titles().len(), 8);
    r.typed("edge");
    let titles = r.titles();
    assert_eq!(titles, ["https://github.com/rayca\u{2026}".replace("rayca\u{2026}", "raycast/extensions"), "https://example.com/pricing".to_string()], "source names are searched too");
    // Fuzzy: "npm" is also a subsequence of longer texts, like in Electron; a whole word is not.
    r.rt.state.set_query("reduce");
    assert_eq!(r.titles(), ["const total = items.reduce((sum, item) => sum + item.price, 0);"]);
    r.rt.state.set_query("zzzzzz");
    assert!(r.titles().is_empty());
    let empty = r.s().list_model().empty.map(|e| e.title);
    assert_eq!(empty.as_deref(), Some("No matching entries"));
}

#[test]
fn delete_all_entries_needs_two_presses_within_three_seconds() {
    let mut r = Rig::with(|s| s.push(ViewId::Clipboard, ViewParams::default()));
    r.press(Key::Command('x'), CTRL_SHIFT);
    assert!(!r.actions().contains(&LauncherAction::ClearClips));
    assert_eq!(r.s().toast_ref().map(|t| (t.text.as_str(), t.style)), Some(("Press Ctrl Shift X again to delete all entries", ToastStyle::Failure)));
    r.rt.state.set_clock(Some(demo::NOW + 1000));
    r.press(Key::Command('x'), CTRL_SHIFT);
    assert!(r.actions().contains(&LauncherAction::ClearClips));
    // Too late: the confirmation starts over.
    r.rt.state.set_clock(Some(demo::NOW + 9000));
    r.press(Key::Command('x'), CTRL_SHIFT);
    assert!(!r.actions().contains(&LauncherAction::ClearClips));
}

#[test]
fn emoji_grid_moves_by_columns_and_clamps() {
    let mut r = Rig::with(|s| s.push(ViewId::Emoji, ViewParams::default()));
    assert_eq!(r.s().selected_index(), 0);
    r.key(Key::Right);
    assert_eq!(r.s().selected_index(), 1);
    r.key(Key::Down);
    assert_eq!(r.s().selected_index(), 9, "Down moves a whole row of 8");
    r.key(Key::Left);
    r.key(Key::Left);
    r.key(Key::Left);
    assert_eq!(r.s().selected_index(), 6);
    r.key(Key::Up);
    r.key(Key::Up);
    assert_eq!(r.s().selected_index(), 0, "no wrap: clamped at the first cell");
    // With text in the field, Left and Right belong to the caret.
    r.typed("p");
    let before = r.s().selected_index();
    r.key(Key::Right);
    assert_eq!(r.s().selected_index(), before);
}

#[test]
fn emoji_filter_is_ranked_by_name_and_keywords() {
    let mut r = Rig::with(|s| s.push(ViewId::Emoji, ViewParams::query("party")));
    let results = r.s().emoji_results();
    assert!(!results.is_empty() && results.len() < 20, "{} results", results.len());
    assert!(results.iter().any(|e| e.name.to_lowercase().contains("part")), "party keyword matches");
    r.rt.state.set_query("zzzzzz");
    assert!(r.s().emoji_results().is_empty());
}

#[test]
fn file_search_waits_70_ms_and_asks_for_six_on_the_root_and_forty_in_the_view() {
    let mut r = Rig::new();
    r.typed("re");
    assert!(r.actions().is_empty(), "nothing before the debounce");
    r.rt.state.set_clock(Some(demo::NOW + 30));
    r.rt.state.tick();
    assert!(r.actions().is_empty());
    r.rt.state.set_clock(Some(demo::NOW + 80));
    r.rt.state.tick();
    assert_eq!(r.actions(), vec![LauncherAction::SearchFiles { query: "re".into(), limit: 6 }]);

    r.rt.state.push(ViewId::Files, ViewParams::query("report"));
    r.rt.state.set_clock(Some(demo::NOW + 200));
    r.rt.state.tick();
    assert_eq!(r.actions(), vec![LauncherAction::SearchFiles { query: "report".into(), limit: 40 }]);
    // One character is not searched.
    r.rt.state.set_query("r");
    r.rt.state.set_clock(Some(demo::NOW + 400));
    r.rt.state.tick();
    assert!(r.actions().is_empty());
}

#[test]
fn file_results_show_under_the_query_they_answer() {
    let mut s = LauncherState::new();
    demo::seed(&mut s);
    s.set_query("report");
    s.set_file_results("report", demo::report_files());
    let model = s.list_model();
    let files = model.sections.iter().find(|x| x.title.as_deref() == Some("Files")).expect("Files section");
    assert_eq!(files.items.len(), 4);
    assert_eq!(files.items[0].title, "Report Cover.png");
    assert_eq!(files.items[0].subtitle.as_deref(), Some("~\\Pictures"));
    assert_eq!(files.items[0].actions.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), ["Open", "Show in File Explorer", "Copy Path", "Paste Path to Active App"]);
}

#[test]
fn toast_clears_after_2600_ms() {
    let mut s = LauncherState::new();
    s.set_clock(Some(1_000));
    s.toast("Copied", ToastStyle::Success);
    s.set_clock(Some(1_000 + 2599));
    assert!(!s.tick());
    assert!(s.toast_ref().is_some());
    s.set_clock(Some(1_000 + 2600));
    assert!(s.tick());
    assert!(s.toast_ref().is_none());
}

#[test]
fn replies_run_the_follow_up_effects() {
    let mut s = LauncherState::new();
    demo::seed(&mut s);
    s.set_query("copy path");
    // The Microsoft Edge row has Copy Path; select it by searching its name.
    s.set_query("microsoft edge");
    let item = s.selected_item().expect("Microsoft Edge row");
    let copy = item.actions.iter().find(|a| a.title == "Copy Path").cloned().expect("Copy Path");
    s.run(&copy);
    let out = s.take_actions();
    let id = out.iter().find(|o| matches!(o.action, LauncherAction::Copy(_))).map(|o| o.id).expect("Copy emitted");
    assert!(s.toast_ref().is_none(), "the toast waits for the reply");
    s.resolve(id, Ok(None));
    assert_eq!(s.toast_ref().map(|t| t.text.as_str()), Some("Path copied"));
    s.resolve(id, Err("late".into()));
    s.resolve(9999, Err("Clipboard is busy".into()));
    assert_eq!(s.toast_ref().map(|t| (t.text.as_str(), t.style)), Some(("Clipboard is busy", ToastStyle::Failure)));
}

#[test]
fn theme_and_focus_toggle_replies() {
    let mut s = LauncherState::new();
    demo::seed(&mut s);
    s.set_query("appearance");
    let a = s.selected_item().expect("theme row").actions[0].clone();
    s.run(&a);
    let id = s.take_actions().iter().find(|o| matches!(o.action, LauncherAction::System(SystemCmd::Theme))).map(|o| o.id).expect("system emitted");
    s.resolve(id, Ok(Some("dark".into())));
    assert_eq!(s.toast_ref().map(|t| t.text.as_str()), Some("Switched to dark mode"));

    s.set_query("toggle focus");
    let a = s.selected_item().expect("focus row").actions[0].clone();
    assert_eq!(a.title, "Start Focus Session", "no session yet");
    s.run(&a);
    let id = s.take_actions().iter().find(|o| matches!(o.action, LauncherAction::ToggleFocus)).map(|o| o.id).expect("toggle emitted");
    s.resolve(id, Ok(Some("needs-setup".into())));
    assert_eq!(s.view(), ViewId::FocusStart, "needs-setup opens the form");
}

#[test]
fn showing_after_a_long_pause_starts_over() {
    let mut s = LauncherState::new();
    demo::seed(&mut s);
    s.push(ViewId::Clipboard, ViewParams::default());
    s.show(ShowInfo { hidden_for_ms: 60_000, active: None });
    assert_eq!(s.view(), ViewId::Clipboard, "a quick return keeps the view");
    s.show(ShowInfo { hidden_for_ms: 90_001, active: None });
    assert_eq!(s.view(), ViewId::Root);
    assert_eq!(s.stack_len(), 1);
}

#[test]
fn open_view_stacks_root_under_the_view() {
    let mut s = LauncherState::new();
    s.set_query("abc");
    s.open_view(ViewId::FocusPause, ViewParams::default());
    assert_eq!((s.stack_len(), s.view(), s.query()), (2, ViewId::FocusPause, ""));
    assert_eq!(ViewId::parse("focus-categories"), Some(ViewId::FocusCategories));
    assert_eq!(ViewId::parse("nope"), None);
}

#[test]
fn start_form_submits_with_ctrl_enter_and_closes_on_success() {
    let mut r = Rig::with(|s| s.open_view(ViewId::FocusStart, ViewParams::default()));
    assert!(r.s().focus_form.ready);
    assert_eq!(r.s().focus_form.goal.text, "Write the quarterly report", "seeded from lastSetup");
    r.press(Key::Enter, CTRL);
    let out = r.rt.state.take_actions();
    let start = out.iter().find(|o| matches!(o.action, LauncherAction::StartFocus(_))).expect("StartFocus emitted");
    let LauncherAction::StartFocus(setup) = &start.action else { unreachable!() };
    assert_eq!(setup.duration_ms, Some(25 * 60_000));
    assert_eq!(setup.items.len(), 3);
    r.rt.state.resolve(start.id, Ok(None));
    assert_eq!(r.actions(), vec![LauncherAction::Hide]);
}

#[test]
fn duration_popup_fits_between_search_and_footer() {
    let mut r = Rig::with(|s| s.open_view(ViewId::FocusStart, ViewParams::default()));
    r.rt.update(|s, tx| { s.open_dropdown(FormField::Duration); s.finish(tx); });
    r.frame();
    let elements = r.rt.elements();
    let rect = |key: &str| elements.iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("missing {key}")).rect;
    let [_, top, _, height] = rect("form-wrap");
    let [x, y, w, h] = rect("dd-popup");
    let trigger = rect("dd-duration");
    assert!((x - trigger[0]).abs() < 1.0 && (w - trigger[2]).abs() < 1.0);
    assert!(h >= 36.0 && y >= top && y + h <= top + height);
}

#[test]
fn choosing_speedrun_submits_the_checklist_action() {
    let mut r = Rig::with(|s| s.open_view(ViewId::FocusStart, ViewParams::default()));
    r.rt.update(|s, tx| {
        s.open_dropdown(FormField::Mode);
        s.pick_option(FormField::Mode, 2);
        s.finish(tx);
    });
    r.frame();
    assert!(r.s().focus_form.speedrun);
    let (x, y) = r.rt.find("footer-primary").expect("Speedrun start button");
    r.rt.pointer_move(x, y);
    r.frame();
    assert_eq!(r.s().speedrun_hover, Some("start-button"));
    assert!(r.rt.find("speedrun-shimmer").is_some());
    r.rt.pointer_move(1.0, 1.0);
    r.frame();
    assert_eq!(r.s().speedrun_hover, None);
    r.press(Key::Enter, CTRL);
    assert!(r.actions().contains(&LauncherAction::StartSpeedrun));
}

#[test]
fn duration_dropdown_opens_with_down_and_picks_with_enter() {
    let mut s = LauncherState::new();
    demo::seed(&mut s);
    s.open_view(ViewId::FocusStart, ViewParams::default());
    let down = KeyEvent::from(Key::Down);
    assert!(s.on_dropdown_key(FormField::Duration, &down));
    assert!(s.focus_form.duration_dd.open);
    assert_eq!(s.focus_form.duration_dd.sel, 3, "the list opens on the current value (25 minutes)");
    s.on_dropdown_key(FormField::Duration, &down);
    assert!(s.on_dropdown_key(FormField::Duration, &KeyEvent::from(Key::Enter)));
    assert_eq!(s.focus_form.duration_ms, Some(30 * 60_000));
    assert!(!s.focus_form.duration_dd.open);
    // A typed duration becomes the first option.
    s.on_dropdown_key(FormField::Duration, &down);
    s.focus_form.duration_dd.text = rune::TextEdit::new("1h 15m");
    s.dropdown_text_changed(FormField::Duration);
    let opts = s.dropdown_filtered(FormField::Duration);
    assert_eq!(opts[0].label, "1 hour 15 min");
    assert!(s.on_dropdown_key(FormField::Duration, &KeyEvent::from(Key::Escape)), "Esc closes the list, not the launcher");
    assert!(!s.focus_form.duration_dd.open);
    assert!(s.take_actions().is_empty());
}

#[test]
fn token_picker_adds_removes_and_hides_chosen_items() {
    let mut s = LauncherState::new();
    demo::seed(&mut s);
    s.open_view(ViewId::FocusStart, ViewParams::default());
    s.field_focused(FormField::Picker);
    assert!(s.focus_form.picker.open);
    let before = s.focus_form.items.len();
    let sugg = s.picker_suggestions();
    assert!(sugg.iter().all(|x| x.key != "cat:social" && x.key != "cat:c-demo"), "chosen categories are hidden");
    s.picker_add(0);
    assert_eq!(s.focus_form.items.len(), before + 1);
    // Backspace on an empty field removes the last token.
    assert!(s.on_picker_key(&KeyEvent::from(Key::Backspace)));
    assert_eq!(s.focus_form.items.len(), before);
    s.focus_form.picker.text = rune::TextEdit::new("edge");
    let sugg = s.picker_suggestions();
    assert!(sugg.iter().any(|x| x.label == "Microsoft Edge"));
    assert_eq!(sugg.last().map(|x| x.label.as_str()), Some("Website: edge.com"));
}

#[test]
fn category_form_saves_with_a_reply_that_pops() {
    let mut s = LauncherState::new();
    demo::seed(&mut s);
    s.open_view(ViewId::FocusCategory, ViewParams::default());
    s.category_form.name = rune::TextEdit::new("Games");
    let a = s.current_actions().remove(0);
    assert_eq!(a.title, "Create Category");
    s.run(&a);
    let out = s.take_actions();
    let save = out.iter().find(|o| matches!(o.action, LauncherAction::SaveCategory(_))).expect("SaveCategory");
    s.resolve(save.id, Ok(None));
    assert_eq!(s.view(), ViewId::Root, "saving pops back");
    assert_eq!(s.toast_ref().map(|t| t.text.as_str()), Some("Category created"));
}

#[test]
fn pause_and_categories_views_list_what_electron_lists() {
    let mut s = LauncherState::new();
    demo::seed(&mut s);
    s.set_focus_state(demo::focus_state("running"));
    s.open_view(ViewId::FocusPause, ViewParams::default());
    let titles: Vec<String> = s.list_model().flat().iter().map(|i| i.title.clone()).collect();
    assert_eq!(titles, ["5 minutes", "10 minutes", "15 minutes", "30 minutes", "1 hour", "Until I Resume"]);
    s.open_view(ViewId::FocusCategories, ViewParams::default());
    let model = s.list_model();
    let sections: Vec<&str> = model.sections.iter().filter_map(|x| x.title.as_deref()).collect();
    assert_eq!(sections, ["Custom", "Built-in"]);
    assert_eq!(model.sections[0].items[0].subtitle.as_deref(), Some("1 app \u{b7} 2 websites"));
    assert_eq!(model.len(), 7);
}

#[test]
fn running_session_adds_its_commands() {
    let mut s = LauncherState::new();
    demo::seed(&mut s);
    let ids = |s: &LauncherState| s.commands().iter().map(|c| c.id.clone()).filter(|i| i.starts_with("focus-")).collect::<Vec<_>>();
    assert_eq!(ids(&s), ["focus-start", "focus-toggle", "focus-categories", "focus-category"]);
    s.set_focus_state(demo::focus_state("running"));
    assert_eq!(ids(&s), ["focus-start", "focus-toggle", "focus-edit", "focus-pause", "focus-complete", "focus-categories", "focus-category"]);
    s.set_focus_state(demo::focus_state("paused"));
    assert!(ids(&s).contains(&"focus-resume".to_string()) && !ids(&s).contains(&"focus-pause".to_string()));
}

#[test]
fn windows_launcher_opens_expanded_without_compact_mode() {
    let r = Rig::with(|s| s.show(ShowInfo { active: None, hidden_for_ms: 0 }));
    assert!(r.rt.find("search").is_some());
    assert!(r.rt.find("row-0").is_some());
    assert!(r.rt.find("footer").is_some());
}

#[test]
fn windows_type_filter_is_clickable_at_desktop_scale() {
    let mut r = Rig::with(|s| s.open_view(ViewId::Clipboard, ViewParams::default()));
    for key in ["type-filter", "type-2"] {
        let (x,y) = r.rt.find(key).expect("filter control");
        r.rt.pointer_down(x,y);
        r.rt.pointer_up(x,y);
        r.frame();
    }
    assert_eq!(r.s().type_filter, 2);
    assert!(!r.s().filter_open);
    let model = r.s().list_model();
    assert!(!model.is_empty());
    assert!(model.flat().iter().all(|item| item.title.starts_with("http")));
    r.key(Key::Backspace);
    assert_eq!(r.s().type_filter, 0);
}

#[test]
fn every_rendered_row_has_a_key() {
    let r = Rig::new();
    for i in 0..5 {
        assert!(r.rt.find(&format!("row-{i}")).is_some(), "row-{i}");
    }
    assert!(r.rt.find("footer").is_some() && r.rt.find("searchbar").is_some());
}

#[test]
fn clicking_a_row_runs_its_primary_action() {
    let mut r = Rig::new();
    let (x, y) = r.rt.find("row-2").expect("row-2");
    r.rt.pointer_move(x, y);
    r.rt.pointer_down(x, y);
    r.rt.pointer_up(x, y);
    r.frame();
    let acts = r.actions();
    assert!(acts.contains(&LauncherAction::CreateNote), "row 2 is Create note: {acts:?}");
}
