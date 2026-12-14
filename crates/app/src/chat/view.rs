//! The native Ask AI window.

use launcher::Pal;
use rune::tok::TextStyle;
use rune::{
    Align, Color, Cx, El, Icon, Key, ScrollSpec, Side, Tx, auto_grow, col, el, icon, row, text,
    text_input,
};

use super::{COMPOSER, CONVERSATION, Dictation, Provider, Role, State};

static CHEVRON: Icon = Icon::svg("AskAiChevron", include_str!("chevron-down.svg"));
static SEND: Icon = Icon::svg("AskAiSend", include_str!("corner-down-right.svg"));

fn rgb(value: u32) -> Color {
    let c = app_core::tokens::Rgba::hex(value);
    Color {
        r: rune::color::srgb_decode(c.r),
        g: rune::color::srgb_decode(c.g),
        b: rune::color::srgb_decode(c.b),
        a: c.a,
    }
}

fn style(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
        .variations("'opsz' 14")
        .lh(size + 6.0)
}

fn label(value: impl Into<String>, size: f32, weight: f32, color: Color) -> El {
    text(value).font(style(size, weight)).color(color)
}

fn button(
    key: &'static str,
    value: &'static str,
    palette: &Pal,
    selected: bool,
    enabled: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(value)
        .h(32.0)
        .px(12.0)
        .center_y()
        .radius(4.0)
        .fill(if selected { palette.sel } else { palette.panel })
        .hover_fill(palette.sel)
        .border(1.0, palette.border)
        .focusable(true)
        .disabled(!enabled)
        .on_press_tx(press)
        .child(label(
            value,
            13.0,
            540.0,
            if enabled {
                palette.text
            } else {
                palette.text_3
            },
        ))
}

fn spacer() -> El {
    el().grow(1.0).min_w(0.0)
}

fn sidebar(state: &State, p: &Pal) -> El {
    let mut threads = col().gap(4.0).w_full();
    for (index, thread) in state.history.threads.iter().enumerate().rev() {
        let title = thread.title();
        let selected = state.history.selected == index;
        threads = threads.child(
            col()
                .key(format!("chat-thread-{}", thread.id))
                .role("button")
                .label(format!("{title}, {}", thread.provider.name()))
                .w_full()
                .px(8.0)
                .py(8.0)
                .gap(2.0)
                .radius(4.0)
                .fill(if selected { p.sel } else { Color::TRANSPARENT })
                .hover_fill(p.sel)
                .focusable(true)
                .disabled(!state.idle())
                .on_press_tx(move |s: &mut State, tx| s.select(index, tx))
                .child(
                    label(title, 13.0, 400.0, p.text)
                        .font(style(13.0, 400.0).lh(18.0))
                        .truncate(),
                )
                .child(
                    label(thread.provider.name(), 11.0, 400.0, p.text_2)
                        .font(style(11.0, 400.0).lh(16.0)),
                ),
        );
    }
    col()
        .key("chat-sidebar")
        .w(192.0)
        .h_full()
        .padding(12.0)
        .gap(12.0)
        .fill(p.footer)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.sep)
        .child(button(
            "chat-new",
            "New thread",
            p,
            false,
            state.idle(),
            |s, tx| s.new_thread(s.provider(), tx),
        ))
        .child(label("Threads", 11.0, 600.0, p.text_2).px(8.0))
        .child(
            col()
                .key("chat-thread-list")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(threads),
        )
}

fn message(value: &str, from_user: bool, p: &Pal) -> El {
    let content = label(value.to_owned(), 14.0, 400.0, p.text)
        .wrap()
        .selectable(true);
    if from_user {
        row().w_full().child(spacer().min_w(24.0)).child(
            col()
                .shrink()
                .min_w(0.0)
                .min_h(65.0)
                .px(12.0)
                .py(8.0)
                .gap(4.0)
                .radius(4.0)
                .fill(if p.dark { rgb(0x222222) } else { p.card })
                .child(label("You", 11.0, 600.0, p.text_2).font(style(11.0, 600.0).lh(16.0)))
                .child(content),
        )
    } else {
        col().w_full().padding(12.0).child(content.w_full())
    }
}

fn conversation(state: &State, p: &Pal) -> El {
    let mut column = col().w_full().px(12.0).py(16.0).gap(12.0);
    if let Some(thread) = state.history.selected() {
        if thread.messages.is_empty() && state.turn.is_none() {
            column = column.child(
                label("Start a conversation", 18.0, 600.0, p.text)
                    .px(12.0)
                    .pt(20.0),
            );
        }
        for item in &thread.messages {
            column = column.child(message(&item.text, item.role == Role::User, p));
        }
        if let Some(turn) = &state.turn {
            column = column.child(message(&turn.prompt, true, p)).child(message(
                if turn.reply.is_empty() {
                    "Waiting for a reply…"
                } else {
                    &turn.reply
                },
                false,
                p,
            ));
        }
    }
    col()
        .key(CONVERSATION)
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec { stick_bottom: true })
        .child(column)
}

fn provider_menu(state: &State, p: &Pal) -> El {
    let mut menu = col()
        .key("chat-provider-menu")
        .anchored_fit("chat-provider", Side::Bottom, Align::End, 4.0)
        .anchored_in("chat-window")
        .w(156.0)
        .padding(4.0)
        .gap(4.0)
        .radius(4.0)
        .fill(p.panel)
        .border(1.0, p.border);
    for (key, provider) in [
        ("chat-provider-chatgpt", Provider::ChatGpt),
        ("chat-provider-antigravity", Provider::Antigravity),
    ] {
        menu = menu.child(
            button(
                key,
                provider.name(),
                p,
                provider == state.provider(),
                state.idle(),
                move |s, tx| {
                    s.provider_menu = false;
                    if provider != s.provider() {
                        s.new_thread(provider, tx);
                    } else {
                        tx.focus("chat-provider", true);
                    }
                },
            )
            .w_full(),
        );
    }
    menu
}

pub(super) fn draw(state: &State, cx: &mut Cx<State>) -> El {
    let p = Pal::new(cx.system_dark());
    let provider = state.provider();
    let header = row()
        .w_full()
        .min_h(56.0)
        .px(16.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.sep)
        .child(
            label(
                state
                    .history
                    .selected()
                    .map_or_else(|| "Ask AI".into(), |t| t.title()),
                15.0,
                500.0,
                p.text,
            )
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
        )
        .child(
            row()
                .key("chat-provider")
                .role("button")
                .label(format!("Provider: {}", provider.name()))
                .h(32.0)
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(4.0)
                .fill(if p.dark { rgb(0x202020) } else { p.panel })
                .border(1.0, p.border)
                .border_layout()
                .hover_fill(p.sel)
                .focusable(true)
                .disabled(!state.idle())
                .on_press_tx(|s: &mut State, tx| {
                    s.provider_menu = !s.provider_menu;
                    if s.provider_menu {
                        tx.focus("chat-provider-chatgpt", true);
                    }
                })
                .child(label(provider.name(), 13.0, 400.0, p.text))
                .child(icon(&CHEVRON, 14.0).size(14.0, 15.8684).color(p.text)),
        );

    let mut bottom = col()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.sep)
        .fill(p.bg);
    let status = match state.dictation {
        Dictation::Starting => Some("Starting Hex…"),
        Dictation::Recording => Some("Recording with Hex…"),
        Dictation::Transcribing => Some("Transcribing…"),
        Dictation::Cancelling => Some("Cancelling dictation…"),
        Dictation::Idle => None,
    };
    if let Some(error) = state.storage_error.as_ref().or(state.error.as_ref()) {
        bottom = bottom.child(label(error.clone(), 13.0, 530.0, p.red).wrap());
    }
    if !state.ready && state.storage_error.is_none() {
        bottom = bottom.child(label("Loading chat history…", 13.0, 500.0, p.text_2));
    } else if state.auth.is_some() {
        bottom = bottom.child(label(
            "Finish signing in in your browser.",
            13.0,
            500.0,
            p.text_2,
        ));
    } else if state.ready
        && match provider {
            Provider::ChatGpt => state.chatgpt_account.is_none() || state.error.is_some(),
            Provider::Antigravity => {
                state.error.as_deref() == Some(super::antigravity::SIGN_IN_REQUIRED)
                    || (!state.antigravity_connected
                        && state
                            .history
                            .selected()
                            .is_none_or(|thread| thread.session.is_none()))
            }
        }
    {
        bottom = bottom.child(button(
            "chat-sign-in",
            provider.sign_in_label(),
            &p,
            false,
            state.idle(),
            |s, _| s.connect(),
        ));
    }
    let input = text_input(&state.composer, style(14.0, 425.0))
        .key(COMPOSER)
        .label("Message")
        .w_full()
        .px(12.0)
        .py(8.0)
        .color(p.text)
        .placeholder("Type a message…", p.placeholder)
        .caret(p.text, p.accent.alpha(0.45))
        .disabled(!state.ready || state.turn.is_some())
        .on_edit(|s: &mut State| &mut s.composer)
        .on_submit(|s: &mut State, tx| s.send(tx));
    let send = if let Some(turn) = &state.turn {
        let stopping = turn.stop.load(std::sync::atomic::Ordering::Relaxed);
        button(
            "chat-stop",
            if stopping { "Stopping…" } else { "Stop" },
            &p,
            true,
            !stopping,
            |s, _| s.stop(),
        )
    } else if state.auth.is_some() {
        button(
            "chat-stop-auth",
            "Cancel sign-in",
            &p,
            false,
            true,
            |s, _| s.stop(),
        )
    } else {
        let enabled = state.idle() && !state.composer.text.trim().is_empty();
        row()
            .key("chat-send")
            .role("button")
            .label("Send message")
            .help("Enter to send, Shift+Enter for a new line")
            .size(44.0, 44.0)
            .center()
            .radius(4.0)
            .fill(rgb(0xd9d9d9).alpha(if enabled { 1.0 } else { 0.35 }))
            .hover_fill(rgb(0xebebeb))
            .focusable(true)
            .disabled(!enabled)
            .on_press_tx(|s: &mut State, tx| s.send(tx))
            .child(icon(&SEND, 16.0).color(rgb(0x101113)))
    };
    if let Some(status) = status {
        let mut recording = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(label(status, 12.0, 500.0, p.text_2))
            .child(spacer());
        if state.dictation == Dictation::Recording {
            recording = recording.child(button(
                "chat-stop-mic",
                "Transcribe",
                &p,
                true,
                true,
                |s, _| s.dictate(),
            ));
        }
        bottom = bottom.child(recording.child(button(
            "chat-cancel-mic",
            "Cancel",
            &p,
            false,
            state.dictation != Dictation::Cancelling,
            |s, _| s.cancel_dictation(),
        )));
    }
    let mut controls = row().gap(8.0).center_y().pt(8.0).pb(8.0);
    if state.dictation == Dictation::Idle && state.turn.is_none() && state.auth.is_none() {
        controls = controls.child(button(
            "chat-mic",
            "Dictate with Hex",
            &p,
            false,
            state.idle(),
            |s, _| s.dictate(),
        ));
    }
    let composer = row()
        .key("chat-composer-frame")
        .w_full()
        .min_h(62.0)
        .pr(8.0)
        .items_start()
        .radius(4.0)
        .fill(if p.dark { rgb(0x222222) } else { p.card })
        .border(1.0, p.border)
        .border_layout()
        .clip_rounded(4.0)
        .child(auto_grow(input, 3, 6).grow(1.0).min_w(0.0))
        .child(controls.child(send));
    let mut window = row()
        .key("chat-window")
        .w_full()
        .h_full()
        .fill(p.bg)
        .on_key_preview(|s: &mut State, ev, tx| {
            if s.provider_menu && ev.key == Key::Escape {
                s.provider_menu = false;
                tx.focus("chat-provider", true);
                return true;
            }
            if ev.key == Key::Escape && s.dictation != Dictation::Idle {
                s.cancel_dictation();
                return true;
            }
            false
        })
        .child(sidebar(state, &p))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .child(header)
                .child(conversation(state, &p))
                .child(bottom.child(composer)),
        );
    if state.provider_menu {
        window = window
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .hit()
                    .on_press(|s: &mut State| s.provider_menu = false),
            )
            .child(provider_menu(state, &p));
    }
    window
}
