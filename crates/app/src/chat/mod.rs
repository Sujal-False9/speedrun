//! Ask AI owns its conversation state and uses workers for all provider and disk operations.

mod antigravity;
mod hex;
mod openai;
mod view;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use rune::{AppHandle, AppSpec, TextEdit, Tx, WindowHandle, WindowOptions, WindowSpec};
use serde::{Deserialize, Serialize};

const NO_CONSOLE: u32 = 0x0800_0000;
const HISTORY_FILE: &str = "ask-ai-history.json";
const COMPOSER: &str = "chat-composer";
const CONVERSATION: &str = "chat-conversation";
const MAX_REPLY: usize = 1024 * 1024;
const MAX_PROMPT: usize = 64 * 1024;

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
enum Provider {
    #[default]
    ChatGpt,
    Antigravity,
}

impl Provider {
    fn name(self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT",
            Self::Antigravity => "Antigravity",
        }
    }
    fn sign_in_label(self) -> &'static str {
        match self {
            Self::ChatGpt => "Continue with ChatGPT",
            Self::Antigravity => "Continue with Google",
        }
    }
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
enum Role {
    User,
    Assistant,
}

#[derive(Clone, Deserialize, Serialize)]
struct Message {
    role: Role,
    text: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct Thread {
    id: u64,
    provider: Provider,
    #[serde(default)]
    account: Option<String>,
    #[serde(default)]
    session: Option<String>,
    #[serde(default)]
    messages: Vec<Message>,
    #[serde(default)]
    draft: String,
}

impl Thread {
    fn title(&self) -> String {
        self.messages.first().map_or_else(
            || "New thread".into(),
            |m| {
                m.text
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(62)
                    .collect()
            },
        )
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct History {
    threads: Vec<Thread>,
    selected: usize,
}

impl History {
    fn new_thread(&mut self, provider: Provider) {
        let id = self
            .threads
            .iter()
            .map(|t| t.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.selected = self.threads.len();
        self.threads.push(Thread {
            id,
            provider,
            account: None,
            session: None,
            messages: Vec::new(),
            draft: String::new(),
        });
    }
    fn selected(&self) -> Option<&Thread> {
        self.threads.get(self.selected)
    }
    fn selected_mut(&mut self) -> Option<&mut Thread> {
        self.threads.get_mut(self.selected)
    }
}

struct Turn {
    prompt: String,
    reply: String,
    stop: Arc<AtomicBool>,
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Dictation {
    #[default]
    Idle,
    Starting,
    Recording,
    Transcribing,
    Cancelling,
}

#[derive(Default)]
struct State {
    provider_menu: bool,
    app: Option<AppHandle<Self>>,
    history: History,
    ready: bool,
    composer: TextEdit,
    turn: Option<Turn>,
    auth: Option<Arc<AtomicBool>>,
    chatgpt_account: Option<String>,
    antigravity_connected: bool,
    error: Option<String>,
    storage_error: Option<String>,
    dictation: Dictation,
    ignore_dictation: Option<Arc<AtomicBool>>,
}

static WINDOW: Mutex<Option<WindowHandle>> = Mutex::new(None);
static CHATGPT_CONNECTION: Mutex<()> = Mutex::new(());

enum Disk {
    Load(AppHandle<State>),
    Save(History, AppHandle<State>),
}

fn disk() -> &'static mpsc::Sender<Disk> {
    static WRITER: OnceLock<mpsc::Sender<Disk>> = OnceLock::new();
    WRITER.get_or_init(|| {
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(task) = receive.recv() {
                match task {
                    Disk::Load(app) => {
                        let history = app_core::store::load_data_json::<History>(HISTORY_FILE);
                        let account = openai::account();
                        app.update(move |state, tx| {
                            match history {
                                Ok(history) => state.restore(history.unwrap_or_default()),
                                Err(_) => state.storage_error = Some("Rune couldn’t load chat history. Check its data folder and reopen Ask AI.".into()),
                            }
                            match account {
                                Ok(account) => state.chatgpt_account = account,
                                Err(error) => state.error = Some(error),
                            }
                            tx.scroll_to_bottom_instant(CONVERSATION);
                            tx.focus(COMPOSER, false);
                        });
                    }
                    Disk::Save(history, app) => {
                        let failed = app_core::store::save_data_json(HISTORY_FILE, &history).is_err();
                        app.update(move |state, _| state.storage_error = failed
                            .then(|| "Rune couldn’t save chat history. Check available storage.".into()));
                    }
                }
            }
        });
        send
    })
}

impl State {
    fn load(handle: AppHandle<Self>) -> Self {
        let _ = disk().send(Disk::Load(handle.clone()));
        Self {
            app: Some(handle),
            ..Self::default()
        }
    }

    fn shutdown(&mut self) {
        self.stop();
        self.cancel_dictation();
        self.snapshot();
    }

    fn restore(&mut self, mut history: History) {
        if history.threads.is_empty() {
            history.new_thread(Provider::ChatGpt);
        }
        history.selected = history.selected.min(history.threads.len() - 1);
        self.history = history;
        self.ready = true;
        self.restore_draft();
    }

    fn restore_draft(&mut self) {
        self.composer = TextEdit::new(
            self.history
                .selected()
                .map_or_else(String::new, |t| t.draft.clone()),
        );
        self.composer.focus = self.composer.text.len();
        self.composer.anchor = self.composer.focus;
    }

    fn snapshot(&mut self) {
        if !self.ready {
            return;
        }
        if let Some(thread) = self.history.selected_mut() {
            thread.draft.clone_from(&self.composer.text);
        }
        if let Some(app) = &self.app {
            let _ = disk().send(Disk::Save(self.history.clone(), app.clone()));
        }
    }

    fn provider(&self) -> Provider {
        self.history
            .selected()
            .map_or(Provider::ChatGpt, |t| t.provider)
    }
    fn idle(&self) -> bool {
        self.ready
            && self.turn.is_none()
            && self.auth.is_none()
            && self.dictation == Dictation::Idle
    }

    fn select(&mut self, index: usize, tx: &mut Tx) {
        if !self.idle() || index >= self.history.threads.len() || index == self.history.selected {
            return;
        }
        self.snapshot();
        self.history.selected = index;
        self.restore_draft();
        self.error = None;
        self.snapshot();
        tx.scroll_to_bottom_instant(CONVERSATION);
        tx.focus(COMPOSER, false);
    }

    fn new_thread(&mut self, provider: Provider, tx: &mut Tx) {
        if !self.idle() {
            return;
        }
        self.snapshot();
        self.history.new_thread(provider);
        self.restore_draft();
        self.error = None;
        self.snapshot();
        tx.focus(COMPOSER, false);
    }

    fn connect(&mut self) {
        if !self.idle() {
            return;
        }
        let Some(app) = self.app.clone() else {
            return;
        };
        let provider = self.provider();
        self.provider_menu = false;
        self.error = None;
        let stop = Arc::new(AtomicBool::new(false));
        self.auth = Some(stop.clone());
        std::thread::spawn(move || {
            let result = match provider {
                Provider::ChatGpt => {
                    let _guard = CHATGPT_CONNECTION.lock().unwrap_or_else(|e| e.into_inner());
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    openai::sign_in(&stop).map(Some)
                }
                Provider::Antigravity => antigravity::sign_in(&stop).map(|()| None),
            };
            let account = (provider == Provider::ChatGpt)
                .then(|| openai::account().ok().flatten());
            app.update(move |state, tx| {
                state.auth = None;
                if let Some(account) = account {
                    state.chatgpt_account = account;
                }
                match result {
                    Ok(Some(account)) => state.chatgpt_account = Some(account),
                    Ok(None) => state.antigravity_connected = true,
                    Err(error) => state.error = Some(error),
                }
                tx.focus(COMPOSER, false);
            });
        });
    }

    fn send(&mut self, tx: &mut Tx) {
        if !self.idle() || self.composer.text.trim().is_empty() {
            return;
        }
        let Some(app) = self.app.clone() else {
            return;
        };
        let Some(thread) = self.history.selected_mut() else {
            return;
        };
        if self.composer.text.len() > MAX_PROMPT {
            self.error = Some("This message is too long. Shorten the draft and retry.".into());
            return;
        }
        if thread.provider == Provider::ChatGpt {
            let Some(account) = self.chatgpt_account.as_ref() else {
                self.error = Some("Continue with ChatGPT before sending.".into());
                return;
            };
            if thread
                .account
                .as_ref()
                .is_some_and(|saved| saved != account)
            {
                self.error = Some("This thread belongs to a different ChatGPT account.".into());
                return;
            }
            thread.account = Some(account.clone());
        }
        let thread = thread.clone();
        let prompt = self.composer.text.clone();
        self.provider_menu = false;
        let stop = Arc::new(AtomicBool::new(false));
        self.turn = Some(Turn {
            prompt: prompt.clone(),
            reply: String::new(),
            stop: stop.clone(),
        });
        self.error = None;
        self.snapshot();
        tx.scroll_to_bottom_instant(CONVERSATION);
        std::thread::spawn(move || {
            let stop_stream = stop.clone();
            let mut append = |delta: &str| {
                if stop_stream.load(Ordering::Relaxed) {
                    return;
                }
                let delta = delta.to_owned();
                app.update(move |state, _| {
                    if let Some(turn) = &mut state.turn && !turn.stop.load(Ordering::Relaxed) {
                        if turn.reply.len() + delta.len() > MAX_REPLY {
                            turn.stop.store(true, Ordering::Relaxed);
                            state.error = Some("The reply exceeded Rune’s display limit. Ask for a shorter answer.".into());
                        } else {
                            turn.reply.push_str(&delta);
                        }
                    }
                });
            };
            let result = match thread.provider {
                Provider::ChatGpt => {
                    let _guard = CHATGPT_CONNECTION.lock().unwrap_or_else(|e| e.into_inner());
                    if stop.load(Ordering::Relaxed) {
                        Ok(())
                    } else {
                        let mut context = thread.messages;
                        context.push(Message {
                            role: Role::User,
                            text: prompt,
                        });
                        openai::respond(
                            thread.account.as_deref().unwrap_or_default(),
                            &context,
                            &stop,
                            &mut append,
                        )
                    }
                }
                Provider::Antigravity => antigravity::respond(
                    thread.session,
                    &prompt,
                    &stop,
                    |session| {
                        app.update(move |state, _| {
                            if let Some(current) = state.history.selected_mut()
                                && current.id == thread.id
                            {
                                current.session = Some(session);
                                state.antigravity_connected = true;
                                state.snapshot();
                            }
                        });
                    },
                    &mut append,
                ),
            };
            app.update(move |state, tx| {
                state.finish(result);
                tx.scroll_to_bottom_instant(CONVERSATION);
                tx.focus(COMPOSER, false);
            });
        });
    }

    fn finish(&mut self, result: Result<(), String>) {
        let Some(turn) = self.turn.take() else {
            return;
        };
        if turn.stop.load(Ordering::Relaxed) {
            if self.error.is_none() {
                self.error = Some("Reply stopped. Your draft is ready to edit or resend.".into());
            }
        } else if let Err(error) = result {
            self.error = Some(error);
        } else if turn.reply.trim().is_empty() {
            self.error = Some("The provider returned an empty reply. Retry when ready.".into());
        } else if let Some(thread) = self.history.selected_mut() {
            thread.messages.push(Message {
                role: Role::User,
                text: turn.prompt,
            });
            thread.messages.push(Message {
                role: Role::Assistant,
                text: turn.reply,
            });
            self.composer = TextEdit::new("");
        }
        self.snapshot();
    }

    fn stop(&mut self) {
        if let Some(turn) = &self.turn {
            turn.stop.store(true, Ordering::Relaxed);
        }
        if let Some(auth) = &self.auth {
            auth.store(true, Ordering::Relaxed);
        }
    }

    fn dictate(&mut self) {
        let Some(app) = self.app.clone() else {
            return;
        };
        match self.dictation {
            Dictation::Idle if self.idle() => {
                self.provider_menu = false;
                self.dictation = Dictation::Starting;
                self.error = None;
                let discard = Arc::new(AtomicBool::new(false));
                self.ignore_dictation = Some(discard.clone());
                std::thread::spawn(move || {
                    let result = hex::start(&discard);
                    app.update(move |state, _| {
                        if !discard.load(Ordering::Relaxed) {
                            match result {
                                Ok(()) => state.dictation = Dictation::Recording,
                                Err(error) => {
                                    state.dictation = Dictation::Idle;
                                    state.ignore_dictation = None;
                                    state.error = Some(error);
                                }
                            }
                        }
                    });
                });
            }
            Dictation::Recording => {
                let Some(token) = self.ignore_dictation.clone() else {
                    return;
                };
                self.dictation = Dictation::Transcribing;
                std::thread::spawn(move || {
                    let result = hex::stop(&token);
                    app.update(move |state, tx| {
                        if !token.load(Ordering::Relaxed) {
                            match result {
                                Ok(transcript) => state.insert_transcript(&transcript),
                                Err(error) => state.error = Some(error),
                            }
                        }
                        state.dictation = Dictation::Idle;
                        state.ignore_dictation = None;
                        state.snapshot();
                        tx.focus(COMPOSER, false);
                    });
                });
            }
            _ => {}
        }
    }

    fn insert_transcript(&mut self, transcript: &str) {
        let transcript = transcript.trim();
        if transcript.is_empty() {
            return;
        }
        let (start, end) = self.composer.range();
        let needs_gap = |left: Option<char>, right: Option<char>| {
            left.is_some_and(char::is_alphanumeric) && right.is_some_and(char::is_alphanumeric)
        };
        let before = needs_gap(
            self.composer.text[..start].chars().next_back(),
            transcript.chars().next(),
        );
        let after = needs_gap(
            transcript.chars().next_back(),
            self.composer.text[end..].chars().next(),
        );
        self.composer.insert(&format!(
            "{}{transcript}{}",
            if before { " " } else { "" },
            if after { " " } else { "" },
        ));
    }

    fn cancel_dictation(&mut self) {
        let Some(token) = self.ignore_dictation.clone() else {
            return;
        };
        token.store(true, Ordering::Relaxed);
        if matches!(self.dictation, Dictation::Starting | Dictation::Recording) {
            self.dictation = Dictation::Cancelling;
            if let Some(app) = self.app.clone() {
                std::thread::spawn(move || {
                    hex::cancel(&token);
                    app.update(|state, tx| {
                        state.dictation = Dictation::Idle;
                        state.ignore_dictation = None;
                        tx.focus(COMPOSER, false);
                    });
                });
            }
        } else if self.dictation != Dictation::Idle {
            self.dictation = Dictation::Cancelling;
        }
    }
}

pub(crate) fn open() {
    let mut window = WINDOW.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(existing) = window.as_ref() {
        existing.show();
        existing.focus();
        return;
    }
    let spec = WindowSpec::new("ask-ai", spec())
        .options(WindowOptions {
            min_size: Some((580.0, 400.0)),
            ..Default::default()
        })
        .map_app(move |app| {
            let handle = app.handle();
            app.init(move || State::load(handle)).on_close(|state, _| {
                state.shutdown();
                *WINDOW.lock().unwrap_or_else(|e| e.into_inner()) = None;
            })
        });
    let opened = rune::open_window(spec);
    opened.focus();
    *window = Some(opened);
}

pub(crate) fn close_for_quit() {
    if let Some(window) = WINDOW.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        window.close();
    }
}

fn spec() -> AppSpec<State> {
    AppSpec {
        fonts: launcher::FONTS,
        families: launcher::FAMILIES,
        ..AppSpec::new("Ask AI", (860.0, 630.0), State::default, view::draw)
    }
}

#[cfg(debug_assertions)]
pub(crate) fn preview() {
    if std::env::args().nth(2).as_deref() == Some("--live") {
        if !rune::single_instance("dev.raycast-rune.ask-ai-preview") {
            return;
        }
        let app = rune::App::new(spec());
        let handle = app.handle();
        return app
            .init(move || State::load(handle))
            .args(Vec::<String>::new())
            .on_close(|state, _| state.shutdown())
            .run();
    }
    rune::App::new(spec()).init(|| {
        let mut state = State::default();
        let mut history = History::default();
        history.new_thread(Provider::ChatGpt);
        history.new_thread(Provider::Antigravity);
        if let Some(thread) = history.selected_mut() {
            thread.messages = vec![
                Message { role: Role::User, text: "How can I make a weekly review easier to stick with?".into() },
                Message { role: Role::Assistant, text: "Give it a fixed 15-minute slot. Clear your inbox, check what’s due next week, then pick three priorities. Keep the checklist short enough to repeat on a busy day.".into() },
            ];
            thread.draft = "Help me write that checklist.".into();
        }
        state.restore(history);
        state.chatgpt_account = Some("preview".into());
        state.antigravity_connected = true;
        state
    }).args(std::env::args().skip(2).collect::<Vec<_>>()).run();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        let mut state = State::default();
        state.restore(History::default());
        state
    }

    #[test]
    fn a_failed_or_cancelled_reply_restores_the_draft() {
        let mut state = state();
        for cancelled in [false, true] {
            state.composer = TextEdit::new("Draft");
            state.turn = Some(Turn {
                prompt: "Draft".into(),
                reply: "Partial".into(),
                stop: Arc::new(AtomicBool::new(cancelled)),
            });
            state.finish(Err("Disconnected".into()));
            let thread = state.history.selected().unwrap();
            assert!(thread.messages.is_empty());
            assert_eq!(thread.draft, "Draft");
        }
    }

    #[test]
    fn completed_turns_and_provider_bound_threads_survive_reload() {
        let mut state = state();
        state.turn = Some(Turn {
            prompt: "Hello".into(),
            reply: "Hi".into(),
            stop: Arc::new(AtomicBool::new(false)),
        });
        state.finish(Ok(()));
        state.history.new_thread(Provider::Antigravity);
        state.history.selected_mut().unwrap().session = Some("acp-session".into());
        let disk = serde_json::to_string(&state.history).unwrap();
        let restored: History = serde_json::from_str(&disk).unwrap();
        assert!(
            restored.threads[0].provider == Provider::ChatGpt
                && restored.threads[0].messages.len() == 2
        );
        assert!(restored.threads[1].provider == Provider::Antigravity);
        assert_eq!(restored.threads[1].session.as_deref(), Some("acp-session"));
    }

    #[test]
    fn dictation_inserts_at_the_cursor_without_sending() {
        let mut state = state();
        state.composer = TextEdit::new("Before after");
        state.composer.anchor = 7;
        state.composer.focus = 7;
        state.insert_transcript("dictated");
        state.insert_transcript("  ");
        assert_eq!(state.composer.text, "Before dictated after");
        assert!(state.turn.is_none());
    }

    #[test]
    fn dictation_replaces_the_selection_and_respects_punctuation() {
        let mut state = state();
        state.composer = TextEdit::new("Ask again?");
        state.composer.anchor = 9;
        state.composer.focus = 4;
        state.insert_transcript("  Hex  ");
        assert_eq!(state.composer.text, "Ask Hex?");
    }
}
