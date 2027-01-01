//! `editor::model` 单元测试：行索引、边界与按词导航（旧 `EditorState` 撤销/选区测试
//! 已随接口删除，行为由 `text_doc_tests` 覆盖）。

use super::*;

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
fn clamp_pos_never_splits_multibyte_characters() {
    let text = "你好";
    assert_eq!(clamp_pos(text, 1), 0);
    assert_eq!(clamp_pos(text, 2), 0);
    assert_eq!(clamp_pos(text, 3), 3);
    assert_eq!(clamp_pos(text, 99), 6);
}
