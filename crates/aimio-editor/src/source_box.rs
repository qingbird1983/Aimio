//! 统一块级源码卡的文本编辑纯计算（Phase-29 M2）：选区钳制在块源区间内，
//! 产出 `TextEdit` 由 `TextDoc::apply` 原子提交（App 负责编排）。
//! 旧的块字段源码事务路径已停用，统一走本模块产出 `TextEdit`。

use std::ops::Range;

use aimio_markdown::document::{EditKind, SourceSelection};

use crate::TextEdit;

/// 统一换行：`\r\n` / `\r` → `\n`。
pub fn normalize_newlines(raw: &str) -> String {
    if raw.contains('\r') {
        raw.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        raw.to_owned()
    }
}

fn snap_in(text: &str, byte: usize, lo: usize, hi: usize) -> usize {
    let mut at = byte.clamp(lo, hi);
    while at > lo && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn clamp_range(text: &str, range: Range<usize>) -> Range<usize> {
    let lo = snap_in(text, range.start, 0, text.len());
    let hi = snap_in(text, range.end, lo, text.len());
    lo..hi
}

/// 把规范选区钳制到块源区间内（UTF-8 字符边界向字符起点吸附）。
pub fn clamp_selection(
    text: &str,
    range: Range<usize>,
    selection: SourceSelection,
) -> SourceSelection {
    let range = clamp_range(text, range);
    let selection = selection.snapped(text);
    SourceSelection::new(
        snap_in(text, selection.anchor, range.start, range.end),
        snap_in(text, selection.caret, range.start, range.end),
    )
}

fn prev_char(text: &str, at: usize, lo: usize) -> Option<usize> {
    if at <= lo {
        return None;
    }
    let mut prev = at - 1;
    while prev > lo && !text.is_char_boundary(prev) {
        prev -= 1;
    }
    (prev >= lo).then_some(prev)
}

fn next_char(text: &str, at: usize, hi: usize) -> Option<usize> {
    if at >= hi {
        return None;
    }
    let mut next = at + 1;
    while next < hi && !text.is_char_boundary(next) {
        next += 1;
    }
    Some(next)
}

/// 在源码卡内插入/替换选区：返回原子文本编辑（光标落插入文本之后）。
pub fn insert_edit(
    text: &str,
    range: Range<usize>,
    selection: SourceSelection,
    raw: &str,
    kind: EditKind,
) -> Option<TextEdit> {
    let insert = normalize_newlines(raw);
    let range = clamp_range(text, range);
    let selection = clamp_selection(text, range, selection);
    let target = selection.range();
    if target.is_empty() && insert.is_empty() {
        return None;
    }
    let caret = target.start + insert.len();
    Some(TextEdit::new(
        target,
        insert,
        SourceSelection::caret(caret),
        kind,
    ))
}

/// 删除当前选区（源码卡内非空选区）；无选区返回 `None`。
pub fn delete_selection_edit(
    text: &str,
    range: Range<usize>,
    selection: SourceSelection,
    kind: EditKind,
) -> Option<TextEdit> {
    let range = clamp_range(text, range);
    let selection = clamp_selection(text, range, selection);
    let target = selection.range();
    if target.is_empty() {
        return None;
    }
    Some(TextEdit::new(
        target.clone(),
        String::new(),
        SourceSelection::caret(target.start),
        kind,
    ))
}

/// 源码卡内退格：优先删选区，否则删光标前一个字符（不越过块源起点）。
pub fn backspace_edit(
    text: &str,
    range: Range<usize>,
    selection: SourceSelection,
) -> Option<TextEdit> {
    if let Some(edit) = delete_selection_edit(text, range.clone(), selection, EditKind::Deleting) {
        return Some(edit);
    }
    let range = clamp_range(text, range);
    let selection = clamp_selection(text, range.clone(), selection);
    let prev = prev_char(text, selection.caret, range.start)?;
    Some(TextEdit::new(
        prev..selection.caret,
        String::new(),
        SourceSelection::caret(prev),
        EditKind::Deleting,
    ))
}

/// 源码卡内删除键：优先删选区，否则删光标后一个字符（不越过块源终点）。
pub fn delete_edit(
    text: &str,
    range: Range<usize>,
    selection: SourceSelection,
) -> Option<TextEdit> {
    if let Some(edit) = delete_selection_edit(text, range.clone(), selection, EditKind::Deleting) {
        return Some(edit);
    }
    let range = clamp_range(text, range);
    let selection = clamp_selection(text, range.clone(), selection);
    let next = next_char(text, selection.caret, range.end)?;
    Some(TextEdit::new(
        selection.caret..next,
        String::new(),
        SourceSelection::caret(selection.caret),
        EditKind::Deleting,
    ))
}

/// 左右方向键：按 UTF-8 字符边界移动卡内光标。
pub fn move_horizontal(
    text: &str,
    range: Range<usize>,
    selection: SourceSelection,
    forward: bool,
    extend: bool,
) -> SourceSelection {
    let range = clamp_range(text, range);
    let selection = clamp_selection(text, range.clone(), selection);
    let caret = if forward {
        next_char(text, selection.caret, range.end).unwrap_or(selection.caret)
    } else {
        prev_char(text, selection.caret, range.start).unwrap_or(selection.caret)
    };
    if extend {
        SourceSelection::new(selection.anchor, caret)
    } else {
        SourceSelection::caret(caret)
    }
}

/// Home/End：移动到当前源码卡逻辑行的行首/行尾（钳制在块源区间内）。
pub fn move_line_edge(
    text: &str,
    range: Range<usize>,
    selection: SourceSelection,
    line: Range<usize>,
    end: bool,
    extend: bool,
) -> SourceSelection {
    let range = clamp_range(text, range);
    let selection = clamp_selection(text, range.clone(), selection);
    let raw = if end { line.end } else { line.start };
    let caret = clamp_selection(text, range, SourceSelection::caret(raw)).caret;
    if extend {
        SourceSelection::new(selection.anchor, caret)
    } else {
        SourceSelection::caret(caret)
    }
}

/// 源码卡内双击选词：按卡内源文本词边界返回选区。
pub fn word_selection(text: &str, range: Range<usize>, source: usize) -> SourceSelection {
    let range = clamp_range(text, range);
    let at = clamp_selection(text, range.clone(), SourceSelection::caret(source)).caret;
    let slice = &text[range.clone()];
    let word = aimio_markdown::query::word_range(slice, at - range.start);
    SourceSelection::new(range.start + word.start, range.start + word.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(anchor: usize, caret: usize) -> SourceSelection {
        SourceSelection::new(anchor, caret)
    }

    #[test]
    fn normalize_newlines_unifies_crlf_and_cr() {
        assert_eq!(normalize_newlines("a\r\nb\rc\n"), "a\nb\nc\n");
        assert_eq!(normalize_newlines("plain"), "plain");
    }

    #[test]
    fn edits_stay_inside_block_range_and_respect_char_boundaries() {
        let text = "甲abc乙";
        let block = 3..6;
        // 选区越界到块外时钳制到块源区间。
        let clamped = clamp_selection(text, block.clone(), sel(0, text.len()));
        assert_eq!(clamped, sel(3, 6));
        let edit = insert_edit(text, block.clone(), sel(5, 5), "X", EditKind::Typing).unwrap();
        assert_eq!(edit.range, 5..5);
        assert_eq!(edit.insert, "X");
        assert_eq!(edit.selection_after, SourceSelection::caret(6));

        let replace = insert_edit(text, block.clone(), sel(3, 5), "XY", EditKind::Typing).unwrap();
        assert_eq!(replace.range, 3..5);
        assert_eq!(replace.insert, "XY");
        assert_eq!(replace.selection_after, SourceSelection::caret(5));

        // 块首不能删到前一块，块尾不能删到后一块。
        assert!(backspace_edit(text, block.clone(), sel(3, 3)).is_none());
        assert!(delete_edit(text, block.clone(), sel(6, 6)).is_none());
        let back = backspace_edit(text, block.clone(), sel(5, 5)).unwrap();
        assert_eq!(back.range, 4..5);
        let forward = delete_edit(text, block.clone(), sel(5, 5)).unwrap();
        assert_eq!(forward.range, 5..6);
    }

    #[test]
    fn navigation_and_word_selection_stay_in_block() {
        let text = "头 hello 尾";
        let block = 3..10;
        assert_eq!(
            move_horizontal(text, block.clone(), sel(8, 8), false, false).caret,
            7
        );
        assert_eq!(
            move_horizontal(text, block.clone(), sel(8, 8), true, true),
            sel(8, 9)
        );
        assert_eq!(
            move_line_edge(text, block.clone(), sel(5, 5), 0..text.len(), true, false).caret,
            10
        );
        let word = word_selection(text, block, 8);
        assert_eq!(word.range(), 4..9);
    }
}
