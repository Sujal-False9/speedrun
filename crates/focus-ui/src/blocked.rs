//! The blocked screen (`Blocked`, Overlays.tsx:13-54; focus.css:435-514).
//!
//! A full-screen, focused overlay on the display under the cursor (focus.cjs:285-305). The host
//! calls [`BlockedScreen::show`] with `Effect::ShowBlocked`'s info, wires
//! [`blocked_on_key`] as the overlay's key handler, and feeds the [`FocusUiAction::Blocked`]
//! actions to the engine (which answers with `HideBlocked`, `CloseTab` or `CloseApp`).
//!
//! Keyboard focus is kept here instead of in Rune's focus system so the `autoFocus` ring on the
//! first button shows the moment the screen opens, as Chromium's `:focus-visible` does, and
//! renders the same headless. Tab / Shift+Tab move it, Enter and Space press, Esc closes.

use app_core::tokens::focus::blocked as t;
use focus_engine::{BlockedAction, BlockedInfo, VerdictKind};
use rune::{Align, Cx, El, Key, KeyEvent, TextStyle, Tx, col, el, icon, row, text};

use crate::action::{ActionSink, FocusUiAction, Outbox};
use crate::icons;
use crate::paint::color;

/// Element keys.
pub mod keys {
    pub const SCREEN: &str = "blocked-screen";
    pub const CARD: &str = "blocked-card";
    pub const TITLE: &str = "blocked-title";
    pub const GOAL: &str = "blocked-goal";
    pub const CLOSE: &str = "blocked-close";
    pub const SNOOZE: &str = "blocked-snooze";
    pub const PAUSE: &str = "blocked-pause";
}

/// A button on the blocked screen, in tab order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockedButton {
    /// `Close Tab` (website) or `Quit App`; primary, autofocused.
    Close,
    /// `Snooze for N minutes`, only when `snoozeMinutes > 0`.
    Snooze,
    Pause,
}

impl BlockedButton {
    pub fn action(self) -> BlockedAction {
        match self {
            BlockedButton::Close => BlockedAction::Close,
            BlockedButton::Snooze => BlockedAction::Snooze,
            BlockedButton::Pause => BlockedAction::Pause,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            BlockedButton::Close => keys::CLOSE,
            BlockedButton::Snooze => keys::SNOOZE,
            BlockedButton::Pause => keys::PAUSE,
        }
    }
}

/// State of the blocked overlay.
#[derive(Debug, Default)]
pub struct BlockedScreen {
    info: Option<BlockedInfo>,
    focus: usize,
    /// `:focus-visible`: on when the screen opens (autofocus) and after keyboard moves, off after
    /// a pointer press.
    ring: bool,
    outbox: Outbox,
}

impl BlockedScreen {
    pub fn new() -> Self {
        Self::default()
    }

    /// `focus:blocked` (focus.cjs:296): show this verdict; focus goes to the first button.
    pub fn show(&mut self, info: BlockedInfo) {
        self.info = Some(info);
        self.focus = 0;
        self.ring = true;
    }

    /// The window was hidden (`Effect::HideBlocked`).
    pub fn hide(&mut self) {
        self.info = None;
    }

    pub fn info(&self) -> Option<&BlockedInfo> {
        self.info.as_ref()
    }

    pub fn set_sink(&mut self, sink: Option<ActionSink>) {
        self.outbox.set_sink(sink);
    }

    pub fn take_actions(&mut self) -> Vec<FocusUiAction> {
        self.outbox.take()
    }

    /// The buttons shown, in order.
    pub fn buttons(&self) -> Vec<BlockedButton> {
        let mut v = vec![BlockedButton::Close];
        if self.info.as_ref().is_some_and(|i| i.snooze_minutes > 0) {
            v.push(BlockedButton::Snooze);
        }
        v.push(BlockedButton::Pause);
        v
    }

    /// The focused button and whether its ring shows.
    pub fn focused(&self) -> (BlockedButton, bool) {
        let b = self.buttons();
        (b[self.focus.min(b.len() - 1)], self.ring)
    }

    pub fn label(&self, b: BlockedButton) -> String {
        match (b, &self.info) {
            (BlockedButton::Close, Some(i)) if i.kind == VerdictKind::Website => "Close Tab".into(),
            (BlockedButton::Close, _) => "Quit App".into(),
            (BlockedButton::Snooze, i) => {
                let n = i.as_ref().map_or(0, |i| i.snooze_minutes);
                format!("Snooze for {n} minute{}", if n == 1 { "" } else { "s" })
            }
            (BlockedButton::Pause, _) => "Pause Session".into(),
        }
    }

    pub fn press(&mut self, b: BlockedButton) {
        if self.info.is_some() {
            self.outbox.emit(FocusUiAction::Blocked(b.action()));
        }
    }

    fn click(&mut self, b: BlockedButton) {
        if let Some(i) = self.buttons().iter().position(|x| *x == b) {
            self.focus = i;
        }
        self.ring = false;
        self.press(b);
    }

    /// Overlays.tsx:17-23 plus the browser's button keys.
    pub fn key(&mut self, ev: &KeyEvent) -> bool {
        if self.info.is_none() {
            return false;
        }
        let n = self.buttons().len();
        match &ev.key {
            Key::Escape => self.outbox.emit(FocusUiAction::Blocked(BlockedAction::Close)),
            Key::Tab => {
                self.focus = if ev.mods.shift { (self.focus + n - 1) % n } else { (self.focus + 1) % n };
                self.ring = true;
            }
            Key::Enter => self.press(self.focused().0),
            Key::Text(s) if s == " " && !ev.mods.cmd => self.press(self.focused().0),
            _ => return false,
        }
        true
    }
}

/// A state that holds a [`BlockedScreen`] (its own window state, or a bigger one).
pub trait HasBlockedScreen: 'static {
    fn blocked_screen(&self) -> &BlockedScreen;
    fn blocked_screen_mut(&mut self) -> &mut BlockedScreen;
}

impl HasBlockedScreen for BlockedScreen {
    fn blocked_screen(&self) -> &BlockedScreen {
        self
    }
    fn blocked_screen_mut(&mut self) -> &mut BlockedScreen {
        self
    }
}

/// For `ConfiguredOverlay::on_key` / `AppSpec::on_key`.
pub fn blocked_on_key<H: HasBlockedScreen>(h: &mut H, ev: &KeyEvent, _: &mut Tx) -> bool {
    h.blocked_screen_mut().key(ev)
}

fn ui(size: f32, weight: u16) -> TextStyle {
    TextStyle::new(size, f32::from(weight)).lh(size * crate::bar::INTER_NORMAL_LH)
}

/// `.blocked-logo` is a blockified `span` holding an inline 34 px SVG: the SVG sits on the
/// baseline of a 14 px Inter line, so the box is 34 px plus Inter's descent (0.2421875 em) tall.
const LOGO_BOX_H: f32 = 34.0 + 14.0 * 0.242_187_5;

fn button<H: HasBlockedScreen>(s: &BlockedScreen, b: BlockedButton) -> El {
    let primary = b == BlockedButton::Close;
    let (fill, fg, border) = if primary {
        (t::BTN_PRIMARY_BG, t::BTN_PRIMARY_TEXT, app_core::tokens::Rgba::TRANSPARENT)
    } else {
        (t::BTN_BG, t::BTN_TEXT, t::BTN_BORDER)
    };
    let label = s.label(b);
    let mut e = row()
        .key(b.key())
        .role("button")
        .label(label.clone())
        .h(t::BTN_HEIGHT)
        .px(t::BTN_PAD_X)
        .center()
        .radius(t::BTN_RADIUS)
        .fill(color(fill))
        .border(1.0, color(border))
        .border_layout()
        .press_scale(0.97)
        .focusable(false)
        .on_press(move |h: &mut H| h.blocked_screen_mut().click(b))
        .child(text(label).font(ui(t::BTN_SIZE, t::BTN_WEIGHT)).color(color(fg)));
    if s.focused() == (b, true) {
        e = e.outline(t::FOCUS_RING_WIDTH, t::FOCUS_RING_OFFSET, color(t::FOCUS_RING));
    }
    e
}

/// The blocked screen's view: the whole display.
pub fn blocked_view<H: HasBlockedScreen>(host: &H, _: &mut Cx<H>) -> El {
    let s = host.blocked_screen();
    // The body's `rgba(10,10,10,.86)` paints on the canvas, and `.blocked-screen`'s
    // `backdrop-filter` draws that canvas again inside itself, so Chromium shows the colour twice
    // (alpha 0.98, measured on blocked-website-*.png). Nothing behind the window is blurred: a
    // page's backdrop filter can't see the desktop, and neither can Rune.
    let bg = color(t::BG);
    let Some(info) = &s.info else { return el().key(keys::SCREEN).w_full().h_full() };
    let title_style = TextStyle::new(t::TITLE_SIZE, f32::from(t::TITLE_WEIGHT)).lh(t::TITLE_SIZE * t::TITLE_LINE_HEIGHT).tracking(t::TITLE_SIZE * t::TITLE_TRACKING_EM);
    let title = col()
        .key(keys::TITLE)
        .role("heading")
        .items_center()
        .child(text(format!("{} has been blocked", info.label)).font(title_style).color(color(t::TITLE_TEXT)).align(Align::Center))
        .child(text("by Raycast Focus.").font(TextStyle { weight: f32::from(t::TITLE_MUTED_WEIGHT), ..title_style }).color(color(t::TITLE_MUTED)).align(Align::Center));
    let mut card = col()
        .key(keys::CARD)
        .items_center()
        .gap(t::CARD_GAP)
        .max_w(t::CARD_MAX_WIDTH)
        .padding(t::CARD_PAD)
        .child(col().h(LOGO_BOX_H).child(icon(&icons::RAYCAST_LOGO, 34.0).color(color(t::LOGO))))
        .child(title);
    if !info.goal.is_empty() {
        card = card.child(
            text(format!("Stay on \u{201c}{}\u{201d}.", info.goal)).key(keys::GOAL).font(ui(t::GOAL_SIZE, 400)).color(color(t::TITLE_MUTED)).align(Align::Center),
        );
    }
    let mut actions = row().gap(t::ACTIONS_GAP).mt(t::ACTIONS_MARGIN_TOP);
    for b in s.buttons() {
        actions = actions.child(button::<H>(s, b));
    }
    card = card.child(actions);
    let screen = el().w_full().h_full().center().fill(bg).child(card);
    el().key(keys::SCREEN).w_full().h_full().fill(bg).child(screen)
}
