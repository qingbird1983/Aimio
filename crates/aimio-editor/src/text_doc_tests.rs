use super::*;
use aimio_markdown::document::{EditKind, diff_bounds};

fn sel(anchor: usize, caret: usize) -> SourceSelection {
    SourceSelection::new(anchor, caret)
}

#[test]
fn diff_bounds_finds_minimal_utf8_replacement() {
    assert_eq!(diff_bounds("abc", "abc"), (3, 3, 3));
    assert_eq!(diff_bounds("abc", "abXc"), (2, 2, 3));
    assert_eq!(diff_bounds("abXc", "abc"), (2, 3, 2));
    assert_eq!(diff_bounds("标题", "标题加"), (6, 6, 9));
    assert_eq!(diff_bounds("标题加", "标题"), (6, 9, 6));
}

fn edit(
    range: Range<usize>,
    insert: &str,
    selection_after: SourceSelection,
    kind: EditKind,
) -> TextEdit {
    TextEdit::new(range, insert, selection_after, kind)
}

#[test]
fn apply_updates_text_revision_lines_and_selection_direction() {
    let mut doc = TextDoc::new("ab\ncd\n");
    assert_eq!(doc.line_count(), 3);
    assert_eq!(doc.line_of(0), 1);
    assert_eq!(doc.line_of(3), 2);
    assert_eq!(doc.revision(), 0);

    assert!(doc.apply(edit(0..0, "XY\n", sel(5, 2), EditKind::Paste)));
    assert_eq!(doc.text(), "XY\nab\ncd\n");
    assert_eq!(doc.revision(), 1);
    assert_eq!(doc.selection(), sel(5, 2));
    assert_eq!(doc.line_count(), 4);
    assert_eq!(doc.line_of(6), 3);
}

#[test]
fn typing_merges_into_one_step_and_restores_selection() {
    let mut doc = TextDoc::new("");
    doc.apply(edit(0..0, "a", sel(1, 1), EditKind::Typing));
    doc.apply(edit(1..1, "b", sel(2, 2), EditKind::Typing));
    doc.apply(edit(2..2, "\n", sel(3, 3), EditKind::Typing));
    assert_eq!(doc.text(), "ab\n");

    assert_eq!(doc.undo(), Some(sel(0, 0)));
    assert_eq!(doc.text(), "");
    assert_eq!(doc.undo(), None, "typing merged into one step");

    assert_eq!(doc.redo(), Some(sel(3, 3)));
    assert_eq!(doc.text(), "ab\n");
}

#[test]
fn typing_after_undo_or_redo_starts_new_step() {
    let mut doc = TextDoc::new("");
    doc.apply(edit(0..0, "a", sel(1, 1), EditKind::Typing));
    assert_eq!(doc.undo(), Some(sel(0, 0)));
    doc.apply(edit(0..0, "b", sel(1, 1), EditKind::Typing));
    assert_eq!(
        doc.undo(),
        Some(sel(0, 0)),
        "typing after undo is its own step"
    );
    assert_eq!(doc.text(), "");

    doc.apply(edit(0..0, "c", sel(1, 1), EditKind::Typing));
    assert_eq!(doc.redo(), None, "new edit leaves no stale redo entry");
    assert_eq!(doc.undo(), Some(sel(0, 0)));
    assert_eq!(doc.redo(), Some(sel(1, 1)));
    doc.apply(edit(1..1, "d", sel(2, 2), EditKind::Typing));
    assert_eq!(
        doc.undo(),
        Some(sel(1, 1)),
        "typing after redo is its own step"
    );
    assert_eq!(doc.text(), "c");
}

#[test]
fn typing_merges_non_append_rules_into_one_step() {
    let mut doc = TextDoc::new("");
    // 自动配对：插入 "()" 光标置中，再在中点插 "x"，两次提交合成一步。
    doc.apply(edit(0..0, "()", sel(1, 1), EditKind::Typing));
    doc.apply(edit(1..1, "x", sel(2, 2), EditKind::Typing));
    assert_eq!(doc.text(), "(x)");
    assert_eq!(doc.undo(), Some(sel(0, 0)));
    assert_eq!(doc.text(), "");
    assert_eq!(doc.redo(), Some(sel(2, 2)));
    assert_eq!(doc.text(), "(x)");
}

#[test]
fn typing_after_selection_move_starts_new_step() {
    let mut doc = TextDoc::new("abcd");
    doc.set_selection(sel(4, 4));
    doc.apply(edit(4..4, "X", sel(5, 5), EditKind::Typing));
    doc.set_selection(sel(0, 0));
    doc.apply(edit(0..0, "Y", sel(1, 1), EditKind::Typing));
    assert_eq!(doc.text(), "YabcdX");

    assert_eq!(doc.undo(), Some(sel(0, 0)));
    assert_eq!(doc.text(), "abcdX");
    assert_eq!(doc.undo(), Some(sel(4, 4)));
    assert_eq!(doc.text(), "abcd");
}

#[test]
fn backspace_and_delete_chains_merge_with_contiguous_ranges() {
    let mut doc = TextDoc::new("abcd");
    doc.set_selection(sel(4, 4));
    doc.apply(edit(3..4, "", sel(3, 3), EditKind::Deleting));
    doc.apply(edit(2..3, "", sel(2, 2), EditKind::Deleting));
    assert_eq!(doc.text(), "ab");
    assert_eq!(doc.undo(), Some(sel(4, 4)));
    assert_eq!(doc.text(), "abcd");
    assert_eq!(doc.redo(), Some(sel(2, 2)));
    assert_eq!(doc.text(), "ab");

    let mut doc = TextDoc::new("abcd");
    doc.set_selection(sel(1, 1));
    doc.apply(edit(1..2, "", sel(1, 1), EditKind::Deleting));
    doc.apply(edit(1..2, "", sel(1, 1), EditKind::Deleting));
    assert_eq!(doc.text(), "ad");
    assert_eq!(doc.undo(), Some(sel(1, 1)));
    assert_eq!(doc.text(), "abcd");
}

#[test]
fn ime_commits_are_never_merged_and_history_caps_at_limit() {
    let mut doc = TextDoc::new("seed");
    doc.set_selection(sel(4, 4));
    let mut inserted = String::from("seed");
    for _ in 0..105 {
        doc.apply(edit(
            inserted.len()..inserted.len(),
            "x",
            sel(inserted.len() + 1, inserted.len() + 1),
            EditKind::Ime,
        ));
        inserted.push('x');
    }
    assert_eq!(doc.text(), inserted);
    let mut undone = 0usize;
    while doc.undo().is_some() {
        undone += 1;
    }
    assert_eq!(undone, HISTORY_LIMIT);
    // 只保留最近 100 步：回到第 5 次 IME 提交之后。
    assert_eq!(doc.text().len(), 4 + 5);
}

#[test]
fn selection_replacement_then_typing_are_separate_steps() {
    let mut doc = TextDoc::new("ab");
    doc.set_selection(sel(0, 2));
    doc.apply(edit(0..2, "", sel(0, 0), EditKind::Deleting));
    doc.apply(edit(0..0, "c", sel(1, 1), EditKind::Typing));
    assert_eq!(doc.text(), "c");
    assert_eq!(doc.undo(), Some(sel(0, 0)));
    assert_eq!(doc.text(), "");
    assert_eq!(doc.undo(), Some(sel(0, 2)));
    assert_eq!(doc.text(), "ab");
}

#[test]
fn non_mergeable_edits_create_separate_steps_and_clear_redo() {
    let mut doc = TextDoc::new("");
    doc.apply(edit(0..0, "a", sel(1, 1), EditKind::Paste));
    doc.apply(edit(1..1, "b", sel(2, 2), EditKind::Paste));
    assert_eq!(doc.undo(), Some(sel(1, 1)));
    assert_eq!(doc.text(), "a");
    doc.apply(edit(0..0, "Z", sel(1, 1), EditKind::Format));
    assert_eq!(doc.text(), "Za");
    assert_eq!(doc.redo(), None, "new edit clears redo");
    assert_eq!(doc.undo(), Some(sel(1, 1)));
    assert_eq!(doc.text(), "a");
}

#[test]
fn undo_and_redo_restore_full_stack_order() {
    let mut doc = TextDoc::new("");
    doc.apply(edit(0..0, "a", sel(1, 1), EditKind::Paste));
    doc.apply(edit(1..1, "b", sel(2, 2), EditKind::Paste));
    assert_eq!(doc.undo(), Some(sel(1, 1)));
    assert_eq!(doc.undo(), Some(sel(0, 0)));
    assert_eq!(doc.text(), "");
    assert_eq!(doc.redo(), Some(sel(1, 1)));
    assert_eq!(doc.text(), "a");
    assert_eq!(doc.redo(), Some(sel(2, 2)));
    assert_eq!(doc.text(), "ab");
}

#[test]
fn invalid_ranges_and_selection_snap_to_utf8_boundaries() {
    let mut doc = TextDoc::new("你好");
    doc.set_selection(sel(2, 99));
    assert_eq!(doc.selection(), sel(0, 6));

    assert!(doc.apply(edit(1..2, "X", sel(0, 0), EditKind::Typing)));
    assert_eq!(doc.text(), "X你好");
    assert_eq!(doc.undo(), Some(sel(0, 6)));
    assert_eq!(doc.text(), "你好");
}

#[test]
fn noop_apply_only_updates_selection_without_revision_change() {
    let mut doc = TextDoc::new("abc");
    doc.set_selection(sel(0, 0));
    assert!(doc.apply(edit(1..1, "", sel(2, 2), EditKind::Typing)));
    assert_eq!(doc.text(), "abc");
    assert_eq!(doc.selection(), sel(2, 2));
    assert_eq!(doc.revision(), 0);
    assert!(!doc.apply(edit(1..1, "", sel(2, 2), EditKind::Typing)));
}

#[test]
fn crlf_lines_use_whole_document_line_numbers() {
    let mut doc = TextDoc::new("ab\r\ncd\n");
    assert_eq!(doc.line_count(), 3);
    assert_eq!(doc.line_of(0), 1);
    assert_eq!(doc.line_of(2), 1);
    assert_eq!(doc.line_of(4), 2);
    assert_eq!(doc.line_of(5), 2);
    assert_eq!(doc.line_of(7), 3);

    doc.apply(edit(0..0, "\n", sel(1, 1), EditKind::Typing));
    assert_eq!(doc.text(), "\nab\r\ncd\n");
    assert_eq!(doc.line_of(4), 2);
    assert_eq!(doc.line_of(5), 3);
}

#[test]
fn dirty_check_and_reset_clear_history() {
    let mut doc = TextDoc::new("abc");
    assert!(!doc.is_dirty_vs("abc"));
    doc.apply(edit(3..3, "d", sel(4, 4), EditKind::Typing));
    assert!(doc.is_dirty_vs("abc"));
    assert_eq!(doc.line_of(4), 1);

    doc.reset("xyz\n");
    assert_eq!(doc.text(), "xyz\n");
    assert_eq!(doc.selection(), sel(0, 0));
    assert_eq!(doc.undo(), None);
    assert_eq!(doc.redo(), None);
    assert_eq!(doc.line_count(), 2);
    assert!(!doc.is_dirty_vs("xyz\n"));
}
