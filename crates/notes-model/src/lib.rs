//! Notes model for the Rune port of Raycast Notes. Pure Rust: no UI, no file I/O, no clock.
//! See ../../AGENTS.md for what this crate owns.
//!
//! - [`store`]: `Note`, `NotesDb` and every operation of `electron/notes.cjs`.
//! - [`md`]: `clean_markdown`, `note_title`, `note_snippet`, task ticking, the `&nbsp;` round trip.
//! - [`blocks`] and [`inline`]: line-based block model and inline spans for the styled-source editor.
//! - [`edit`]: slash menu, task toggle, Enter, Tab and move-item edits on Markdown text.

pub mod blocks;
pub mod edit;
pub mod inline;
pub mod md;
pub mod store;

pub use blocks::{indent_cols, parse_blocks, Block, BlockKind};
pub use edit::{
    indent_list_item, line_of_offset, list_continuation, move_list_item, on_enter, outdent_list_item, set_block_style, toggle_task_at_line, BlockStyle, Edit, MoveDir,
    SlashItem, SLASH_ITEMS,
};
pub use inline::{parse_inline, plain_text, Span, SpanKind};
pub use md::{
    blank_to_nbsp, clean_markdown, current_task, find_task_by_text, is_blank_markdown, nbsp_to_blank, note_snippet, note_title, tick_in_markdown, tick_task_by_text, unchecked_tasks,
    truncate_utf16, utf16_len, NBSP_ENTITY,
};
pub use store::{
    sort_notes, uuid_v4_from_bytes, Created, Note, NotesDb, NotesError, Removal, RemovedAll, Updated, DELETED_RETENTION_MS, MAX_ID_LEN, MAX_MARKDOWN_LEN,
};
