//! The list of every view: items, sections and actions (`RootView.tsx`, `ClipboardView.tsx`,
//! `FilesView.tsx`, `NotesView.tsx`, `FocusViews.tsx`, `EmojiView.tsx`).

use app_core::calc::{calculate, format_number};
use app_core::emoji::{EMOJIS, Emoji};
use app_core::format::{count_words, one_line, time_ago_at};
use app_core::fuzzy::score;
use app_core::tokens::Rgba;
use focus_engine::{FocusCategory, FocusItem, FocusSetup, Mode, Status};
use notes_model::{clean_markdown, note_snippet, note_title, sort_notes};

use crate::data::*;
use crate::forms::BREAKS;
use crate::icons_data as ic;
use crate::model::*;
use crate::state::LauncherState;
use crate::windows::WINDOW_LAYOUTS;

const DEFAULT_SUGGESTIONS: [&str; 5] = ["dock", "notes-toggle", "notes-new", "focus-start", "focus-toggle"];

const RED: u32 = 0xff6363;
const BLUE: u32 = 0x3e8bff;
const AMBER: u32 = 0xf5b942;
const GREEN: u32 = 0x2bb57c;
const SPOTIFY_GREEN: u32 = 0x1db954;
const GREY: u32 = 0x8e8e93;
const SOUND: u32 = 0x34c77b;

fn tile(icon: &'static rune::Icon, rgb: u32) -> RowIcon {
    RowIcon::Tile(icon, Rgba::hex(rgb))
}

/// `exeOf(path)`: file name without `.exe`, lower case.
pub fn exe_of(path: &str) -> String {
    let name = path.rsplit('\\').next().unwrap_or("");
    let lower = name.to_lowercase();
    lower.strip_suffix(".exe").map(str::to_string).unwrap_or(lower)
}

/// `shortPath(p)`: `C:\Users\<name>` becomes `~`.
pub fn short_path(p: &str) -> String {
    let b = p.as_bytes();
    if b.len() > 9 && b[0].is_ascii_alphabetic() && &p[1..9].to_lowercase() == ":\\users\\" {
        let rest = &p[9..];
        let end = rest.find('\\').unwrap_or(rest.len());
        if end > 0 {
            return format!("~{}", &rest[end..]);
        }
    }
    p.to_string()
}

/// `looksLikeUrl(q)`.
pub fn looks_like_url(q: &str) -> Option<String> {
    if q.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = q.to_lowercase();
    if (lower.starts_with("https://") && q.len() > 8) || (lower.starts_with("http://") && q.len() > 7) {
        return Some(q.to_string());
    }
    let (hostport, _path) = match q.find('/') {
        Some(i) => (&q[..i], Some(&q[i..])),
        None => (q, None),
    };
    let host = match hostport.rsplit_once(':') {
        Some((h, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        Some(_) => return None,
        None => hostport,
    };
    let labels: Vec<&str> = host.split('.').collect();
    let word = |l: &str| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-');
    let tld_ok = labels.len() >= 2 && labels.last().is_some_and(|t| t.len() >= 2 && t.chars().all(|c| c.is_ascii_alphabetic()));
    (tld_ok && labels.iter().all(|l| word(l))).then(|| format!("https://{q}"))
}

/// `formatSize(bytes)`.
pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let units = ["KB", "MB", "GB", "TB"];
    let mut v = bytes as f64 / 1024.0;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    format!("{:.*} {}", if v < 10.0 { 1 } else { 0 }, v, units[i])
}

/// `Kind` in `ClipboardView.tsx`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipKind {
    Link,
    Code,
    Text,
}

impl ClipKind {
    pub fn name(self) -> &'static str {
        match self {
            ClipKind::Link => "Link",
            ClipKind::Code => "Code",
            ClipKind::Text => "Text",
        }
    }
}

/// `kindOf(text)` (`ClipboardView.tsx:10-17`).
pub fn clip_kind(text: &str) -> ClipKind {
    let t = text.trim();
    if (t.starts_with("http://") && t.len() > 7 || t.starts_with("https://") && t.len() > 8) && !t.chars().any(char::is_whitespace) {
        return ClipKind::Link;
    }
    let starts = t.starts_with(['[', '{', '<']);
    let command = ["npm ", "npx ", "git ", "cd ", "pnpm ", "yarn ", "node ", "python ", "pip "].iter().any(|p| t.starts_with(p));
    let ends = text.split('\n').any(|l| l.trim_end().ends_with([';', '{', '}']));
    if starts || command || ends { ClipKind::Code } else { ClipKind::Text }
}

impl LauncherState {
    fn track(id: &str, mut a: Action) -> Action {
        a.effects.insert(0, Effect::Track(id.to_string()));
        a
    }

    fn open_command(view: ViewId) -> Action {
        Action::new("Open Command", vec![Effect::Push(view, ViewParams::default())])
    }

    /// `command(...)` in `RootView`.
    fn command(id: &str, title: &str, subtitle: &str, icon: RowIcon, primary: Action, keywords: &[&str], more: Vec<Action>) -> Item {
        let mut actions = vec![Self::track(id, primary)];
        actions.extend(more);
        Item {
            id: id.into(),
            title: title.into(),
            subtitle: Some(subtitle.into()),
            icon: Some(icon),
            accessory: Accessory::Text("Command".into()),
            keywords: keywords.iter().map(|s| (*s).to_string()).collect(),
            custom: None,
            actions,
        }
    }

    fn system(cmd: SystemCmd, then: Vec<Effect>) -> Vec<Effect> {
        vec![Effect::Call { action: LauncherAction::System(cmd), then }]
    }

    fn session_live(&self) -> Option<&focus_engine::FocusSession> {
        self.focus.as_ref().and_then(|f| f.session.as_ref()).filter(|s| s.status != Status::Completed)
    }

    fn focus_commands(&self) -> Vec<Item> {
        let img = || RowIcon::FocusImage;
        let session = self.session_live();
        let mut v = vec![
            Self::command(
                "focus-start",
                "Start Focus Session",
                "Raycast Focus",
                img(),
                Self::open_command(ViewId::FocusStart),
                &["focus", "block", "distraction", "pomodoro", "deep work", "timer"],
                vec![],
            ),
            Self::command(
                "focus-toggle",
                "Toggle Focus Session",
                "Raycast Focus",
                img(),
                Action::new(
                    if session.is_some() { "Stop Focus Session" } else { "Start Focus Session" },
                    vec![Effect::Call { action: LauncherAction::ToggleFocus, then: vec![Effect::ToggleResult] }],
                ),
                &["focus", "start", "stop"],
                vec![],
            ),
        ];
        if let Some(s) = session {
            v.push(Self::command("focus-edit", "Edit Focus Session", "Raycast Focus", img(), Self::open_command(ViewId::FocusEdit), &["focus", "more time", "extend"], vec![]));
            if s.status == Status::Running {
                v.push(Self::command("focus-pause", "Pause Focus Session", "Raycast Focus", img(), Self::open_command(ViewId::FocusPause), &["focus", "break"], vec![]));
            } else {
                v.push(Self::command(
                    "focus-resume",
                    "Resume Focus Session",
                    "Raycast Focus",
                    img(),
                    Action::call("Resume Focus Session", LauncherAction::ResumeFocus, vec![Effect::Close]),
                    &["focus", "continue"],
                    vec![],
                ));
            }
            v.push(Self::command(
                "focus-complete",
                "Complete Focus Session",
                "Raycast Focus",
                img(),
                Action::call("Complete Focus Session", LauncherAction::CompleteFocus, vec![Effect::Close]),
                &["focus", "finish", "done", "stop", "end"],
                vec![],
            ));
        }
        v.push(Self::command("focus-categories", "Search Focus Categories", "Raycast Focus", img(), Self::open_command(ViewId::FocusCategories), &["focus", "categories"], vec![]));
        v.push(Self::command("focus-category", "Create Focus Category", "Raycast Focus", img(), Self::open_command(ViewId::FocusCategory), &["focus", "new category"], vec![]));
        v
    }

    fn window_commands() -> Vec<Item> {
        WINDOW_LAYOUTS
            .iter()
            .map(|l| {
                let mut kw = vec!["window", "resize", "move", "snap"];
                kw.extend(l.keywords.iter().copied());
                Self::command(
                    &format!("window:{}", l.id),
                    l.title,
                    "Window Management",
                    RowIcon::Window(l.id),
                    Action::new(l.title, vec![Effect::NeedActiveWindow, Effect::Call { action: LauncherAction::Snap(l.id.to_string()), then: vec![] }]),
                    &kw,
                    vec![],
                )
            })
            .collect()
    }

    /// Every command of the root view (`commands` in `RootView`).
    pub(crate) fn commands(&self) -> Vec<Item> {
        let mut v = vec![
            Self::command("clipboard", "Clipboard History", "Raycast", tile(&ic::COPY_CLIPBOARD, RED), Self::open_command(ViewId::Clipboard), &["paste", "copy", "clips"], vec![]),
            Self::command("files", "Search Files", "File Search", tile(&ic::MAGNIFYING_GLASS, BLUE), Self::open_command(ViewId::Files), &["find", "documents", "folders", "explorer"], vec![]),
            Self::command("emoji", "Search Emoji & Symbols", "Raycast", tile(&ic::EMOJI, AMBER), Self::open_command(ViewId::Emoji), &["emoji", "symbols", "smiley", "characters"], vec![]),
            Self::command(
                "notes-toggle",
                "Raycast Notes",
                "Raycast Notes",
                RowIcon::NotesImage,
                Action::call("Toggle Notes Window", LauncherAction::ToggleNotesWindow, vec![]),
                &["notes", "notepad", "floating", "scratchpad"],
                vec![],
            ),
            Self::command(
                "notes-new",
                "Create note",
                "Raycast Notes",
                RowIcon::NotesImage,
                Action::call("Create Note", LauncherAction::CreateNote, vec![]),
                &["new note", "write", "jot", "capture"],
                vec![],
            ),
            Self::command("notes-search", "Search Notes", "Raycast Notes", RowIcon::NotesImage, Self::open_command(ViewId::Notes), &["find note", "browse notes"], vec![]),
        ];
        v.extend(self.focus_commands());
        v.extend(self.spotify_commands());
        v.push(Self::command(
            "dock",
            "Productivity Dock",
            "Raycast",
            tile(&ic::GRID_2X2, BLUE),
            Action::call("Open Productivity Dock", LauncherAction::ToggleDock, vec![]),
            &["dock", "game bar", "widgets", "overlay", "dashboard"],
            vec![],
        ));
        v.push(Self::command(
            "lock",
            "Lock Screen",
            "System",
            tile(&ic::LOCK, GREY),
            Action::new("Lock Screen", Self::system(SystemCmd::Lock, vec![])),
            &["lock", "away"],
            vec![],
        ));
        v.push(Self::command(
            "sleep",
            "Sleep",
            "System",
            tile(&ic::MOON, 0x6c63ff),
            Action::new("Sleep", Self::system(SystemCmd::Sleep, vec![])),
            &["suspend", "standby"],
            vec![],
        ));
        v.push(Self::command(
            "recycle",
            "Empty Recycle Bin",
            "System",
            tile(&ic::TRASH, RED),
            Action::new(
                "Empty Recycle Bin",
                vec![
                    Effect::Confirm { slot: ConfirmSlot::Recycle, message: "This deletes files for good. Press Enter again to confirm".into() },
                    Effect::Call { action: LauncherAction::System(SystemCmd::Recycle), then: vec![Effect::Toast("Recycle Bin emptied".into(), ToastStyle::Success)] },
                ],
            )
            .destructive(),
            &["trash", "delete", "bin"],
            vec![],
        ));
        v.push(Self::command(
            "theme",
            "Toggle System Appearance",
            "System",
            tile(&ic::CIRCLE_PROGRESS_50, GREY),
            Action::new("Toggle Appearance", Self::system(SystemCmd::Theme, vec![Effect::ToastReply { prefix: "Switched to ".into(), suffix: " mode".into() }])),
            &["dark", "light", "mode", "theme"],
            vec![],
        ));
        v.push(Self::command(
            "mute",
            "Toggle Mute",
            "System",
            tile(&ic::SPEAKER_OFF, SOUND),
            Action::new("Toggle Mute", Self::system(SystemCmd::Mute, vec![Effect::Toast("Toggled mute".into(), ToastStyle::Success)])),
            &["sound", "audio", "volume"],
            vec![],
        ));
        v.push(Self::command(
            "vol-up",
            "Volume Up",
            "System",
            tile(&ic::SPEAKER_HIGH, SOUND),
            Action::new("Volume Up", Self::system(SystemCmd::VolumeUp, vec![Effect::Toast("Volume up".into(), ToastStyle::Success)])),
            &["sound", "louder"],
            vec![],
        ));
        v.push(Self::command(
            "vol-down",
            "Volume Down",
            "System",
            tile(&ic::SPEAKER_LOW, SOUND),
            Action::new("Volume Down", Self::system(SystemCmd::VolumeDown, vec![Effect::Toast("Volume down".into(), ToastStyle::Success)])),
            &["sound", "quieter"],
            vec![],
        ));
        v.push(Self::command(
            "settings",
            "Open System Settings",
            "System",
            tile(&ic::COG, GREY),
            Action::call("Open Settings", LauncherAction::OpenUrl("ms-settings:".into()), vec![]),
            &["preferences", "control panel"],
            vec![],
        ));
        v.extend(Self::window_commands());
        v.push(Self::command(
            "ask-ai", "Ask AI", "Raycast", tile(&ic::COG, BLUE),
            Action::emit("Open Ask AI", LauncherAction::OpenChat),
            &["chat", "chatgpt", "antigravity", "assistant", "hex"], vec![],
        ));
        v.push(Self::command(
            "speedrun-history", "Speedrun History", "Raycast Focus", RowIcon::SpeedrunImage,
            Action::emit("Open Speedrun History", LauncherAction::OpenSpeedrunHistory),
            &["checklist", "results", "task times"], vec![],
        ));
        v.push(Self::command(
            "reset-window-position", "Reset Window Position", "Raycast", RowIcon::Window("center"),
            Action::call("Reset Window Position", LauncherAction::ResetWindowPosition, vec![Effect::Toast("Window positions reset to center".into(), ToastStyle::Success)]),
            &["center", "position", "reset", "window", "recenter"], vec![],
        ));
        v.push(Self::command("quit", "Quit Raycast Clone", "Raycast", tile(&ic::POWER, RED), Action::emit("Quit", LauncherAction::Quit), &["exit", "close"], vec![]));
        v
    }

    fn app_items(&self) -> Vec<Item> {
        self.apps
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let id = format!("app:{}", a.id);
                let running = a.path.as_deref().is_some_and(|p| self.running.contains(&exe_of(p)));
                let mut actions = vec![Self::track(&id, Action::call("Open Application", LauncherAction::OpenApp(a.id.clone()), vec![]))];
                if let Some(p) = &a.path {
                    actions.push(Action::call("Show in File Explorer", LauncherAction::Reveal(p.clone()), vec![]).key("ctrl+enter"));
                    actions.push(Action::call("Copy Path", LauncherAction::Copy(p.clone()), vec![Effect::Toast("Path copied".into(), ToastStyle::Success)]).key("ctrl+shift+c"));
                }
                Item {
                    id,
                    title: a.name.clone(),
                    subtitle: None,
                    icon: Some(RowIcon::App { index: self.app_px.get(i).and_then(|p| p.as_ref()).map(|_| i), letter: a.name.chars().next().unwrap_or(' '), running }),
                    accessory: Accessory::Text("Application".into()),
                    keywords: Vec::new(),
                    custom: None,
                    actions,
                }
            })
            .collect()
    }

    /// `withFavorite(item)`.
    fn with_favorite(&self, mut item: Item) -> Item {
        let fav = self.favorites.is_favorite(&item.id);
        item.actions.push(Action::new(if fav { "Remove from Favorites" } else { "Add to Favorites" }, vec![Effect::ToggleFavorite(item.id.clone())]).key("ctrl+f"));
        if fav {
            item.actions.push(Action::new("Move Favorite Up", vec![Effect::MoveFavorite(item.id.clone(), -1)]).key("ctrl+shift+arrowup"));
            item.actions.push(Action::new("Move Favorite Down", vec![Effect::MoveFavorite(item.id.clone(), 1)]).key("ctrl+shift+arrowdown"));
        }
        item
    }

    /// `fileItem(api, f)`.
    pub(crate) fn file_item(&self, i: usize) -> Item {
        let f = &self.files[i];
        let parent = f.path.get(..f.path.len().saturating_sub(f.name.len() + 1)).unwrap_or("");
        Item {
            id: format!("file:{}", f.path),
            title: f.name.clone(),
            subtitle: Some(short_path(parent)),
            icon: Some(RowIcon::File { index: i }),
            accessory: Accessory::Text(if f.dir { "Folder" } else { "File" }.into()),
            keywords: Vec::new(),
            custom: None,
            actions: vec![
                Action::call(if f.dir { "Open Folder" } else { "Open" }, LauncherAction::OpenPath(f.path.clone()), vec![]),
                Action::call("Show in File Explorer", LauncherAction::Reveal(f.path.clone()), vec![]).key("ctrl+enter"),
                Action::call("Copy Path", LauncherAction::Copy(f.path.clone()), vec![Effect::Toast("Path copied".into(), ToastStyle::Success)]).key("ctrl+shift+c"),
                Action::call("Paste Path to Active App", LauncherAction::Paste(f.path.clone()), vec![]).key("ctrl+shift+v"),
            ],
        }
    }

    fn file_hits(&self, limit: usize) -> Vec<Item> {
        (0..self.files.len().min(limit)).map(|i| self.file_item(i)).collect()
    }

    /// Whether the file search is still waiting for an answer (`loading`).
    pub(crate) fn files_loading(&self) -> bool {
        let q = self.query();
        q.chars().count() >= 2 && self.files_query != q
    }

    fn root_model(&self) -> ListModel {
        let q = self.query().to_string();
        let everything: Vec<Item> = self.commands().into_iter().chain(self.app_items()).map(|i| self.with_favorite(i)).collect();
        let sections;
        if q.is_empty() {
            let fav_items: Vec<Item> = self.favorites.ids().iter().filter_map(|id| everything.iter().find(|i| &i.id == id)).cloned().collect();
            let mut suggestions: Vec<Item> = Vec::new();
            let recent = self.usage.recent_ids_at(10, self.now_ms());
            for id in recent.iter().map(String::as_str).chain(DEFAULT_SUGGESTIONS) {
                if let Some(item) = everything.iter().find(|i| i.id == id)
                    && !fav_items.iter().any(|f| f.id == id)
                    && !suggestions.iter().any(|s| s.id == id)
                {
                    suggestions.push(item.clone());
                }
                if suggestions.len() >= 8 {
                    break;
                }
            }
            sections = vec![Section::new("Favorites", fav_items), Section::new("Suggestions", suggestions)];
        } else {
            let mut calc_items = Vec::new();
            if let Some(result) = calculate(&q) {
                let value = format_number(result);
                let plain = value.replace(',', "");
                calc_items.push(Item {
                    id: "calc".into(),
                    title: value.clone(),
                    subtitle: None,
                    icon: None,
                    accessory: Accessory::None,
                    keywords: Vec::new(),
                    custom: Some(Custom::Calc { expression: q.clone(), value: value.clone() }),
                    actions: vec![
                        Action::call("Copy Answer", LauncherAction::Copy(plain.clone()), vec![Effect::Toast(format!("Copied {value}"), ToastStyle::Success)]),
                        Action::call("Paste Answer", LauncherAction::Paste(plain), vec![]).key("ctrl+enter"),
                        Action::call("Copy Expression", LauncherAction::Copy(format!("{q} = {value}")), vec![Effect::Toast("Expression copied".into(), ToastStyle::Success)]).key("ctrl+shift+c"),
                    ],
                });
            }
            let now = self.now_ms();
            let mut ranked: Vec<(Item, f64)> = everything
                .into_iter()
                .filter_map(|item| {
                    let mut fields: Vec<&str> = vec![item.title.as_str()];
                    fields.extend(item.keywords.iter().map(String::as_str));
                    let s = score(&q, &fields);
                    (s > 0.0).then(|| {
                        let s = s + self.usage.frecency_at(&item.id, now);
                        (item, s)
                    })
                })
                .collect();
            ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            ranked.truncate(30);
            let results: Vec<Item> = ranked.into_iter().map(|x| x.0).collect();

            let quoted = format!("\u{201c}{q}\u{201d}");
            let mut fallbacks = Vec::new();
            if let Some(url) = looks_like_url(&q) {
                let mut it = Item::new("fb-url", "Open URL");
                it.subtitle = Some(url.clone());
                it.icon = Some(tile(&ic::LINK, 0x2bb5b5));
                it.actions = vec![Action::call("Open in Browser", LauncherAction::OpenUrl(url), vec![])];
                fallbacks.push(it);
            }
            let mut g = Item::new("fb-google", "Search Google");
            g.subtitle = Some(quoted.clone());
            g.icon = Some(tile(&ic::GLOBE, BLUE));
            g.actions = vec![Action::call("Search Google", LauncherAction::OpenUrl(format!("https://www.google.com/search?q={}", encode_uri_component(&q))), vec![])];
            fallbacks.push(g);
            let mut f = Item::new("fb-files", "Search Files");
            f.subtitle = Some(quoted.clone());
            f.icon = Some(tile(&ic::MAGNIFYING_GLASS, BLUE));
            f.accessory = Accessory::Tab;
            f.actions = vec![Action::new("Search Files", vec![Effect::Push(ViewId::Files, ViewParams::query(q.clone()))])];
            fallbacks.push(f);
            let mut e = Item::new("fb-emoji", "Search Emoji");
            e.subtitle = Some(quoted);
            e.icon = Some(tile(&ic::EMOJI, AMBER));
            e.actions = vec![Action::new("Search Emoji", vec![Effect::Push(ViewId::Emoji, ViewParams::query(q.clone()))])];
            fallbacks.push(e);

            sections = vec![
                Section::new("Calculator", calc_items),
                Section::new("Results", results),
                Section::new("Files", self.file_hits(6)),
                Section::new(format!("Use \u{201c}{q}\u{201d} with\u{2026}"), fallbacks),
            ];
        }
        ListModel { sections: sections.into_iter().filter(|s| !s.items.is_empty()).collect(), empty: None, split: false }
    }

    fn clipboard_model(&self) -> ListModel {
        let query = self.search.text.as_str();
        let target = self.active.as_ref().map(|a| a.app.as_str()).filter(|a| !a.is_empty()).unwrap_or("Active App").to_string();
        let now = self.now_ms();
        let items: Vec<Item> = self
            .clips
            .iter()
            .filter(|c| match self.type_filter {
                1 => clip_kind(&c.text) == ClipKind::Text,
                2 => clip_kind(&c.text) == ClipKind::Link,
                3 => clip_kind(&c.text) == ClipKind::Code,
                _ => true,
            })
            .filter(|c| score(query, &[c.text.as_str(), c.source.as_str()]) > 0.0)
            .map(|c| {
                let kind = clip_kind(&c.text);
                let first = c.text.split('\n').find(|l| !l.trim().is_empty()).unwrap_or(&c.text);
                let mut actions = vec![
                    Action::call(format!("Paste to {target}"), LauncherAction::Paste(c.text.clone()), vec![]),
                    Action::call("Copy to Clipboard", LauncherAction::Copy(c.text.clone()), vec![Effect::Toast("Copied to clipboard".into(), ToastStyle::Success)]).key("ctrl+enter"),
                ];
                if kind == ClipKind::Link {
                    actions.push(Action::call("Open in Browser", LauncherAction::OpenUrl(c.text.trim().to_string()), vec![]).key("ctrl+o"));
                }
                actions.push(
                    Action::call("Delete Entry", LauncherAction::DeleteClip(c.id.clone()), vec![Effect::Toast("Entry deleted".into(), ToastStyle::Success)]).key("ctrl+x").destructive(),
                );
                actions.push(
                    Action::new(
                        "Delete All Entries",
                        vec![
                            Effect::Confirm { slot: ConfirmSlot::ClearClips, message: "Press Ctrl Shift X again to delete all entries".into() },
                            Effect::Call { action: LauncherAction::ClearClips, then: vec![Effect::Toast("Clipboard history cleared".into(), ToastStyle::Success)] },
                        ],
                    )
                    .key("ctrl+shift+x")
                    .destructive(),
                );
                let icon = match kind {
                    ClipKind::Link => &ic::LINK,
                    ClipKind::Code => &ic::CODE,
                    ClipKind::Text => &ic::BLANK_DOCUMENT,
                };
                Item {
                    id: c.id.clone(),
                    title: one_line(first, 70),
                    subtitle: None,
                    icon: Some(RowIcon::Muted(icon, 16.0)),
                    accessory: Accessory::Text(time_ago_at(c.at, now)),
                    keywords: Vec::new(),
                    custom: None,
                    actions,
                }
            })
            .collect();
        let has_query = !query.is_empty();
        ListModel {
            sections: vec![Section::new(if has_query { "Results" } else { "Recent" }, items)].into_iter().filter(|s| !s.items.is_empty()).collect(),
            empty: Some(EmptyState {
                icon: &ic::COPY_CLIPBOARD,
                title: if has_query { "No matching entries" } else { "Clipboard history is empty" }.into(),
                text: Some(if has_query { "Try a different search." } else { "Copy some text in any app and it shows up here." }.into()),
            }),
            split: true,
        }
    }

    fn files_model(&self) -> ListModel {
        let short = self.query().chars().count() < 2;
        let loading = self.files_loading();
        let items = if short { Vec::new() } else {
            self.files.iter().enumerate().filter(|(_, f)| match self.type_filter {
                1 => !f.dir,
                2 => f.dir,
                _ => true,
            }).take(40).map(|(i, _)| self.file_item(i)).collect()
        };
        let (title, text) = if short {
            ("Search your files", "Type at least two characters. The index covers Desktop, Documents, Downloads, Pictures, Videos and Music.")
        } else if loading {
            ("Searching\u{2026}", "")
        } else {
            ("No files found", "Nothing in the indexed folders matches. Rebuild the index from the tray icon if you just added files.")
        };
        ListModel {
            sections: vec![Section::new("Files", items)].into_iter().filter(|s| !s.items.is_empty()).collect(),
            empty: Some(EmptyState { icon: &ic::MAGNIFYING_GLASS, title: title.into(), text: Some(text.into()) }),
            split: true,
        }
    }

    fn notes_model(&self) -> ListModel {
        let q = self.query().to_string();
        let sorted: Vec<&notes_model::Note> = sort_notes(&self.notes);
        let ranked: Vec<&notes_model::Note> = if q.is_empty() {
            sorted
        } else {
            let mut r: Vec<(&notes_model::Note, f64)> = sorted.into_iter().map(|n| (n, score(&q, &[note_title(&n.markdown), n.markdown.clone()]))).filter(|x| x.1 > 0.0).collect();
            r.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            r.into_iter().map(|x| x.0).collect()
        };
        let now = self.now_ms();
        let to_item = |n: &notes_model::Note| {
            let pinned = n.is_pinned();
            Item {
                id: n.id.clone(),
                title: note_title(&n.markdown),
                subtitle: Some(note_snippet(&n.markdown)),
                icon: Some(RowIcon::NotesImage),
                accessory: Accessory::Text(time_ago_at(n.updated_at, now)),
                keywords: Vec::new(),
                custom: None,
                actions: vec![
                    Action::call("Open Note", LauncherAction::OpenNote(n.id.clone()), vec![]),
                    Action::call(if pinned { "Unpin Note" } else { "Pin Note" }, LauncherAction::PinNote(n.id.clone()), vec![Effect::Toast(if pinned { "Unpinned" } else { "Pinned" }.into(), ToastStyle::Success)]).key("ctrl+."),
                    Action::call("Copy as Markdown", LauncherAction::Copy(clean_markdown(&n.markdown)), vec![Effect::Toast("Copied as Markdown".into(), ToastStyle::Success)]).key("ctrl+shift+c"),
                    Action::call("Paste to Active App", LauncherAction::Paste(clean_markdown(&n.markdown)), vec![]).key("ctrl+enter"),
                    Action::call("Create Note", LauncherAction::CreateNote, vec![]).key("ctrl+n"),
                    Action::call("Delete Note", LauncherAction::DeleteNote(n.id.clone()), vec![Effect::Toast("Moved to Recently Deleted".into(), ToastStyle::Success)]).key("ctrl+x").destructive(),
                ],
            }
        };
        let pinned: Vec<Item> = ranked.iter().filter(|n| n.is_pinned()).map(|n| to_item(n)).collect();
        let others: Vec<Item> = ranked.iter().filter(|n| !n.is_pinned()).map(|n| to_item(n)).collect();
        ListModel {
            sections: vec![Section::new("Pinned", pinned), Section::new(if q.is_empty() { "Notes" } else { "Results" }, others)].into_iter().filter(|s| !s.items.is_empty()).collect(),
            empty: Some(EmptyState {
                icon: &ic::NEW_DOCUMENT,
                title: if q.is_empty() { "No notes yet" } else { "No matching notes" }.into(),
                text: Some(if q.is_empty() { "Use Create Note to start one." } else { "Search looks at titles and note content." }.into()),
            }),
            split: true,
        }
    }

    fn pause_model(&self) -> ListModel {
        let q = self.search.text.as_str();
        let items: Vec<Item> = BREAKS
            .iter()
            .filter(|b| score(q, &[b.0]) > 0.0)
            .map(|(label, ms)| {
                let toast = match ms {
                    Some(_) => format!("Break for {label}. Focus will nudge you after."),
                    None => "Session paused".to_string(),
                };
                let mut it = Item::new(format!("break-{label}"), *label);
                it.icon = Some(tile(&ic::MUG, AMBER));
                it.actions = vec![Action::call("Take a Break", LauncherAction::PauseFocus(*ms), vec![Effect::Toast(toast, ToastStyle::Success), Effect::Close])];
                it
            })
            .collect();
        ListModel { sections: vec![Section::new("Take a Break", items)].into_iter().filter(|s| !s.items.is_empty()).collect(), empty: None, split: false }
    }

    fn categories_model(&self) -> ListModel {
        let q = self.query().to_string();
        let cats: Vec<&FocusCategory> = self
            .focus
            .as_ref()
            .map(|f| f.categories.iter().collect())
            .unwrap_or_default();
        let cats: Vec<&FocusCategory> = cats
            .into_iter()
            .filter(|c| {
                let mut fields: Vec<String> = vec![c.name.clone()];
                fields.extend(c.items.iter().map(|i| match i {
                    FocusItem::App { name, .. } => name.clone(),
                    FocusItem::Website { domain, .. } => domain.clone(),
                    FocusItem::Category { .. } => String::new(),
                }));
                score(&q, &fields) > 0.0
            })
            .collect();
        let to_item = |c: &FocusCategory| {
            let apps = c.items.iter().filter(|i| matches!(i, FocusItem::App { .. })).count();
            let sites = c.items.iter().filter(|i| matches!(i, FocusItem::Website { .. })).count();
            let plural = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
            let sub = [(apps > 0).then(|| plural(apps, "app")), (sites > 0).then(|| plural(sites, "website"))].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
            let dup = Action::new("Duplicate Category", vec![Effect::Push(ViewId::FocusCategory, ViewParams { category_id: Some(c.id.clone()), duplicate: true, ..Default::default() })]).key("ctrl+d");
            let mut actions = vec![Action::call(
                "Start Focus Session",
                LauncherAction::StartFocus(FocusSetup { goal: "Focus Session".into(), mode: Mode::Block, items: vec![FocusItem::category(&c.id)], duration_ms: Some(25 * 60_000), link: None }),
                vec![Effect::Close],
            )];
            if c.builtin {
                actions.push(dup);
            } else {
                actions.push(Action::new("Edit Category", vec![Effect::Push(ViewId::FocusCategory, ViewParams { category_id: Some(c.id.clone()), ..Default::default() })]).key("ctrl+e"));
                actions.push(dup);
            }
            actions.push(Action::new("Create Focus Category", vec![Effect::Push(ViewId::FocusCategory, ViewParams::default())]).key("ctrl+n"));
            if !c.builtin {
                actions.push(Action::call("Delete Category", LauncherAction::DeleteCategory(c.id.clone()), vec![Effect::Toast("Category deleted".into(), ToastStyle::Success)]).key("ctrl+x").destructive());
            }
            Item {
                id: c.id.clone(),
                title: c.name.clone(),
                subtitle: Some(sub),
                icon: Some(RowIcon::Tile(crate::icons::category_icon(&c.icon), Rgba::hex(if c.builtin { GREEN } else { BLUE }))),
                accessory: if c.builtin { Accessory::Text("Built-in".into()) } else { Accessory::None },
                keywords: Vec::new(),
                custom: None,
                actions,
            }
        };
        let custom: Vec<Item> = cats.iter().filter(|c| !c.builtin).map(|c| to_item(c)).collect();
        let builtin: Vec<Item> = cats.iter().filter(|c| c.builtin).map(|c| to_item(c)).collect();
        ListModel {
            sections: vec![Section::new("Custom", custom), Section::new("Built-in", builtin)].into_iter().filter(|s| !s.items.is_empty()).collect(),
            empty: Some(EmptyState { icon: &ic::BULLS_EYE, title: "No matching categories".into(), text: None }),
            split: true,
        }
    }

    /// The list of the current view. Forms and the emoji grid have no list; they return an empty model.
    pub fn list_model(&self) -> ListModel {
        match self.view() {
            ViewId::Root => self.root_model(),
            ViewId::Clipboard => self.clipboard_model(),
            ViewId::Files => self.files_model(),
            ViewId::Notes => self.notes_model(),
            ViewId::FocusPause => self.pause_model(),
            ViewId::FocusCategories => self.categories_model(),
            ViewId::SpotifyNowPlaying => self.spotify_now_playing_model(),
            ViewId::SpotifySearch => self.spotify_search_model(),
            ViewId::SpotifyLibrary => self.spotify_library_model(),
            ViewId::SpotifyQueue => self.spotify_queue_model(),
            ViewId::SpotifyDevices => self.spotify_devices_model(),
            ViewId::SpotifyConnect => self.spotify_connect_model(),
            ViewId::Emoji | ViewId::FocusStart | ViewId::FocusEdit | ViewId::FocusCategory => ListModel::default(),
        }
    }

    fn spotify_commands(&self) -> Vec<Item> {
        let sp = || RowIcon::SpotifyImage;
        let cmd_call = |title: &str, cmd: SpotifyCmd| {
            Action::call(
                title,
                LauncherAction::Spotify(cmd),
                vec![Effect::ToastReply { prefix: String::new(), suffix: String::new() }],
            )
        };
        let mut v = vec![
            Self::command(
                "spotify-now-playing",
                "Now Playing",
                "Spotify Player",
                sp(),
                Self::open_command(ViewId::SpotifyNowPlaying),
                &["spotify", "music", "song", "track", "playing", "player"],
                vec![],
            ),
            Self::command(
                "spotify-search",
                "Search Spotify",
                "Spotify Player",
                sp(),
                Self::open_command(ViewId::SpotifySearch),
                &["spotify", "search", "music", "songs", "tracks", "playlists"],
                vec![],
            ),
            Self::command(
                "spotify-library",
                "My Library",
                "Spotify Player",
                sp(),
                Self::open_command(ViewId::SpotifyLibrary),
                &["spotify", "library", "playlists", "liked", "saved", "music"],
                vec![],
            ),
            Self::command(
                "spotify-queue",
                "Queue",
                "Spotify Player",
                sp(),
                Self::open_command(ViewId::SpotifyQueue),
                &["spotify", "queue", "up next", "music"],
                vec![],
            ),
            Self::command(
                "spotify-devices",
                "Switch Playback Device",
                "Spotify Player",
                sp(),
                Self::open_command(ViewId::SpotifyDevices),
                &["spotify", "devices", "connect", "speaker", "output"],
                vec![],
            ),
            Self::command(
                "spotify-play-pause",
                "Toggle Play / Pause",
                "Spotify Player",
                sp(),
                cmd_call("Toggle Play / Pause", SpotifyCmd::PlayPause),
                &["spotify", "play", "pause", "resume", "music", "toggle"],
                vec![],
            ),
            Self::command(
                "spotify-next",
                "Next Track",
                "Spotify Player",
                sp(),
                cmd_call("Next Track", SpotifyCmd::Next),
                &["spotify", "next", "skip", "forward", "music"],
                vec![],
            ),
            Self::command(
                "spotify-previous",
                "Previous Track",
                "Spotify Player",
                sp(),
                cmd_call("Previous Track", SpotifyCmd::Previous),
                &["spotify", "previous", "back", "rewind", "music"],
                vec![],
            ),
            Self::command(
                "spotify-like",
                "Like Current Track",
                "Spotify Player",
                sp(),
                cmd_call("Like / Unlike Track", SpotifyCmd::LikeCurrent),
                &["spotify", "like", "heart", "favorite", "save", "music"],
                vec![],
            ),
            Self::command(
                "spotify-shuffle",
                "Toggle Shuffle",
                "Spotify Player",
                sp(),
                cmd_call("Toggle Shuffle", SpotifyCmd::ToggleShuffle),
                &["spotify", "shuffle", "random", "music"],
                vec![],
            ),
            Self::command(
                "spotify-connect",
                "Connect Spotify Account",
                "Spotify Player",
                sp(),
                Self::open_command(ViewId::SpotifyConnect),
                &["spotify", "login", "auth", "oauth", "client id", "settings", "connect"],
                vec![],
            ),
        ];
        if !self.spotify.connected {
            for item in &mut v {
                if item.id == "spotify-connect" {
                    item.accessory = Accessory::Text("Setup".into());
                }
            }
        }
        v
    }

    fn fmt_ms(ms: u64) -> String {
        let secs = ms / 1000;
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }

    fn spotify_cover_icon(art_url: Option<&String>, circular: bool) -> RowIcon {
        match art_url {
            Some(url) if !url.is_empty() => RowIcon::SpotifyCover { url: url.clone(), circular },
            _ => RowIcon::SpotifyImage,
        }
    }

    fn spotify_artist_item(a: &SpotifyArtist, prefix: &str) -> Item {
        let mut actions = vec![Action::call(
            "Play",
            LauncherAction::Spotify(SpotifyCmd::PlayContext(a.uri.clone())),
            vec![Effect::ToastReply { prefix: String::new(), suffix: String::new() }],
        )];
        if let Some(url) = &a.external_url {
            actions.push(
                Action::call("Copy Spotify Link", LauncherAction::Copy(url.clone()), vec![Effect::Toast("Copied Spotify link".into(), ToastStyle::Success)])
                    .key("ctrl+shift+c"),
            );
            actions.push(Action::emit("Open in Spotify", LauncherAction::OpenUrl(url.clone())).key("ctrl+o"));
        }
        Item {
            id: format!("{prefix}:{}", a.uri),
            title: a.name.clone(),
            subtitle: None,
            icon: Some(Self::spotify_cover_icon(a.art_url.as_ref(), true)),
            accessory: Accessory::None,
            keywords: vec![],
            custom: None,
            actions,
        }
    }

    fn spotify_album_item(a: &SpotifyAlbum, prefix: &str) -> Item {
        let mut actions = vec![Action::call(
            "Play",
            LauncherAction::Spotify(SpotifyCmd::PlayContext(a.uri.clone())),
            vec![Effect::ToastReply { prefix: String::new(), suffix: String::new() }],
        )];
        if let Some(url) = &a.external_url {
            actions.push(
                Action::call("Copy Spotify Link", LauncherAction::Copy(url.clone()), vec![Effect::Toast("Copied Spotify link".into(), ToastStyle::Success)])
                    .key("ctrl+shift+c"),
            );
            actions.push(Action::emit("Open in Spotify", LauncherAction::OpenUrl(url.clone())).key("ctrl+o"));
        }
        let subtitle = if a.year.is_empty() {
            a.artist.clone()
        } else {
            format!("{} · {}", a.artist, a.year)
        };
        let songs = format!("{} songs", a.total_tracks);
        Item {
            id: format!("{prefix}:{}", a.uri),
            title: a.name.clone(),
            subtitle: Some(subtitle),
            icon: Some(Self::spotify_cover_icon(a.art_url.as_ref(), false)),
            accessory: Accessory::Text(songs),
            keywords: vec![a.artist.clone(), a.year.clone()],
            custom: None,
            actions,
        }
    }

    fn spotify_track_item(t: &SpotifyTrack, prefix: &str) -> Item {
        let mut actions = vec![
            Action::call(
                "Play",
                LauncherAction::Spotify(SpotifyCmd::PlayTrack(t.uri.clone())),
                vec![Effect::ToastReply { prefix: String::new(), suffix: String::new() }],
            ),
            Action::call(
                "Add to Queue",
                LauncherAction::Spotify(SpotifyCmd::AddToQueue(t.uri.clone())),
                vec![Effect::ToastReply { prefix: String::new(), suffix: String::new() }],
            )
            .key("ctrl+shift+q"),
        ];
        if !t.id.is_empty() {
            actions.push(
                Action::call(
                    if t.is_liked { "Remove from Liked Songs" } else { "Save to Liked Songs" },
                    LauncherAction::Spotify(SpotifyCmd::ToggleLike {
                        track_id: t.id.clone(),
                        currently_liked: t.is_liked,
                    }),
                    vec![Effect::ToastReply { prefix: String::new(), suffix: String::new() }],
                )
                .key("ctrl+l"),
            );
        }
        if let Some(url) = &t.external_url {
            actions.push(
                Action::call("Copy Spotify Link", LauncherAction::Copy(url.clone()), vec![Effect::Toast("Copied Spotify link".into(), ToastStyle::Success)])
                    .key("ctrl+shift+c"),
            );
            actions.push(Action::emit("Open in Spotify", LauncherAction::OpenUrl(url.clone())).key("ctrl+o"));
        }
        let duration = if t.duration_ms > 0 { Self::fmt_ms(t.duration_ms) } else { String::new() };
        Item {
            id: format!("{prefix}:{}", t.uri),
            title: t.name.clone(),
            subtitle: if t.artist.is_empty() { None } else { Some(t.artist.clone()) },
            icon: Some(Self::spotify_cover_icon(t.art_url.as_ref(), false)),
            accessory: if duration.is_empty() { Accessory::None } else { Accessory::Text(duration) },
            keywords: vec![t.artist.clone(), t.album.clone()],
            custom: None,
            actions,
        }
    }

    fn spotify_playlist_item(pl: &SpotifyPlaylist, prefix: &str) -> Item {
        let mut actions = vec![Action::call(
            "Play",
            LauncherAction::Spotify(SpotifyCmd::PlayContext(pl.uri.clone())),
            vec![Effect::ToastReply { prefix: String::new(), suffix: String::new() }],
        )];
        if let Some(url) = &pl.external_url {
            actions.push(Action::emit("Open in Spotify", LauncherAction::OpenUrl(url.clone())).key("ctrl+o"));
        }
        Item {
            id: format!("{prefix}:{}", pl.uri),
            title: pl.name.clone(),
            subtitle: Some(pl.owner.clone()),
            icon: Some(Self::spotify_cover_icon(pl.art_url.as_ref(), false)),
            accessory: Accessory::Text(format!("{} songs", pl.tracks_total)),
            keywords: vec![pl.owner.clone()],
            custom: None,
            actions,
        }
    }

    fn spotify_needs_connect(&self) -> ListModel {
        let mut connect = Item::new("spotify-go-connect", "Connect Spotify Account");
        connect.subtitle = Some("Set up your Spotify Client ID (PKCE OAuth)".into());
        connect.icon = Some(RowIcon::SpotifyImage);
        connect.accessory = Accessory::Text("Setup".into());
        connect.actions = vec![Self::open_command(ViewId::SpotifyConnect)];
        ListModel { sections: vec![Section::new("Spotify Setup Required", vec![connect])], empty: None, split: false }
    }

    fn spotify_now_playing_model(&self) -> ListModel {
        if !self.spotify.connected {
            return self.spotify_needs_connect();
        }
        let q = self.query();
        let pb = self.spotify.playback.as_ref();
        let is_playing = pb.is_some_and(|p| p.is_playing);
        let shuffle = pb.is_some_and(|p| p.shuffle);
        let repeat = pb.map(|p| p.repeat.as_str()).unwrap_or("off");
        let vol = pb.and_then(|p| p.volume_percent);
        let device = pb.and_then(|p| p.device.as_deref()).unwrap_or("No active device");

        let mut sections = Vec::new();
        if let Some(track) = pb.and_then(|p| p.track.as_ref()) {
            let mut item = Self::spotify_track_item(track, "sp-now");
            let progress = Self::fmt_ms(pb.map_or(0, |p| p.progress_ms));
            let total = Self::fmt_ms(track.duration_ms);
            item.accessory = Accessory::Text(format!(
                "{} · {progress}/{total}",
                if is_playing { "Playing" } else { "Paused" }
            ));
            sections.push(Section::new(format!("Now Playing · {device}"), vec![item]));
        }

        let action_row = |id: &str, title: &str, sub: &str, cmd: SpotifyCmd, acc: &str| {
            let mut it = Item::new(id, title);
            it.subtitle = Some(sub.into());
            it.icon = Some(tile(&ic::PLAY, SPOTIFY_GREEN));
            it.accessory = Accessory::Text(acc.into());
            it.actions = vec![Action::call(
                title,
                LauncherAction::Spotify(cmd),
                vec![Effect::ToastReply { prefix: String::new(), suffix: String::new() }],
            )];
            it
        };

        let mut controls = vec![
            action_row(
                "sp-ctrl-play",
                if is_playing { "Pause" } else { "Play" },
                if is_playing { "Pause active Spotify playback" } else { "Resume active Spotify playback" },
                SpotifyCmd::PlayPause,
                "Playback",
            ),
            action_row("sp-ctrl-next", "Next Track", "Skip to the next song", SpotifyCmd::Next, "Playback"),
            action_row("sp-ctrl-prev", "Previous Track", "Go back to the previous song", SpotifyCmd::Previous, "Playback"),
            action_row("sp-ctrl-like", "Like / Unlike Current Track", "Toggle in Liked Songs", SpotifyCmd::LikeCurrent, "Library"),
            action_row(
                "sp-ctrl-shuffle",
                if shuffle { "Disable Shuffle" } else { "Enable Shuffle" },
                "Toggle playback shuffle",
                SpotifyCmd::ToggleShuffle,
                if shuffle { "On" } else { "Off" },
            ),
            action_row(
                "sp-ctrl-repeat",
                "Cycle Repeat Mode",
                "Switch between off, context, and track",
                SpotifyCmd::CycleRepeat,
                repeat,
            ),
            action_row(
                "sp-ctrl-vol-up",
                "Volume Up (+10%)",
                "Increase Spotify device volume",
                SpotifyCmd::VolumeDelta(10),
                &vol.map_or_else(|| "Volume".into(), |v| format!("{v}%")),
            ),
            action_row(
                "sp-ctrl-vol-down",
                "Volume Down (-10%)",
                "Decrease Spotify device volume",
                SpotifyCmd::VolumeDelta(-10),
                &vol.map_or_else(|| "Volume".into(), |v| format!("{v}%")),
            ),
        ];

        let nav = |id: &str, title: &str, sub: &str, view: ViewId| {
            let mut it = Item::new(id, title);
            it.subtitle = Some(sub.into());
            it.icon = Some(RowIcon::SpotifyImage);
            it.accessory = Accessory::Text("View".into());
            it.actions = vec![Self::open_command(view)];
            it
        };
        controls.push(nav("sp-nav-search", "Search Spotify", "Find tracks and playlists", ViewId::SpotifySearch));
        controls.push(nav("sp-nav-queue", "View Queue", "See upcoming tracks", ViewId::SpotifyQueue));
        controls.push(nav("sp-nav-devices", "Switch Playback Device", device, ViewId::SpotifyDevices));

        if !q.trim().is_empty() {
            controls.retain(|it| {
                let sub = it.subtitle.as_deref().unwrap_or("");
                score(q, &[&it.title, sub]) > 0.0
            });
        }
        if !controls.is_empty() {
            sections.push(Section::new("Controls", controls));
        }
        ListModel {
            sections,
            empty: Some(EmptyState {
                icon: &ic::PLAY,
                title: "Nothing Playing".into(),
                text: Some("Start playback in Spotify or run Search Spotify.".into()),
            }),
            split: false,
        }
    }

    fn spotify_search_model(&self) -> ListModel {
        if !self.spotify.connected {
            return self.spotify_needs_connect();
        }
        // Filter dropdown: 0=All, 1=Artists, 2=Songs, 3=Albums, 4=Playlists.
        let tf = self.type_filter;
        let mut sections = Vec::new();
        if tf == 0 || tf == 1 {
            let artists: Vec<Item> = self.spotify.search_artists.iter().map(|a| Self::spotify_artist_item(a, "sp-sa")).collect();
            if !artists.is_empty() {
                sections.push(Section::new("Artists", artists));
            }
        }
        if tf == 0 || tf == 2 {
            let tracks: Vec<Item> = self.spotify.search_tracks.iter().map(|t| Self::spotify_track_item(t, "sp-st")).collect();
            if !tracks.is_empty() {
                sections.push(Section::new("Songs", tracks));
            }
        }
        if tf == 0 || tf == 3 {
            let albums: Vec<Item> = self.spotify.search_albums.iter().map(|a| Self::spotify_album_item(a, "sp-sal")).collect();
            if !albums.is_empty() {
                sections.push(Section::new("Albums", albums));
            }
        }
        if tf == 0 || tf == 4 {
            let playlists: Vec<Item> = self.spotify.search_playlists.iter().map(|p| Self::spotify_playlist_item(p, "sp-sp")).collect();
            if !playlists.is_empty() {
                sections.push(Section::new("Playlists", playlists));
            }
        }
        let q = self.query().trim();
        let empty = if self.spotify.search_loading {
            EmptyState { icon: &ic::MAGNIFYING_GLASS, title: format!("Searching Spotify for \"{q}\"\u{2026}"), text: None }
        } else if q.chars().count() < 2 {
            EmptyState {
                icon: &ic::MAGNIFYING_GLASS,
                title: "Search Spotify".into(),
                text: Some("Type at least 2 characters to search artists, songs, albums, and playlists.".into()),
            }
        } else {
            EmptyState { icon: &ic::MAGNIFYING_GLASS, title: "No results".into(), text: Some("Try another artist, song, album, or playlist.".into()) }
        };
        ListModel { sections, empty: Some(empty), split: false }
    }

    fn spotify_library_model(&self) -> ListModel {
        if !self.spotify.connected {
            return self.spotify_needs_connect();
        }
        let q = self.query();
        let mut sections = Vec::new();
        let mut playlists: Vec<Item> = self.spotify.playlists.iter().map(|p| Self::spotify_playlist_item(p, "sp-lp")).collect();
        let mut liked: Vec<Item> = self.spotify.liked_tracks.iter().map(|t| Self::spotify_track_item(t, "sp-lt")).collect();
        if !q.trim().is_empty() {
            playlists.retain(|it| score(q, &[&it.title, it.subtitle.as_deref().unwrap_or("")]) > 0.0);
            liked.retain(|it| score(q, &[&it.title, it.subtitle.as_deref().unwrap_or("")]) > 0.0);
        }
        if !playlists.is_empty() {
            sections.push(Section::new("Playlists", playlists));
        }
        if !liked.is_empty() {
            sections.push(Section::new("Liked Songs", liked));
        }
        ListModel {
            sections,
            empty: Some(EmptyState {
                icon: &ic::STAR,
                title: if self.spotify.library_loading { "Loading Spotify Library\u{2026}".into() } else { "No library items".into() },
                text: None,
            }),
            split: false,
        }
    }

    fn spotify_queue_model(&self) -> ListModel {
        if !self.spotify.connected {
            return self.spotify_needs_connect();
        }
        let q = self.query();
        let mut items: Vec<Item> = self.spotify.queue.iter().map(|t| Self::spotify_track_item(t, "sp-q")).collect();
        if !q.trim().is_empty() {
            items.retain(|it| score(q, &[&it.title, it.subtitle.as_deref().unwrap_or("")]) > 0.0);
        }
        let mut sections = Vec::new();
        if let Some((first, rest)) = items.split_first() {
            sections.push(Section::new("Now Playing", vec![first.clone()]));
            if !rest.is_empty() {
                sections.push(Section::new("Up Next", rest.to_vec()));
            }
        }
        ListModel {
            sections,
            empty: Some(EmptyState {
                icon: &ic::PLAY,
                title: "Queue is empty".into(),
                text: Some("Start playback on a Spotify device to view the queue.".into()),
            }),
            split: false,
        }
    }

    fn spotify_devices_model(&self) -> ListModel {
        if !self.spotify.connected {
            return self.spotify_needs_connect();
        }
        let q = self.query();
        let mut items: Vec<Item> = self
            .spotify
            .devices
            .iter()
            .filter(|d| q.trim().is_empty() || score(q, &[&d.name, &d.kind]) > 0.0)
            .map(|d| {
                let mut it = Item::new(format!("sp-dev:{}", d.id), d.name.clone());
                it.subtitle = Some(format!(
                    "{}{}",
                    d.kind,
                    d.volume_percent.map_or_else(String::new, |v| format!(" · {v}%"))
                ));
                it.icon = Some(tile(&ic::SPEAKER_HIGH, if d.is_active { SPOTIFY_GREEN } else { GREY }));
                it.accessory = Accessory::Text(if d.is_active { "Active".into() } else { "Switch".into() });
                it.actions = vec![Action::call(
                    "Switch to Device",
                    LauncherAction::Spotify(SpotifyCmd::TransferDevice(d.id.clone())),
                    vec![Effect::ToastReply { prefix: String::new(), suffix: String::new() }],
                )];
                it
            })
            .collect();
        if items.is_empty() {
            items.push(Item {
                id: "sp-dev-refresh".into(),
                title: "Refresh Devices".into(),
                subtitle: Some("Open Spotify on your computer or phone first".into()),
                icon: Some(RowIcon::SpotifyImage),
                accessory: Accessory::None,
                keywords: vec![],
                custom: None,
                actions: vec![Action::emit("Refresh Devices", LauncherAction::Spotify(SpotifyCmd::Refresh(SpotifyRefresh::Devices)))],
            });
        }
        ListModel { sections: vec![Section::new("Spotify Connect Devices", items)], empty: None, split: false }
    }

    fn spotify_connect_model(&self) -> ListModel {
        let client_id = self.query().trim().to_string();
        let mut items = Vec::new();
        let mut connect = Item::new(
            "sp-auth-connect",
            if self.spotify.connected { "Reconnect Spotify Account" } else { "Connect Spotify with Client ID" },
        );
        connect.subtitle = Some(if client_id.is_empty() {
            "Paste your Spotify Developer Client ID into the search bar above, then press Enter".into()
        } else {
            format!("Authorize using Client ID {client_id} (opens browser)")
        });
        connect.icon = Some(RowIcon::SpotifyImage);
        connect.accessory = Accessory::Text(if self.spotify.auth_in_progress { "Waiting\u{2026}".into() } else { "OAuth PKCE".into() });
        connect.actions = vec![Action::call(
            "Connect Spotify",
            LauncherAction::Spotify(SpotifyCmd::Connect(client_id)),
            vec![Effect::ToastReply { prefix: String::new(), suffix: String::new() }],
        )];
        items.push(connect);

        let mut copy_uri = Item::new("sp-auth-uri", "Copy Redirect URI");
        copy_uri.subtitle = Some("http://127.0.0.1:27182/callback (add this in Spotify Dashboard)".into());
        copy_uri.icon = Some(tile(&ic::LINK, BLUE));
        copy_uri.accessory = Accessory::Text("Copy".into());
        copy_uri.actions = vec![Action::call(
            "Copy Redirect URI",
            LauncherAction::Copy("http://127.0.0.1:27182/callback".into()),
            vec![Effect::Toast("Copied Redirect URI".into(), ToastStyle::Success)],
        )];
        items.push(copy_uri);

        let mut dash = Item::new("sp-auth-dashboard", "Open Spotify Developer Dashboard");
        dash.subtitle = Some("Create a free app and copy its Client ID (no secret needed)".into());
        dash.icon = Some(tile(&ic::GLOBE, SPOTIFY_GREEN));
        dash.accessory = Accessory::Text("Browser".into());
        dash.actions = vec![Action::emit("Open Dashboard", LauncherAction::OpenUrl("https://developer.spotify.com/dashboard".into()))];
        items.push(dash);

        if self.spotify.connected {
            let mut disc = Item::new("sp-auth-disconnect", "Disconnect Spotify");
            disc.subtitle = Some("Clear saved OAuth tokens from this device".into());
            disc.icon = Some(tile(&ic::XMARK, RED));
            disc.accessory = Accessory::Text("Sign Out".into());
            disc.actions = vec![Action::call(
                "Disconnect Spotify",
                LauncherAction::Spotify(SpotifyCmd::Disconnect),
                vec![Effect::Toast("Disconnected from Spotify".into(), ToastStyle::Success)],
            )];
            items.push(disc);
        }

        ListModel {
            sections: vec![Section::new(
                if self.spotify.connected { "Spotify Connected" } else { "Spotify OAuth Setup" },
                items,
            )],
            empty: None,
            split: false,
        }
    }

    /// The emoji grid, best match first (`results` in `EmojiView`).
    pub fn emoji_results(&self) -> Vec<&'static Emoji> {
        let q = self.search.text.as_str();
        let mut r: Vec<(&'static Emoji, f64)> = EMOJIS.iter()
            .filter(|e| match self.type_filter {
                1 => e.ch.chars().next().is_some_and(|c| c as u32 >= 0x1f000),
                2 => e.ch.chars().next().is_some_and(|c| (c as u32) < 0x1f000),
                _ => true,
            })
            .map(|e| (e, score(q, &e.fields()))).filter(|x| x.1 > 0.0).collect();
        r.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        r.into_iter().map(|x| x.0).collect()
    }

    /// The actions of the current selection (what `api.setActions` publishes).
    pub fn current_actions(&self) -> Vec<Action> {
        match self.view() {
            ViewId::Emoji => self.emoji_actions(),
            ViewId::FocusStart | ViewId::FocusEdit => self.focus_form_actions(),
            ViewId::FocusCategory => self.category_form_actions(),
            _ => {
                let model = self.list_model();
                let flat = model.flat();
                if flat.is_empty() {
                    return Vec::new();
                }
                flat[self.sel.min(flat.len() - 1)].actions.clone()
            }
        }
    }

    /// The selected row of the current list.
    pub fn selected_item(&self) -> Option<Item> {
        let model = self.list_model();
        let flat = model.flat();
        if flat.is_empty() {
            return None;
        }
        Some(flat[self.sel.min(flat.len() - 1)].clone())
    }

    fn emoji_actions(&self) -> Vec<Action> {
        let results = self.emoji_results();
        if results.is_empty() {
            return Vec::new();
        }
        let e = results[self.sel.min(results.len() - 1)];
        let target = self.active.as_ref().map(|a| a.app.as_str()).filter(|a| !a.is_empty()).unwrap_or("Active App");
        vec![
            Action::call(format!("Paste to {target}"), LauncherAction::Paste(e.ch.to_string()), vec![]),
            Action::call("Copy to Clipboard", LauncherAction::Copy(e.ch.to_string()), vec![Effect::Toast(format!("Copied {}", e.ch), ToastStyle::Success)]).key("ctrl+enter"),
            Action::call("Copy Name", LauncherAction::Copy(e.name.to_string()), vec![Effect::Toast(format!("Copied \u{201c}{}\u{201d}", e.name), ToastStyle::Success)]).key("ctrl+shift+c"),
        ]
    }

    fn focus_form_actions(&self) -> Vec<Action> {
        let form = &self.focus_form;
        if !form.ready {
            return Vec::new();
        }
        vec![
            Action::new(if form.edit { "Update Focus Session".into() } else if form.speedrun { format!("Start {}", crate::forms::SPEEDRUN_LABEL) } else { "Start Focus Session".into() }, vec![Effect::SubmitFocusForm { edit: form.edit }]).key("ctrl+enter"),
            Action::new("Search Focus Categories", vec![Effect::Push(ViewId::FocusCategories, ViewParams::default())]).key("ctrl+shift+f"),
            Action::new("Create Focus Category", vec![Effect::Push(ViewId::FocusCategory, ViewParams::default())]).key("ctrl+n"),
        ]
    }

    fn category_form_actions(&self) -> Vec<Action> {
        let form = &self.category_form;
        if !form.ready {
            return Vec::new();
        }
        vec![Action::new(if form.is_update() { "Save Category" } else { "Create Category" }, vec![Effect::SaveCategory]).key("ctrl+enter")]
    }

    /// The text a clipboard detail pane shows (for tests and the view).
    pub fn clip_by_id(&self, id: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.id == id)
    }

    /// Rows of the clipboard `Information` block.
    pub(crate) fn clip_rows(&self, c: &Clip) -> Vec<(&'static str, String)> {
        vec![
            ("Application", if c.source.is_empty() { "Unknown".to_string() } else { c.source.clone() }),
            ("Content type", clip_kind(&c.text).name().to_string()),
            ("Characters", group_thousands(c.text.encode_utf16().count())),
            ("Words", group_thousands(count_words(&c.text))),
            ("Copied", time_ago_at(c.at, self.now_ms())),
        ]
    }
}

/// `n.toLocaleString()` for a count (en-US grouping).
pub fn group_thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `encodeURIComponent`.
pub fn encode_uri_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_detection() {
        assert_eq!(looks_like_url("https://a.b/c"), Some("https://a.b/c".into()));
        assert_eq!(looks_like_url("example.com"), Some("https://example.com".into()));
        assert_eq!(looks_like_url("localhost:3000"), None);
        assert_eq!(looks_like_url("a.b.co/x?y=1"), Some("https://a.b.co/x?y=1".into()));
        assert_eq!(looks_like_url("two words.com"), None);
        assert_eq!(looks_like_url("report"), None);
        assert_eq!(looks_like_url("file.x"), None);
    }

    #[test]
    fn short_paths() {
        assert_eq!(short_path("C:\\Users\\Public\\Documents"), "~\\Documents");
        assert_eq!(short_path("c:\\users\\Me"), "~");
        assert_eq!(short_path("D:\\Data"), "D:\\Data");
    }

    #[test]
    fn clip_kinds() {
        assert_eq!(clip_kind("https://github.com/raycast/extensions"), ClipKind::Link);
        assert_eq!(clip_kind("npm run build && npm test"), ClipKind::Code);
        assert_eq!(clip_kind("{ \"a\": 1 }"), ClipKind::Code);
        assert_eq!(clip_kind("const total = items.reduce((s, i) => s + i.price, 0);"), ClipKind::Code);
        assert_eq!(clip_kind("Meeting moved to Thursday 3pm in Room 4B"), ClipKind::Text);
        assert_eq!(clip_kind("Remember to renew the domain before March 3."), ClipKind::Text);
    }

    #[test]
    fn sizes_and_counts() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(2150), "2.1 KB");
        assert_eq!(format_size(801 * 1024), "801 KB");
        assert_eq!(format_size(1_468_006), "1.4 MB");
        assert_eq!(group_thousands(1234567), "1,234,567");
        assert_eq!(encode_uri_component("a b&c"), "a%20b%26c");
    }
}
