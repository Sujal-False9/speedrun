//! Runs the helpers over every note of the fixture (same shapes as the real notes.json).

use notes_model::{blank_to_nbsp, clean_markdown, nbsp_to_blank, note_snippet, note_title, parse_blocks, tick_task_by_text, BlockKind, NotesDb};

const FIXTURE: &str = include_str!("fixtures/notes.json");

#[test]
fn titles_snippets_and_clean() {
    let db = NotesDb::parse(FIXTURE);
    let titles: Vec<String> = db.notes.iter().map(|n| note_title(&n.markdown)).collect();
    assert_eq!(titles, ["pinned scratch", "Things to do before meeting", "Heading", "Things to do before meeting", "no openedAt here", "Note 1"]);
    assert_eq!(note_snippet(&db.notes[1].markdown), "stuff stuff stuff");
    assert_eq!(note_snippet(&db.notes[3].markdown), "Complete homework send it done already");
    assert_eq!(note_snippet(&db.notes[5].markdown), "");
    assert_eq!(clean_markdown(&db.notes[5].markdown), "Note 1\n");
    assert_eq!(clean_markdown(&db.notes[2].markdown), "Heading\n\n- [ ] task 1\n- [ ] task 2\n- [ ] task 3\n");
}

#[test]
fn every_note_survives_the_editor_round_trip() {
    let db = NotesDb::parse(FIXTURE);
    for n in &db.notes {
        assert_eq!(blank_to_nbsp(&nbsp_to_blank(&n.markdown)), n.markdown);
        let blocks = parse_blocks(&n.markdown);
        assert_eq!(blocks.len(), n.markdown.split('\n').count());
    }
}

#[test]
fn ticking_tasks_in_fixture_notes() {
    let db = NotesDb::parse(FIXTURE);
    let md = &db.notes[3].markdown;
    let ticked = tick_task_by_text(md, "send it").expect("task found");
    assert!(ticked.contains("- [x] send it\n"));
    assert!(tick_task_by_text(md, "done already").is_none(), "already checked");
    let tasks = parse_blocks(md).iter().filter(|b| matches!(b.kind, BlockKind::Task { .. })).count();
    assert_eq!(tasks, 3);
}
