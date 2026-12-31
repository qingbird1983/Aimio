//! `editor::model` 单元测试（拆出自 model.rs 以守住 600 行上限）。

use super::*;

fn state_with(text: &str) -> (String, EditorState) {
    let mut state = EditorState::default();
    state.reset(text);
    (text.to_owned(), state)
}

#[test]
fn line_index_handles_trailing_newline_and_positions() {
    let index = LineIndex::new("ab\ncd\n");
    assert_eq!(index.count(), 3);
    assert_eq!(index.line_range(0), 0..2);
    assert_eq!(index.line_range(1), 3..5);
    assert_eq!(index.line_range(2), 6..6);
    assert_eq!(index.line_of(0), 0);
    assert_eq!(index.line_of(2), 0);
    assert_eq!(index.line_of(3), 1);
    assert_eq!(index.line_of(6), 2);
    let empty = LineIndex::new("");
    assert_eq!(empty.count(), 1);
    assert_eq!(empty.line_range(0), 0..0);
}

#[test]
fn typing_merges_into_one_undo_step_and_undo_redo_restore_cursor() {
    let (mut text, mut state) = state_with("");
    state.replace(&mut text, 0..0, "a", Join::Typing);
    state.replace(&mut text, 1..1, "b", Join::Typing);
    state.replace(&mut text, 2..2, "\n", Join::Typing);
    assert_eq!(text, "ab\n");
    assert_eq!(state.cursor, Cursor::at(3));
    assert!(state.undo(&mut text));
    assert_eq!(text, "");
    assert_eq!(state.cursor, Cursor::at(0));
    assert!(!state.undo(&mut text), "typing merged into one step");
    assert!(state.redo(&mut text));
    assert_eq!(text, "ab\n");
    assert_eq!(state.cursor, Cursor::at(3));
}

#[test]
fn undo_and_redo_commands_request_caret_follow() {
    let (mut text, mut state) = state_with("");
    state.replace(&mut text, 0..0, "a", Join::Typing);
    state.follow = false;
    assert!(state.undo(&mut text));
    assert!(state.follow, "undo must scroll the caret into view");
    state.follow = false;
    assert!(state.redo(&mut text));
    assert!(state.follow, "redo must scroll the caret into view");
}

#[test]
fn deleting_merges_backspace_and_delete_chains() {
    let (mut text, mut state) = state_with("abcd");
    state.select(2..2);
    state.replace(&mut text, 1..2, "", Join::Deleting); // bac? -> "acd"
    state.replace(&mut text, 0..1, "", Join::Deleting);
    assert_eq!(text, "cd");
    assert!(state.undo(&mut text));
    assert_eq!(text, "abcd");
    assert!(state.redo(&mut text));
    assert_eq!(text, "cd");

    let (mut text, mut state) = state_with("abcd");
    state.select(1..1);
    state.replace(&mut text, 1..2, "", Join::Deleting); // "acd"
    state.replace(&mut text, 1..2, "", Join::Deleting); // "ad"
    assert_eq!(text, "ad");
    assert!(state.undo(&mut text));
    assert_eq!(text, "abcd");
}

#[test]
fn paste_never_merges_and_clears_redo() {
    let (mut text, mut state) = state_with("");
    state.replace(&mut text, 0..0, "a", Join::Typing);
    state.replace(&mut text, 1..1, "b", Join::Typing);
    assert!(state.undo(&mut text));
    assert_eq!(text, "");
    state.replace(&mut text, 0..0, "XY", Join::Never);
    assert_eq!(text, "XY");
    assert!(!state.redo(&mut text), "new edit clears redo");
    assert!(state.undo(&mut text));
    assert_eq!(text, "");
    assert!(state.redo(&mut text));
    assert_eq!(text, "XY");
}

#[test]
fn group_undo_restores_multiple_edits() {
    let (mut text, mut state) = state_with("a\nb\nc");
    let edits = vec![
        TextPatch {
            start: 0,
            before: String::new(),
            after: "  ".to_owned(),
        },
        TextPatch {
            start: 2,
            before: String::new(),
            after: "  ".to_owned(),
        },
    ];
    assert!(state.replace_group(&mut text, edits, Cursor::at(11)));
    assert_eq!(text, "  a\n  b\nc");
    assert!(state.undo(&mut text));
    assert_eq!(text, "a\nb\nc");
    assert!(state.redo(&mut text));
    assert_eq!(text, "  a\n  b\nc");
}

#[test]
fn indent_single_caret_inserts_four_spaces() {
    let (mut text, mut state) = state_with("ab");
    state.select(1..1);
    assert!(state.indent(&mut text));
    assert_eq!(text, "a    b");
    assert_eq!(state.cursor, Cursor::at(5));
}

#[test]
fn indent_multi_line_selection_shifts_lines_and_keeps_selection() {
    let (mut text, mut state) = state_with("a\n\nb\nc");
    state.select(0..4); // "a\n\nb"
    assert!(state.indent(&mut text));
    assert_eq!(text, "    a\n\n    b\nc");
    assert_eq!(&text[state.cursor.selection()], "    a\n\n    b");
    assert!(state.undo(&mut text));
    assert_eq!(text, "a\n\nb\nc");
}

#[test]
fn outdent_removes_up_to_four_spaces_or_one_tab() {
    let (mut text, mut state) = state_with("      a\n\tb\n  c");
    state.select(0..text.len());
    assert!(state.outdent(&mut text));
    assert_eq!(text, "  a\nb\nc");
    assert!(state.undo(&mut text));
    assert_eq!(text, "      a\n\tb\n  c");
}

#[test]
fn single_line_selection_indents_whole_line_without_losing_text() {
    let (mut text, mut state) = state_with("hello");
    state.select(2..4); // "ll"
    assert!(state.indent(&mut text));
    assert_eq!(text, "    hello");
    assert_eq!(&text[state.cursor.selection()], "ll");
}

#[test]
fn outdent_without_indent_does_nothing() {
    let (mut text, mut state) = state_with("abc");
    state.select(1..1);
    assert!(!state.outdent(&mut text));
    assert_eq!(text, "abc");
    assert_eq!(state.cursor, Cursor::at(1));
}

#[test]
fn reset_and_invalidate_clear_history_and_clamp_cursor() {
    let (mut text, mut state) = state_with("abc");
    state.replace(&mut text, 3..3, "d", Join::Never);
    state.select(1..99);
    state.invalidate(&text);
    assert_eq!(state.cursor.selection().end, 4);
    assert!(!state.undo(&mut text), "invalidate clears history");

    state.reset("xyz");
    assert_eq!(state.cursor, Cursor::at(0));
}

#[test]
fn multiline_outdent_maps_selection_to_shifted_coordinates() {
    // 审计 45 附录：多行反缩进后选区坐标按原位置 + 累计删除量映射（此前错位）。
    let (mut text, mut state) = state_with("    a\n    b\n    c\n");
    let original_len = text.len();
    state.select(0..original_len);
    assert!(state.outdent(&mut text));
    assert_eq!(text, "a\nb\nc\n");
    assert_eq!(
        state.cursor.selection(),
        0..text.len(),
        "selection end maps to shifted text end"
    );
    // 部分选区（第 2~3 行）：端点随各行缩进删除左移。
    let (mut text, mut state) = state_with("    a\n    b\n    c\n");
    let start = "    a\n".len() + 4; // 第二行内容起点前（行首）
    state.select(start..text.len());
    assert!(state.outdent(&mut text));
    assert_eq!(text, "    a\nb\nc\n");
    assert_eq!(state.cursor.selection(), "    a\n".len()..text.len());
}

#[test]
fn crlf_line_ranges_exclude_carriage_return_and_boundaries_skip_pair() {
    // 审计 45·6：CRLF 的 `\r` 不属于行内容，左右移动把 `\r\n` 当一个边界单元。
    let index = LineIndex::new("abc\r\ndef\r\n");
    assert_eq!(index.count(), 3);
    assert_eq!(index.line_range(0), 0..3);
    assert_eq!(index.line_range(1), 5..8);
    assert_eq!(index.line_range(2), 10..10);
    let text = "abc\r\ndef";
    assert_eq!(next_boundary(text, 3), 5, "right from line end skips CRLF");
    assert_eq!(prev_boundary(text, 5), 3, "left from line start skips CRLF");
    assert_eq!(
        prev_boundary(text, 4),
        3,
        "middle position backs before CRLF"
    );
    assert_eq!(
        next_boundary(text, 4),
        5,
        "middle position advances past CRLF"
    );
}

#[test]
fn boundaries_and_word_moves() {
    let text = "中文 abc_def  !";
    assert_eq!(next_boundary(text, 0), 3);
    assert_eq!(prev_boundary(text, 3), 0);
    assert_eq!(word_right(text, 0), 6);
    assert_eq!(word_right(text, 3), 6);
    assert_eq!(word_right(text, 6), 14);
    assert_eq!(word_right(text, 14), 17);
    assert_eq!(word_left(text, 14), 7);
    assert_eq!(word_left(text, 7), 0);
    assert_eq!(word_left(text, 4), 0);
    assert_eq!(word_left(text, 17), 16);
    assert_eq!(word_left(text, 16), 7);
}

#[test]
fn multibyte_replace_never_splits_characters() {
    let (mut text, mut state) = state_with("你好");
    state.select(1..1); // not a char boundary -> clamped to 0
    state.cursor.clamp(&text);
    assert_eq!(state.cursor.caret, 0);
    assert!(state.replace(&mut text, 0..6, "您好", Join::Never));
    assert_eq!(text, "您好");
}
