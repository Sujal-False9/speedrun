//! The `/` and `:` menus (editor.ts:24-105, `@tiptap/suggestion`) on the Markdown source.
//!
//! A trigger is the character at the start of a line or after a space, followed by the query up
//! to the caret with no whitespace in it (Suggestion's defaults: `allowedPrefixes: [' ']`,
//! `allowSpaces: false`). Neither opens inside a code block or an inline code span.

use std::ops::Range;

use app_core::emoji::{Emoji, EMOJIS};
use app_core::fuzzy::score;
use notes_model::{parse_blocks, parse_inline, SlashItem, SpanKind, SLASH_ITEMS};
use rune::TextEdit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Slash,
    Emoji,
}

/// An open menu: what typed it, where (`range` is the trigger and query), and its rows.
#[derive(Debug, Clone)]
pub struct Suggestion {
    pub kind: Trigger,
    pub range: Range<usize>,
    pub query: String,
    pub items: Vec<SuggestItem>,
}

#[derive(Debug, Clone, Copy)]
pub enum SuggestItem {
    Slash(&'static SlashItem),
    Emoji(&'static Emoji),
}

impl SuggestItem {
    pub fn title(&self) -> &'static str {
        match self {
            SuggestItem::Slash(s) => s.title,
            SuggestItem::Emoji(e) => e.name,
        }
    }

    pub fn hint(&self) -> &'static str {
        match self {
            SuggestItem::Slash(s) => s.hint,
            SuggestItem::Emoji(_) => "",
        }
    }

    pub fn icon(&self) -> Option<&'static str> {
        match self {
            SuggestItem::Slash(_) => None,
            SuggestItem::Emoji(e) => Some(e.ch),
        }
    }
}

/// `empty` text of each menu (editor.ts:70, 104).
pub fn empty_text(kind: Trigger) -> &'static str {
    match kind {
        Trigger::Slash => "No formatting options",
        Trigger::Emoji => "No emoji",
    }
}

/// `SLASH_ITEMS` is a `const`; rows borrow from this static copy.
static SLASH: [SlashItem; 11] = SLASH_ITEMS;

fn in_code(text: &str, at: usize) -> bool {
    let blocks = parse_blocks(text);
    let line = notes_model::line_of_offset(text, at);
    let Some(b) = blocks.get(line) else { return false };
    if b.is_code() {
        return true;
    }
    parse_inline(text, b.content.clone()).iter().any(|s| s.kind == SpanKind::Code && s.range.start < at && at < s.range.end)
}

/// The trigger before the caret, if a menu should be open.
fn find(text: &str, caret: usize, ch: char) -> Option<(usize, String)> {
    let line_start = text[..caret].rfind('\n').map_or(0, |i| i + 1);
    let before = &text[line_start..caret];
    let pos = before.rfind(ch)?;
    let query = &before[pos + ch.len_utf8()..];
    if query.chars().any(char::is_whitespace) {
        return None;
    }
    let prefix_ok = pos == 0 || before[..pos].ends_with(' ');
    if !prefix_ok {
        return None;
    }
    Some((line_start + pos, query.to_string()))
}

/// The menu the caret is in, if any. `dismissed` is a trigger the user closed with Esc.
pub fn detect(edit: &TextEdit, dismissed: Option<usize>) -> Option<Suggestion> {
    let (a, b) = edit.range();
    if a != b || !edit.focused {
        return None;
    }
    let text = &edit.text;
    let found = [(Trigger::Slash, '/'), (Trigger::Emoji, ':')]
        .into_iter()
        .filter_map(|(k, ch)| find(text, a, ch).map(|(start, q)| (k, start, q)))
        .max_by_key(|(_, start, _)| *start)?;
    let (kind, start, query) = found;
    if dismissed == Some(start) || in_code(text, a) {
        return None;
    }
    // ":" alone (as in "10:30" or "Note:") waits for a letter (editor.ts:84-87).
    if kind == Trigger::Emoji && !query.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let items = items(kind, &query);
    Some(Suggestion { kind, range: start..a, query, items })
}

/// Rows for `query`: fuzzy score on title and keywords, best first (stable for ties, as
/// `Array.prototype.sort` is); emoji keep the top 8.
pub fn items(kind: Trigger, query: &str) -> Vec<SuggestItem> {
    match kind {
        Trigger::Slash => {
            let mut v: Vec<(f64, &'static SlashItem)> = SLASH
                .iter()
                .map(|i| {
                    let mut f = vec![i.title];
                    f.extend_from_slice(i.keywords);
                    (score(query, &f), i)
                })
                .filter(|(s, _)| *s > 0.0)
                .collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            v.into_iter().map(|(_, i)| SuggestItem::Slash(i)).collect()
        }
        Trigger::Emoji => {
            let mut v: Vec<(f64, &'static Emoji)> = EMOJIS.iter().map(|e| (score(query, &e.fields()), e)).filter(|(s, _)| *s > 0.0).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            v.into_iter().take(8).map(|(_, e)| SuggestItem::Emoji(e)).collect()
        }
    }
}

/// Runs row `i` of `sug` (editor.ts `command`): the typed range is deleted first. Image deletes
/// it and asks the app for the picker.
pub(crate) fn pick(s: &mut crate::NotesState, sug: &Suggestion, i: usize) {
    let Some(item) = sug.items.get(i).copied() else { return };
    let text = s.edit.text.clone();
    match item {
        SuggestItem::Slash(it) => match it.style {
            Some(notes_model::BlockStyle::Divider) => {
                // setHorizontalRule(): the rule goes after the block (in place of an empty one)
                // and the caret lands on a new empty line below it.
                let start = text[..sug.range.start].rfind('\n').map_or(0, |i| i + 1);
                let end = text[sug.range.end..].find('\n').map_or(text.len(), |i| sug.range.end + i);
                let rest = format!("{}{}", &text[start..sug.range.start], &text[sug.range.end..end]);
                let ins = if rest.trim().is_empty() { "---\n".to_string() } else { format!("{rest}\n---\n") };
                let caret = start + ins.len();
                crate::editing::apply(&mut s.edit, &notes_model::Edit { range: start..end, insert: ins, caret: Some(caret) });
            }
            Some(style) => {
                let line = notes_model::line_of_offset(&text, sug.range.start);
                if let Some(e) = notes_model::set_block_style(&text, line, style, Some(sug.range.clone())) {
                    crate::editing::apply(&mut s.edit, &e);
                }
            }
            None => {
                let at = sug.range.start;
                crate::editing::apply(&mut s.edit, &notes_model::Edit { range: sug.range.clone(), insert: String::new(), caret: Some(at) });
                s.emit(crate::NotesAction::PickImages);
            }
        },
        SuggestItem::Emoji(e) => {
            let ins = format!("{} ", e.ch);
            let caret = sug.range.start + ins.len();
            crate::editing::apply(&mut s.edit, &notes_model::Edit { range: sug.range.clone(), insert: ins, caret: Some(caret) });
        }
    }
    s.suggest = crate::state::SuggestState::default();
    s.touch_now();
}

/// The Add Link prompt's Enter (NotesApp.tsx:821-838 `applyLink`).
pub(crate) fn apply_link(edit: &mut TextEdit, raw: &str) {
    let text = raw.trim();
    let (a, b) = edit.range();
    let t = edit.text.clone();
    let line_start = t[..a].rfind('\n').map_or(0, |i| i + 1);
    let line_end = t[a..].find('\n').map_or(t.len(), |i| a + i);
    let link = parse_inline(&t, line_start..line_end)
        .into_iter()
        .find(|s| matches!(s.kind, SpanKind::Link { .. }) && s.range.start <= a && b <= s.range.end);
    if text.is_empty() {
        if let Some(l) = link {
            let inner = t[l.inner.clone()].to_string();
            let caret = l.range.start + inner.len();
            crate::editing::apply(edit, &notes_model::Edit { range: l.range, insert: inner, caret: Some(caret) });
        }
        return;
    }
    let has_scheme = {
        let mut cs = text.chars();
        cs.next().is_some_and(|c| c.is_ascii_alphabetic())
            && text.find(':').is_some_and(|p| text[..p].chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')))
    };
    let href = if has_scheme { text.to_string() } else { format!("https://{text}") };
    if let Some(l) = link {
        let label = t[l.inner.clone()].to_string();
        let ins = format!("[{label}]({href})");
        let caret = l.range.start + ins.len();
        crate::editing::apply(edit, &notes_model::Edit { range: l.range, insert: ins, caret: Some(caret) });
    } else if a == b {
        let ins = format!("[{text}]({href}) ");
        let caret = a + ins.len();
        crate::editing::apply(edit, &notes_model::Edit { range: a..a, insert: ins, caret: Some(caret) });
    } else {
        let ins = format!("[{}]({href})", &t[a..b]);
        let caret = a + ins.len();
        crate::editing::apply(edit, &notes_model::Edit { range: a..b, insert: ins, caret: Some(caret) });
    }
}

/// The href of the link under the caret, for the prompt's initial value.
pub(crate) fn link_at_caret(edit: &TextEdit) -> String {
    let (a, b) = edit.range();
    let t = &edit.text;
    let line_start = t[..a].rfind('\n').map_or(0, |i| i + 1);
    let line_end = t[a..].find('\n').map_or(t.len(), |i| a + i);
    parse_inline(t, line_start..line_end)
        .into_iter()
        .find_map(|s| match s.kind {
            SpanKind::Link { url } if s.range.start <= a && b <= s.range.end => Some(t[url].to_string()),
            _ => None,
        })
        .unwrap_or_default()
}
