//! 源码编辑器文本模型（纯逻辑，无 UI 依赖）：行索引、光标选区、编辑操作、撤销栈、缩进命令。
//!
//! 文本真源仍是 `App.editor: String`；本模块操作 `&mut String` + [`EditorState`]，每次成功编辑
//! `rev += 1` 让排版/着色缓存失效。撤销组里的 [`TextEdit::start`] 始终是**编辑前文本**的字节位置；
//! 正向应用从后往前、逆向从前往后（见 [`apply`]）。

use std::collections::VecDeque;
use std::ops::Range;

use crate::editor::highlight::Highlights;
use crate::editor::layout::Layout;

/// Tab / Shift+Tab 的缩进单位（4 空格；所有者 grilling 定）。
pub(crate) const INDENT: &str = "    ";
const HISTORY_LIMIT: usize = 100;

pub(crate) fn clamp_pos(text: &str, pos: usize) -> usize {
    let mut pos = pos.min(text.len());
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

fn clamp_range(text: &str, range: Range<usize>) -> Range<usize> {
    let start = clamp_pos(text, range.start);
    let end = clamp_pos(text, range.end.max(range.start));
    start..end.max(start)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Cursor {
    pub anchor: usize,
    pub caret: usize,
}

impl Cursor {
    pub(crate) fn at(pos: usize) -> Self {
        Self {
            anchor: pos,
            caret: pos,
        }
    }
    pub(crate) fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    pub(crate) fn has_selection(&self) -> bool {
        self.anchor != self.caret
    }
    pub(crate) fn clamp(&mut self, text: &str) {
        self.anchor = clamp_pos(text, self.anchor);
        self.caret = clamp_pos(text, self.caret);
    }
}

/// 逻辑行偏移表：`starts[i]` = 第 i 行起始字节；末尾空行也占一行（`"a\n"` 有 2 行）。
#[derive(Debug, Clone)]
pub(crate) struct LineIndex {
    starts: Vec<usize>,
    len: usize,
}

impl Default for LineIndex {
    fn default() -> Self {
        Self {
            starts: vec![0],
            len: 0,
        }
    }
}

impl LineIndex {
    pub(crate) fn new(text: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(
            text.bytes()
                .enumerate()
                .filter_map(|(at, byte)| (byte == b'\n').then_some(at + 1)),
        );
        Self {
            starts,
            len: text.len(),
        }
    }
    pub(crate) fn count(&self) -> usize {
        self.starts.len().max(1)
    }
    pub(crate) fn start_of(&self, line: usize) -> usize {
        self.starts
            .get(line)
            .copied()
            .unwrap_or(self.len)
            .min(self.len)
    }
    pub(crate) fn line_of(&self, pos: usize) -> usize {
        self.starts
            .partition_point(|&start| start <= pos)
            .saturating_sub(1)
    }
    /// 逻辑行范围（不含换行符）。
    pub(crate) fn line_range(&self, line: usize) -> Range<usize> {
        let start = self.start_of(line);
        let end = self
            .starts
            .get(line + 1)
            .map(|&next| next.saturating_sub(1))
            .unwrap_or(self.len)
            .max(start);
        start..end
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Join {
    Typing,
    Deleting,
    Never,
}

#[derive(Debug, Clone)]
pub(crate) struct TextEdit {
    /// 编辑前文本中的起始字节。
    pub start: usize,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone)]
pub(crate) struct EditGroup {
    pub edits: Vec<TextEdit>,
    pub cursor_before: Cursor,
    pub cursor_after: Cursor,
    pub join: Join,
}

#[derive(Default)]
struct History {
    undo: VecDeque<EditGroup>,
    redo: Vec<EditGroup>,
}
impl History {
    fn push(&mut self, group: EditGroup) {
        self.redo.clear();
        if group.join != Join::Never
            && let Some(last) = self.undo.back_mut()
            && last.join == group.join
            && try_merge(last, &group)
        {
            return;
        }
        self.undo.push_back(group);
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.pop_front();
        }
    }
}

/// 合并连续输入/删除：同一类、单编辑、位置相邻。
fn try_merge(last: &mut EditGroup, new: &EditGroup) -> bool {
    if last.edits.len() != 1 || new.edits.len() != 1 {
        return false;
    }
    let (Some(old), Some(fresh)) = (last.edits.first(), new.edits.first()) else {
        return false;
    };
    let merged = match last.join {
        Join::Typing => {
            old.before.is_empty()
                && fresh.before.is_empty()
                && fresh.start == old.start + old.after.len()
        }
        Join::Deleting => {
            old.after.is_empty()
                && fresh.after.is_empty()
                && !old.before.is_empty()
                && !fresh.before.is_empty()
                && (fresh.start + fresh.before.len() == old.start // 向前（Backspace）
                    || fresh.start == old.start) // 向后（Delete）
        }
        Join::Never => false,
    };
    if !merged {
        return false;
    }
    let old = &mut last.edits[0];
    let fresh = &new.edits[0];
    match last.join {
        Join::Typing => old.after.push_str(&fresh.after),
        Join::Deleting if fresh.start < old.start => {
            // 向前删除：before = 新删段 + 旧删段；start 移到最前。
            let mut before = fresh.before.clone();
            before.push_str(&old.before);
            old.before = before;
            old.start = fresh.start;
        }
        Join::Deleting => old.before.push_str(&fresh.before),
        Join::Never => unreachable!(),
    }
    last.cursor_after = new.cursor_after;
    true
}

/// 应用一组编辑：正向从后往前；逆向从前往后（位置以编辑前文本计，前后编辑互不影响）。
pub(crate) fn apply(text: &mut String, edits: &[TextEdit], forward: bool) {
    if forward {
        for edit in edits.iter().rev() {
            let end = edit.start + edit.before.len();
            text.replace_range(edit.start..end, &edit.after);
        }
    } else {
        for edit in edits {
            let end = edit.start + edit.after.len();
            text.replace_range(edit.start..end, &edit.before);
        }
    }
}

#[derive(Default)]
pub(crate) struct EditorState {
    pub(crate) cursor: Cursor,
    history: History,
    pub(crate) rev: u64,
    index: LineIndex,
    index_rev: u64,
    pub(crate) focused: bool,
    pub(crate) readonly: bool,
    pub(crate) dragging: bool,
    pub(crate) drag_anchor: Option<usize>,
    /// 上下移动保留的目标列 x（相对文本列起点）；其它光标操作清空。
    pub(crate) preferred_x: Option<f32>,
    pub(crate) scroll_top: bool,
    /// 下一帧把光标滚入视口（输入/移动后置位；滚轮滚动不置位，避免打架）。
    pub(crate) follow: bool,
    pub(crate) layout: Option<Layout>,
    pub(crate) highlights: Highlights,
}

impl EditorState {
    fn bump(&mut self) {
        self.rev = self.rev.wrapping_add(1);
        self.layout = None;
        self.preferred_x = None;
        self.follow = true;
    }

    fn ensure_index(&mut self, text: &str) {
        if self.index_rev != self.rev {
            self.index = LineIndex::new(text);
            self.index_rev = self.rev;
        }
    }

    pub(crate) fn sync(&mut self, text: &str) {
        self.ensure_index(text);
        let rev = self.rev;
        self.highlights.sync(text, &self.index, rev);
    }

    pub(crate) fn line_count(&mut self, text: &str) -> usize {
        self.ensure_index(text);
        self.index.count()
    }

    pub(crate) fn record(
        &mut self,
        edits: Vec<TextEdit>,
        cursor_before: Cursor,
        cursor_after: Cursor,
        join: Join,
    ) {
        self.history.push(EditGroup {
            edits,
            cursor_before,
            cursor_after,
            join,
        });
        self.bump();
        self.cursor = cursor_after;
    }

    pub(crate) fn replace(
        &mut self,
        text: &mut String,
        range: Range<usize>,
        with: &str,
        join: Join,
    ) -> bool {
        let range = clamp_range(text, range);
        if text.get(range.clone()) == Some(with) {
            return false;
        }
        let mut cursor_before = self.cursor;
        cursor_before.clamp(text);
        let before = text[range.clone()].to_owned();
        text.replace_range(range.clone(), with);
        let cursor_after = Cursor::at(range.start + with.len());
        self.record(
            vec![TextEdit {
                start: range.start,
                before,
                after: with.to_owned(),
            }],
            cursor_before,
            cursor_after,
            join,
        );
        true
    }

    pub(crate) fn replace_group(
        &mut self,
        text: &mut String,
        edits: Vec<TextEdit>,
        cursor_after: Cursor,
    ) -> bool {
        if edits.is_empty() {
            return false;
        }
        let mut cursor_before = self.cursor;
        cursor_before.clamp(text);
        apply(text, &edits, true);
        self.record(edits, cursor_before, cursor_after, Join::Never);
        self.cursor.clamp(text);
        true
    }

    #[rustfmt::skip]
    pub(crate) fn can_undo(&self) -> bool { !self.history.undo.is_empty() }
    #[rustfmt::skip]
    pub(crate) fn can_redo(&self) -> bool { !self.history.redo.is_empty() }

    pub(crate) fn undo(&mut self, text: &mut String) -> bool {
        let Some(group) = self.history.undo.pop_back() else {
            return false;
        };
        apply(text, &group.edits, false);
        self.history.redo.push(group.clone());
        self.cursor = group.cursor_before;
        self.cursor.clamp(text);
        self.bump();
        true
    }

    pub(crate) fn redo(&mut self, text: &mut String) -> bool {
        let Some(group) = self.history.redo.pop() else {
            return false;
        };
        apply(text, &group.edits, true);
        self.cursor = group.cursor_after;
        self.cursor.clamp(text);
        self.history.undo.push_back(group);
        self.bump();
        true
    }

    pub(crate) fn select(&mut self, range: Range<usize>) {
        self.cursor = Cursor {
            anchor: range.start,
            caret: range.end,
        };
        self.preferred_x = None;
    }

    /// `pos` 所在逻辑行的字节范围（不含换行符）；Home/End、双击三击选行用。
    pub(crate) fn logical_line(&mut self, text: &str, pos: usize) -> Range<usize> {
        self.ensure_index(text);
        let line = self.index.line_of(pos.min(text.len()));
        self.index.line_range(line)
    }

    pub(crate) fn reset(&mut self, text: &str) {
        self.cursor = Cursor::at(0);
        self.history = History::default();
        self.rev = self.rev.wrapping_add(1);
        self.index = LineIndex::new(text);
        self.index_rev = self.rev;
        self.layout = None;
        self.highlights.reset();
        self.focused = false;
        self.dragging = false;
        self.drag_anchor = None;
        self.preferred_x = None;
    }

    pub(crate) fn invalidate(&mut self, text: &str) {
        self.cursor.clamp(text);
        self.history = History::default();
        self.rev = self.rev.wrapping_add(1);
        self.index = LineIndex::new(text);
        self.index_rev = self.rev;
        self.layout = None;
        self.highlights.reset();
    }

    /// 受影响逻辑行（缩进/反缩进共用）：非空选区覆盖的行；空选区返回 `None`。
    fn selected_lines(&mut self, text: &str) -> Option<(usize, usize)> {
        let selection = self.cursor.selection();
        if !self.cursor.has_selection() {
            return None;
        }
        self.ensure_index(text);
        let first = self.index.line_of(selection.start);
        let mut last = self.index.line_of(selection.end);
        if last > first && selection.end == self.index.start_of(last) {
            last -= 1;
        }
        Some((first, last))
    }

    pub(crate) fn indent(&mut self, text: &mut String) -> bool {
        self.cursor.clamp(text);
        let (Some((first, last)), _) = (self.selected_lines(text), ()) else {
            let caret = self.cursor.caret;
            return self.replace(text, caret..caret, INDENT, Join::Never);
        };
        let selection = self.cursor.selection();
        let mut edits = Vec::new();
        for line in first..=last {
            let start = self.index.start_of(line);
            let range = self.index.line_range(line);
            if range.is_empty() {
                continue;
            }
            edits.push(TextEdit {
                start,
                before: String::new(),
                after: INDENT.to_owned(),
            });
        }
        if edits.is_empty() {
            return false;
        }
        let shift = |pos: usize| -> usize {
            let added: usize = edits
                .iter()
                .filter(|edit| edit.start < pos)
                .map(|edit| edit.after.len())
                .sum();
            pos + added
        };
        let (start, end) = (shift(selection.start), shift(selection.end));
        let cursor_after = if self.cursor.anchor <= self.cursor.caret {
            Cursor {
                anchor: start,
                caret: end,
            }
        } else {
            Cursor {
                anchor: end,
                caret: start,
            }
        };
        self.replace_group(text, edits, cursor_after)
    }

    pub(crate) fn outdent(&mut self, text: &mut String) -> bool {
        self.cursor.clamp(text);
        self.ensure_index(text);
        let selection = self.cursor.selection();
        let (first, last) = match self.selected_lines(text) {
            Some(lines) => lines,
            None => {
                let line = self.index.line_of(self.cursor.caret);
                (line, line)
            }
        };
        let mut edits = Vec::new();
        for line in first..=last {
            let start = self.index.start_of(line);
            let range = self.index.line_range(line);
            let line_text = &text[range.clone()];
            let remove = if line_text.starts_with('\t') {
                1
            } else {
                line_text.bytes().take_while(|&b| b == b' ').count().min(4)
            };
            if remove == 0 {
                continue;
            }
            edits.push(TextEdit {
                start,
                before: line_text[..remove].to_owned(),
                after: String::new(),
            });
        }
        if edits.is_empty() {
            return false;
        }
        let shift = |pos: usize| -> usize {
            let mut out = pos;
            for edit in &edits {
                let end = edit.start + edit.before.len();
                if out >= end {
                    out -= edit.before.len();
                } else if out > edit.start {
                    out = edit.start;
                }
            }
            out
        };
        let (start, end) = (shift(selection.start), shift(selection.end));
        let cursor_after = if !self.cursor.has_selection() {
            Cursor::at(shift(self.cursor.caret))
        } else if self.cursor.anchor <= self.cursor.caret {
            Cursor {
                anchor: start,
                caret: end,
            }
        } else {
            Cursor {
                anchor: end,
                caret: start,
            }
        };
        self.replace_group(text, edits, cursor_after)
    }
}

/// 前后字符边界（按 Unicode 标量边界；不额外拆/合组合字符簇）。
pub(crate) fn prev_boundary(text: &str, pos: usize) -> usize {
    let pos = clamp_pos(text, pos);
    if pos == 0 {
        return 0;
    }
    let mut prev = pos - 1;
    while prev > 0 && !text.is_char_boundary(prev) {
        prev -= 1;
    }
    prev
}

pub(crate) fn next_boundary(text: &str, pos: usize) -> usize {
    let pos = clamp_pos(text, pos);
    if pos >= text.len() {
        return text.len();
    }
    let mut next = pos + 1;
    while next < text.len() && !text.is_char_boundary(next) {
        next += 1;
    }
    next
}

fn word_class(ch: char) -> u8 {
    if ch.is_whitespace() {
        0
    } else if ch.is_alphanumeric() || ch == '_' {
        1
    } else {
        2
    }
}

/// 词左（Ctrl+Left）：跳过空白，再越过一类词字符。
pub(crate) fn word_left(text: &str, pos: usize) -> usize {
    let mut pos = clamp_pos(text, pos);
    let before = |pos: usize| text[..pos].chars().next_back();
    while let Some(ch) = before(pos) {
        if !ch.is_whitespace() {
            break;
        }
        pos -= ch.len_utf8();
    }
    let Some(class) = before(pos).map(word_class).filter(|&c| c != 0) else {
        return pos;
    };
    while let Some(ch) = before(pos) {
        if word_class(ch) != class {
            break;
        }
        pos -= ch.len_utf8();
    }
    pos
}

pub(crate) fn word_right(text: &str, pos: usize) -> usize {
    let mut pos = clamp_pos(text, pos);
    for ch in text[pos..].chars() {
        pos += ch.len_utf8();
        if !ch.is_whitespace() {
            break;
        }
    }
    let rest = &text[pos..];
    let Some(class) = rest.chars().next().map(word_class).filter(|&c| c != 0) else {
        return pos;
    };
    for ch in rest.chars() {
        if word_class(ch) != class {
            break;
        }
        pos += ch.len_utf8();
    }
    pos
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
