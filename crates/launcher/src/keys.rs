//! Keyboard behaviour (`Launcher.tsx` `onKeyDown`, `List.tsx`, `ActionPanel.tsx`, `EmojiView.tsx`,
//! `fields.tsx`). Every handler returns whether it consumed the key, like `preventDefault`.

use rune::{Key, KeyEvent, TextEdit};

use crate::forms::{DropdownState, FormField, Opt, filter_options, parse_duration, suggestions, LocalNow};
use crate::model::*;
use crate::state::LauncherState;

/// `e.key.toLowerCase()` of the Electron event for a Rune key, or `None` for keys that never match
/// a shortcut.
pub fn key_name(ev: &KeyEvent) -> Option<String> {
    Some(match &ev.key {
        Key::Command(c) => c.to_lowercase().to_string(),
        Key::Text(t) => t.to_lowercase(),
        Key::Enter => "enter".into(),
        Key::Escape => "escape".into(),
        Key::Tab => "tab".into(),
        Key::Backspace => "backspace".into(),
        Key::Delete => "delete".into(),
        Key::Up => "arrowup".into(),
        Key::Down => "arrowdown".into(),
        Key::Left => "arrowleft".into(),
        Key::Right => "arrowright".into(),
        Key::Home => "home".into(),
        Key::End => "end".into(),
        Key::PageUp => "pageup".into(),
        Key::PageDown => "pagedown".into(),
        _ => return None,
    })
}

/// `isCombo(e, combo)` (`ui.tsx:61-72`): exact modifiers, Cmd counts as Ctrl.
pub fn combo_matches(ev: &KeyEvent, combo: &str) -> bool {
    let combo = combo.to_lowercase();
    let mut parts: Vec<&str> = combo.split('+').collect();
    let Some(key) = parts.pop() else { return false };
    let (ctrl, shift, alt) = (parts.contains(&"ctrl"), parts.contains(&"shift"), parts.contains(&"alt"));
    let m = ev.mods;
    if (m.cmd || m.ctrl || m.logo) != ctrl || m.shift != shift || m.alt != alt {
        return false;
    }
    key_name(ev).is_some_and(|k| k == key)
}

fn is_plain_enter(ev: &KeyEvent) -> bool {
    let m = ev.mods;
    ev.key == Key::Enter && !(m.cmd || m.ctrl || m.logo) && !m.shift && !m.alt
}

fn no_mods(ev: &KeyEvent) -> bool {
    let m = ev.mods;
    !(m.cmd || m.ctrl || m.logo) && !m.shift && !m.alt
}

impl LauncherState {
    /// Runs the action whose shortcut matches. Returns whether one did.
    fn run_shortcut(&mut self, ev: &KeyEvent, actions: &[Action]) -> bool {
        if let Some(a) = actions.iter().find(|a| a.shortcut.is_some_and(|s| combo_matches(ev, s))) {
            let a = a.clone();
            self.run(&a);
            return true;
        }
        false
    }

    /// `setPanelOpen`: opens the panel with an empty filter, or closes it.
    pub fn set_panel_open(&mut self, open: bool) {
        self.filter_open = false;
        if open {
            if self.panel.is_none() {
                let mut query = TextEdit::new("");
                query.focused = true;
                self.panel_query = query;
                self.panel = Some(crate::state::Panel { sel: 0 });
                self.search.focused = false;
                self.focus_form.goal.focused = false;
                self.category_form.name.focused = false;
            }
        } else if self.panel.take().is_some() {
            self.panel_query.focused = false;
            self.refocus();
        }
    }

    /// Puts focus back where it was before the panel opened.
    fn refocus(&mut self) {
        match self.view() {
            ViewId::FocusStart | ViewId::FocusEdit => self.focus_form.goal.focused = true,
            ViewId::FocusCategory => self.category_form.name.focused = true,
            _ => self.search.focused = true,
        }
    }

    /// `setPanelOpen(o => !o)` when there are actions.
    pub fn toggle_panel(&mut self) {
        if !self.current_actions().is_empty() {
            let open = self.panel.is_none();
            self.set_panel_open(open);
        }
    }

    /// The Esc key goes back: pops a sub-view, or clears the root query, without hiding the
    /// launcher (closing the launcher is done with its global toggle hotkey, e.g. Alt+D).
    fn escape(&mut self) {
        if self.stack.len() > 1 {
            self.pop();
        } else if !self.query().is_empty() {
            self.set_query_text("");
        }
    }

    /// The search field's key handler (`Launcher.tsx:179-208`), in the Electron order: Ctrl+K,
    /// Esc, action shortcuts, the view's own keys, plain Enter, Backspace on an empty field.
    pub fn on_search_key(&mut self, ev: &KeyEvent) -> bool {
        if self.filter_open && ev.key == Key::Escape {
            self.filter_open = false;
            return true;
        }
        if self.resting() && (matches!(ev.key, Key::Down | Key::Up) || is_plain_enter(ev)) {
            self.show_suggestions = true;
            self.select(0);
            return true;
        }
        if combo_matches(ev, "ctrl+k") {
            self.toggle_panel();
            return true;
        }
        if ev.key == Key::Escape {
            self.escape();
            return true;
        }
        let actions = self.current_actions();
        if self.run_shortcut(ev, &actions) {
            return true;
        }
        if self.view_key(ev) {
            return true;
        }
        if is_plain_enter(ev) {
            if let Some(a) = actions.first() {
                let a = a.clone();
                self.run(&a);
            }
            return true;
        }
        if ev.key == Key::Backspace && self.search.text.is_empty() && self.stack.len() > 1 && no_mods(ev) {
            self.pop();
            return true;
        }
        false
    }

    /// The view's `keyRef` handler: list arrows and Tab on the root, the emoji grid.
    fn view_key(&mut self, ev: &KeyEvent) -> bool {
        if self.view() == ViewId::Root && ev.key == Key::Tab && !ev.mods.shift {
            let q = self.query().to_string();
            self.push(ViewId::Files, ViewParams::query(q));
            return true;
        }
        if self.view() == ViewId::Emoji {
            return self.emoji_key(ev);
        }
        let n = self.list_model().len();
        if n == 0 {
            return false;
        }
        let step = match ev.key {
            Key::Down => 1,
            Key::Up => -1,
            _ => return false,
        };
        let index = self.sel.min(n - 1) as i64;
        self.select((index + step).rem_euclid(n as i64) as usize);
        true
    }

    /// Moves the selection and asks for the row to scroll into view.
    pub(crate) fn select(&mut self, index: usize) {
        self.sel = index;
        let key = if self.view() == ViewId::Emoji { format!("cell-{index}") } else { format!("row-{index}") };
        self.scroll_req = Some(key);
    }

    /// `onMouseMove` of a row or cell: hover moves the selection.
    pub fn hover(&mut self, index: usize) {
        if self.sel != index {
            self.sel = index;
        }
    }

    /// `onClick` of a list row: select it and run its primary action.
    pub fn click_row(&mut self, index: usize) {
        self.sel = index;
        let actions = self.current_actions();
        if let Some(a) = actions.first() {
            let a = a.clone();
            self.run(&a);
        }
        self.after_click();
    }

    /// Clicking an emoji pastes it (`api.run({ title: 'Paste', ... })`).
    pub fn click_emoji(&mut self, index: usize) {
        self.sel = index;
        if let Some(a) = self.current_actions().first() {
            let a = a.clone();
            self.run(&a);
        }
        self.after_click();
    }

    /// The Electron launcher keeps focus in the search field when you click a row.
    fn after_click(&mut self) {
        if self.panel.is_none() && !self.view().is_form() {
            self.search.focused = true;
        }
    }

    fn emoji_key(&mut self, ev: &KeyEvent) -> bool {
        let n = self.emoji_results().len();
        if n == 0 {
            return false;
        }
        let delta: i64 = match ev.key {
            Key::Right => 1,
            Key::Left => -1,
            Key::Down => 8,
            Key::Up => -8,
            _ => return false,
        };
        // Left and Right move the text caret while typing, so only take them over with an empty field.
        if !self.search.text.is_empty() && delta.abs() == 1 {
            return false;
        }
        let index = self.sel.min(n - 1) as i64;
        self.select((index + delta).clamp(0, n as i64 - 1) as usize);
        true
    }

    // ------------------------------------------------------------------ action panel

    /// The actions the panel shows: titles containing the filter, case-insensitively.
    pub fn panel_actions(&self) -> Vec<Action> {
        let Some(_) = &self.panel else { return Vec::new() };
        let q = self.panel_query.text.trim().to_lowercase();
        self.current_actions().into_iter().filter(|a| a.title.to_lowercase().contains(&q)).collect()
    }

    /// The selected panel row (`index`), or `None` with nothing to show.
    pub fn panel_index(&self) -> Option<usize> {
        let p = self.panel.as_ref()?;
        let n = self.panel_actions().len();
        (n > 0).then(|| p.sel.min(n - 1))
    }

    /// Runs a panel row: close the panel, then the action (`ActionPanel` `run`).
    pub fn panel_run(&mut self, a: &Action) {
        self.set_panel_open(false);
        self.run(a);
    }

    pub fn panel_hover(&mut self, i: usize) {
        if let Some(p) = &mut self.panel {
            p.sel = i;
        }
    }

    /// The panel's filter changed: the selection starts over (`setSel(0)`).
    pub fn panel_filter_changed(&mut self) {
        if let Some(p) = &mut self.panel {
            p.sel = 0;
        }
    }

    /// The panel's key handler (`ActionPanel.tsx:30-51`).
    pub fn on_panel_key(&mut self, ev: &KeyEvent) -> bool {
        if self.panel.is_none() {
            return false;
        }
        if ev.key == Key::Escape || combo_matches(ev, "ctrl+k") {
            self.set_panel_open(false);
            return true;
        }
        let filtered = self.panel_actions();
        if matches!(ev.key, Key::Down | Key::Up) {
            if !filtered.is_empty() {
                let step = if ev.key == Key::Down { 1 } else { -1 };
                let index = self.panel_index().unwrap_or(0) as i64;
                let next = (index + step).rem_euclid(filtered.len() as i64) as usize;
                if let Some(p) = &mut self.panel {
                    p.sel = next;
                }
                self.scroll_req = Some(format!("ap-{next}"));
            }
            return true;
        }
        if ev.key == Key::Enter && !(ev.mods.cmd || ev.mods.ctrl || ev.mods.logo) && !ev.mods.shift {
            if let Some(i) = self.panel_index() {
                let a = filtered[i].clone();
                self.panel_run(&a);
            }
            return true;
        }
        let all = self.current_actions();
        if let Some(a) = all.iter().find(|a| a.shortcut.is_some_and(|s| combo_matches(ev, s))) {
            let a = a.clone();
            self.panel_run(&a);
            return true;
        }
        false
    }

    // ------------------------------------------------------------------ forms

    /// The window-level handler of form views (`Launcher.tsx:112-141`). Fields that consume a key
    /// return true first, which is `preventDefault`.
    pub fn on_form_key(&mut self, ev: &KeyEvent) -> bool {
        if !self.view().is_form() {
            return false;
        }
        if self.panel.is_some() {
            return self.on_panel_key(ev);
        }
        if combo_matches(ev, "ctrl+k") {
            if !self.current_actions().is_empty() {
                self.set_panel_open(true);
            }
            return true;
        }
        // The source tests `e.key === 'Escape'` before `shift+escape`, so Shift+Esc hides too.
        if ev.key == Key::Escape {
            self.escape();
            return true;
        }
        let actions = self.current_actions();
        self.run_shortcut(ev, &actions)
    }

    fn local_now(&self) -> LocalNow {
        LocalNow::from_epoch_ms(self.now_ms(), self.tz_offset_min)
    }

    /// The options of a dropdown field.
    pub(crate) fn dropdown_options(&self, field: FormField) -> Vec<Opt<DdValue>> {
        match field {
            FormField::Duration => self.focus_form.duration_options().into_iter().map(|o| Opt { value: DdValue::Ms(o.value), label: o.label }).collect(),
            FormField::Mode => {
                let mut modes = vec![
                    Opt { value: DdValue::Mode(focus_engine::Mode::Block), label: "Block Apps & Websites".into() },
                    Opt { value: DdValue::Mode(focus_engine::Mode::Allow), label: "Allow Apps & Websites".into() },
                ];
                if !self.focus_form.edit {
                    modes.push(Opt { value: DdValue::Speedrun, label: crate::forms::SPEEDRUN_LABEL.into() });
                }
                modes
            }
            FormField::Icon => crate::forms::ICON_CHOICES.iter().map(|k| Opt { value: DdValue::Icon((*k).to_string()), label: crate::forms::icon_label(k) }).collect(),
            _ => Vec::new(),
        }
    }

    /// The current value of a dropdown field.
    pub(crate) fn dropdown_value(&self, field: FormField) -> Option<DdValue> {
        match field {
            FormField::Duration => Some(DdValue::Ms(self.focus_form.duration_ms)),
            FormField::Mode if self.focus_form.speedrun => Some(DdValue::Speedrun),
            FormField::Mode => Some(DdValue::Mode(self.focus_form.mode)),
            FormField::Icon => Some(DdValue::Icon(self.category_form.icon.clone())),
            _ => None,
        }
    }

    /// `filtered` of a dropdown, with the typed custom duration first.
    pub(crate) fn dropdown_filtered(&self, field: FormField) -> Vec<Opt<DdValue>> {
        let Some(dd) = self.dropdown_ref(field) else { return Vec::new() };
        let text = dd.text.text.clone();
        let custom = (field == FormField::Duration && !text.trim().is_empty())
            .then(|| parse_duration(&text, &self.local_now()))
            .flatten()
            .map(|(label, ms)| Opt { value: DdValue::Ms(Some(ms)), label });
        filter_options(&self.dropdown_options(field), &text, custom)
    }

    pub(crate) fn dropdown_ref(&self, field: FormField) -> Option<&DropdownState> {
        match field {
            FormField::Duration => Some(&self.focus_form.duration_dd),
            FormField::Mode => Some(&self.focus_form.mode_dd),
            FormField::Icon => Some(&self.category_form.icon_dd),
            _ => None,
        }
    }

    /// Opens a dropdown with the selection on the current value (`useEffect([open, text])`).
    pub fn open_dropdown(&mut self, field: FormField) {
        self.close_pickers_except(Some(field));
        let value = self.dropdown_value(field);
        if let Some(dd) = self.dropdown_mut(field) {
            dd.open = true;
            dd.text = TextEdit::new("");
            dd.text.focused = true;
        }
        let sel = {
            let filtered = self.dropdown_filtered(field);
            filtered.iter().position(|o| Some(&o.value) == value.as_ref()).unwrap_or(0)
        };
        if let Some(dd) = self.dropdown_mut(field) {
            dd.sel = sel;
        }
        self.focus_req = Some(dd_input_key(field));
    }

    /// The filter text changed: selection to the first match.
    pub fn dropdown_text_changed(&mut self, field: FormField) {
        let sel = {
            let value = self.dropdown_value(field);
            let text_empty = self.dropdown_ref(field).is_none_or(|d| d.text.text.trim().is_empty());
            let filtered = self.dropdown_filtered(field);
            if text_empty { filtered.iter().position(|o| Some(&o.value) == value.as_ref()).unwrap_or(0) } else { 0 }
        };
        if let Some(dd) = self.dropdown_mut(field) {
            dd.sel = sel;
        }
    }

    /// `pick(option)`.
    pub fn pick_option(&mut self, field: FormField, index: usize) {
        let filtered = self.dropdown_filtered(field);
        let Some(opt) = filtered.get(index).cloned() else { return };
        match (field, opt.value) {
            (FormField::Duration, DdValue::Ms(ms)) => {
                let f = &mut self.focus_form;
                if !crate::forms::DURATIONS.iter().any(|d| d.1 == ms) {
                    f.custom_duration = Some((opt.label.clone(), ms));
                }
                f.duration_ms = ms;
            }
            (FormField::Mode, DdValue::Mode(m)) => {
                self.focus_form.mode = m;
                self.focus_form.speedrun = false;
            }
            (FormField::Mode, DdValue::Speedrun) => self.focus_form.speedrun = true,
            (FormField::Icon, DdValue::Icon(i)) => self.category_form.icon = i,
            _ => {}
        }
        if let Some(dd) = self.dropdown_mut(field) {
            dd.close();
        }
        self.focus_req = Some(dd_key(field));
    }

    /// `Dropdown`'s `onKeyDown`. Returns whether the key was consumed.
    pub fn on_dropdown_key(&mut self, field: FormField, ev: &KeyEvent) -> bool {
        let Some(open) = self.dropdown_ref(field).map(|d| d.open) else { return false };
        let ctrl = ev.mods.cmd || ev.mods.ctrl || ev.mods.logo;
        if !open {
            let space = matches!(&ev.key, Key::Text(t) if t == " ");
            if matches!(ev.key, Key::Down | Key::Enter) || space {
                if ctrl {
                    return false;
                }
                self.open_dropdown(field);
                return true;
            }
            // Typing into the Duration field opens it with what was typed.
            if let (FormField::Duration, Key::Text(t)) = (field, &ev.key)
                && !ctrl
                && !t.trim().is_empty()
            {
                self.open_dropdown(field);
                if let Some(dd) = self.dropdown_mut(field) {
                    dd.text = TextEdit::new(t.clone());
                    dd.text.focused = true;
                    let n = dd.text.text.len();
                    dd.text.set_caret(n);
                }
                self.dropdown_text_changed(field);
                return true;
            }
            return false;
        }
        match ev.key {
            Key::Escape => {
                if let Some(dd) = self.dropdown_mut(field) {
                    dd.close();
                }
                self.focus_req = Some(dd_key(field));
                true
            }
            Key::Down | Key::Up => {
                let n = self.dropdown_filtered(field).len();
                if n > 0 {
                    let step = if ev.key == Key::Down { 1 } else { -1 };
                    if let Some(dd) = self.dropdown_mut(field) {
                        dd.sel = (dd.sel.min(n - 1) as i64 + step).rem_euclid(n as i64) as usize;
                        self.scroll_req = Some(format!("dd-opt-{}", dd.sel));
                    }
                }
                true
            }
            Key::Enter if !ctrl => {
                let sel = self.dropdown_ref(field).map_or(0, |d| d.sel);
                self.pick_option(field, sel);
                true
            }
            Key::Tab => {
                if let Some(dd) = self.dropdown_mut(field) {
                    dd.close();
                }
                false
            }
            _ => false,
        }
    }

    fn close_pickers_except(&mut self, keep: Option<FormField>) {
        for f in [FormField::Duration, FormField::Mode, FormField::Icon] {
            if Some(f) != keep
                && let Some(dd) = self.dropdown_mut(f)
            {
                dd.close();
            }
        }
        if keep != Some(FormField::Picker) {
            self.picker_mut().open = false;
        }
    }

    /// A form control took focus: the others close their lists (`onBlur`).
    pub fn field_focused(&mut self, field: FormField) {
        match self.view() {
            ViewId::FocusStart | ViewId::FocusEdit => self.focus_form.focused = Some(field),
            ViewId::FocusCategory => self.category_form.focused = Some(field),
            _ => {}
        }
        self.close_pickers_except(Some(field));
        if field == FormField::Picker {
            self.picker_mut().open = true;
        }
    }

    /// The picker's suggestions for its current text.
    pub fn picker_suggestions(&self) -> Vec<crate::forms::Suggestion> {
        let Some(state) = self.focus_state() else { return Vec::new() };
        match self.view() {
            ViewId::FocusCategory => {
                let f = &self.category_form;
                suggestions(&f.picker.text.text, &f.items, &[], &self.choices, false)
            }
            _ => {
                let f = &self.focus_form;
                suggestions(&f.picker.text.text, &f.items, &state.categories, &self.choices, true)
            }
        }
    }

    /// Adds a suggestion as a token (`add`).
    pub fn picker_add(&mut self, index: usize) {
        let Some(s) = self.picker_suggestions().into_iter().nth(index) else { return };
        self.items_mut().push(s.item);
        let p = self.picker_mut();
        p.text = TextEdit::new("");
        p.text.focused = true;
        p.sel = 0;
    }

    /// Removes a token by index (the ✕ button).
    pub fn picker_remove(&mut self, index: usize) {
        let items = self.items_mut();
        if index < items.len() {
            items.remove(index);
        }
    }

    /// The picker text changed: open the list and select the first row.
    pub fn picker_text_changed(&mut self) {
        let p = self.picker_mut();
        p.open = true;
        p.sel = 0;
    }

    /// `ItemPicker`'s `onKeyDown`.
    pub fn on_picker_key(&mut self, ev: &KeyEvent) -> bool {
        let ctrl = ev.mods.cmd || ev.mods.ctrl || ev.mods.logo;
        let sugg = self.picker_suggestions();
        let (open, text_empty, sel) = {
            let p = self.picker_mut();
            (p.open, p.text.text.is_empty(), p.sel)
        };
        let n = sugg.len();
        let index = if n == 0 { None } else { Some(sel.min(n - 1)) };
        match ev.key {
            Key::Escape if open => {
                self.picker_mut().open = false;
                true
            }
            Key::Down | Key::Up if n > 0 => {
                let step = if ev.key == Key::Down { 1 } else { -1 };
                let next = ((index.unwrap_or(0) as i64 + step).rem_euclid(n as i64)) as usize;
                let p = self.picker_mut();
                p.open = true;
                p.sel = next;
                self.scroll_req = Some(format!("pk-{next}"));
                true
            }
            Key::Enter if !ctrl && open && index.is_some() => {
                self.picker_add(index.unwrap_or(0));
                true
            }
            Key::Backspace if text_empty => {
                let items = self.items_mut();
                if items.is_empty() {
                    return false;
                }
                items.pop();
                true
            }
            _ => false,
        }
    }

    /// The goal textarea (`FocusFormView`): Enter moves on to the next input, Shift+Enter adds a line.
    pub fn on_goal_key(&mut self, ev: &KeyEvent) -> bool {
        let m = ev.mods;
        if ev.key == Key::Enter && !m.shift && !m.cmd && !m.ctrl {
            self.focus_req = Some(dd_key(FormField::Duration));
            return true;
        }
        false
    }

    /// Takes the key of an element to scroll into view.
    pub fn take_scroll_request(&mut self) -> Option<String> {
        self.scroll_req.take()
    }

    /// Takes the key of an element to focus.
    pub fn take_focus_request(&mut self) -> Option<String> {
        self.focus_req.take()
    }
}

/// A dropdown value: duration, mode or icon.
#[derive(Clone, Debug, PartialEq)]
pub enum DdValue {
    Ms(Option<i64>),
    Mode(focus_engine::Mode),
    Speedrun,
    Icon(String),
}

/// The key of the closed dropdown control.
pub fn dd_key(field: FormField) -> String {
    format!("dd-{field:?}").to_lowercase()
}

/// The key of the open dropdown's input.
pub fn dd_input_key(field: FormField) -> String {
    format!("dd-input-{field:?}").to_lowercase()
}
