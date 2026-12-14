//! The editor's display form of a note: one line per block.
//!
//! tiptap writes Markdown with a blank line between blocks (`A\n\nB`), tight lists, and an empty
//! paragraph as one more blank line (every second one as `&nbsp;`). The editor shows one line per
//! block instead, so Enter makes a new block with a plain `\n`, the caret never lands on an
//! invisible separator line, and an empty line is an empty paragraph, as in the Electron editor.
//! [`to_display`] drops the separators; [`to_storage`] puts them back, then
//! `notes_model::blank_to_nbsp` restores the `&nbsp;` markers.
//!
//! Lines that tiptap keeps in one block stay joined by a single `\n`: the inside of a fenced code
//! block, consecutive items of one list (and anything nested under them), consecutive quote lines.

use notes_model::{blank_to_nbsp, nbsp_to_blank, parse_blocks, Block, BlockKind};

fn list_family(k: &BlockKind) -> Option<u8> {
    match k {
        BlockKind::Bullet { .. } => Some(0),
        BlockKind::Ordered { .. } => Some(1),
        BlockKind::Task { .. } => Some(2),
        _ => None,
    }
}

/// Whether display lines `a` and `b` (adjacent) are one block in tiptap's Markdown.
pub(crate) fn same_block(a: &Block, b: &Block) -> bool {
    if matches!(a.kind, BlockKind::CodeFence { closing: false, .. } | BlockKind::CodeLine) && b.is_code() {
        return true;
    }
    if let (Some(fa), Some(fb)) = (list_family(&a.kind), list_family(&b.kind)) {
        let nested = a.list_indent().unwrap_or(0) > 0 || b.list_indent().unwrap_or(0) > 0;
        return fa == fb || nested;
    }
    a.kind == BlockKind::Quote && b.kind == BlockKind::Quote
}

/// Storage Markdown to the editor's lines.
pub fn to_display(storage: &str) -> String {
    let text = nbsp_to_blank(storage);
    let blocks = parse_blocks(&text);
    let mut out: Vec<&str> = Vec::with_capacity(blocks.len());
    let mut i = 0;
    while i < blocks.len() {
        if !blocks[i].is_blank() {
            out.push(&text[blocks[i].range.clone()]);
            i += 1;
            continue;
        }
        let start = i;
        while i < blocks.len() && blocks[i].is_blank() {
            i += 1;
        }
        let at_top = start == 0;
        let at_end = i == blocks.len();
        for k in 0..i - start {
            let sep = if at_top { k % 2 == 1 } else { k % 2 == 0 };
            // A run at the very end is trailing newlines: nothing tiptap reads as a paragraph.
            if !sep && !(at_end && !at_top) {
                out.push("");
            }
        }
    }
    out.join("\n")
}

/// The editor's lines back to what tiptap writes.
pub fn to_storage(display: &str) -> String {
    let blocks = parse_blocks(display);
    let mut out = String::with_capacity(display.len() + blocks.len());
    for (i, b) in blocks.iter().enumerate() {
        if i > 0 {
            let prev = &blocks[i - 1];
            out.push_str(if same_block(prev, b) { "\n" } else { "\n\n" });
        }
        out.push_str(&display[b.range.clone()]);
    }
    blank_to_nbsp(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOWCASE: &str = "# Product launch plan\n\nA short **overview**.\n\n## Goals\n\n- Ship\n- Collect\n  - Tag\n- Publish\n\n### Steps\n\n1. Freeze\n2. Run\n\n- [x] Book\n- [ ] Prepare\n\n> Ship small.\n\n```js\nfunction greet(name) {\n\n  return 1;\n}\n```\n\n![Launch](rc-image://a.png)\n\nClosing paragraph.";

    #[test]
    fn round_trips_tiptap_markdown() {
        let d = to_display(SHOWCASE);
        assert!(d.starts_with("# Product launch plan\nA short **overview**.\n## Goals\n- Ship\n- Collect\n  - Tag\n- Publish\n### Steps"));
        assert!(d.contains("```js\nfunction greet(name) {\n\n  return 1;\n}\n```\n![Launch]"), "{d}");
        assert_eq!(to_storage(&d), SHOWCASE);
    }

    #[test]
    fn empty_paragraphs_survive() {
        for md in ["A\n\n\n\nB", "A\n\n\n\n&nbsp;\n\nB", "\n\nA", "A", "", "- a\n\nText", "# T\n\n- [ ] x\n- [ ] y"] {
            assert_eq!(to_storage(&to_display(md)), md, "{md:?}");
        }
        assert_eq!(to_display("A\n\n\n\nB"), "A\n\nB");
        assert_eq!(to_display("A\n"), "A");
    }
}
