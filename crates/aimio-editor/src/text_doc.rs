//! 统一文本内核（Phase-29 M2）：源码文本、行索引、选区与撤销历史的唯一可变真源。
//!
//! `TextDoc` 只保存源文本与编辑状态，不依赖任何 UI；源码页与展开源码块共用同一实例。
//! 编辑以 [`TextEdit`] 原子提交，撤销历史按文本补丁逆操作并保留选区恢复与合并分组。

use std::ops::Range;

use aimio_markdown::document::EditKind;

use crate::SourceSelection;
use crate::model::{LineIndex, clamp_pos};

const HISTORY_LIMIT: usize = 100;

/// 一次原子文本提交：替换 `range` 为 `insert`，并指定提交后的规范选区。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEdit {
    pub range: Range<usize>,
    pub insert: String,
    pub selection_after: SourceSelection,
    pub kind: EditKind,
}

impl TextEdit {
    pub fn new(
        range: Range<usize>,
        insert: impl Into<String>,
        selection_after: SourceSelection,
        kind: EditKind,
    ) -> Self {
        Self {
            range,
            insert: insert.into(),
            selection_after,
            kind,
        }
    }
}

#[derive(Clone)]
struct Step {
    start: usize,
    removed: String,
    inserted: String,
    selection_before: SourceSelection,
    selection_after: SourceSelection,
    kind: EditKind,
}

impl Step {
    fn bytes(&self) -> usize {
        self.removed.len() + self.inserted.len()
    }
}

#[derive(Default)]
struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    undo_bytes: usize,
}

impl History {
    fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.undo_bytes = 0;
    }

    fn push(&mut self, step: Step) {
        self.redo.clear();
        if self.try_merge(&step) {
            return;
        }
        self.push_undo_raw(step);
    }

    fn push_undo_raw(&mut self, step: Step) {
        self.undo_bytes += step.bytes();
        self.undo.push(step);
        while self.undo.len() > HISTORY_LIMIT {
            if let Some(dropped) = self.undo.first() {
                self.undo_bytes = self.undo_bytes.saturating_sub(dropped.bytes());
            }
            self.undo.remove(0);
        }
    }

    fn try_merge(&mut self, fresh: &Step) -> bool {
        let Some(last) = self.undo.last_mut() else {
            return false;
        };
        if !fresh.kind.mergeable()
            || last.kind != fresh.kind
            || last.selection_after != fresh.selection_before
        {
            return false;
        }
        match fresh.kind {
            EditKind::Typing => {
                if !last.removed.is_empty()
                    || !fresh.removed.is_empty()
                    || fresh.start != last.start + last.inserted.len()
                {
                    return false;
                }
                let added = fresh.inserted.len();
                last.inserted.push_str(&fresh.inserted);
                last.selection_after = fresh.selection_after;
                self.undo_bytes += added;
                true
            }
            EditKind::Deleting => {
                if !last.inserted.is_empty()
                    || !fresh.inserted.is_empty()
                    || last.removed.is_empty()
                    || fresh.removed.is_empty()
                {
                    return false;
                }
                if fresh.start + fresh.removed.len() == last.start {
                    // 连续 Backspace：新删除段位于旧段之前。
                    let mut removed = fresh.removed.clone();
                    removed.push_str(&last.removed);
                    last.removed = removed;
                    last.start = fresh.start;
                } else if fresh.start == last.start {
                    // 连续 Delete：新删除段接在旧段之后。
                    last.removed.push_str(&fresh.removed);
                } else {
                    return false;
                }
                last.selection_after = fresh.selection_after;
                self.undo_bytes += fresh.removed.len();
                true
            }
            _ => false,
        }
    }
}

#[derive(Default)]
pub struct TextDoc {
    text: String,
    line_index: LineIndex,
    revision: u64,
    selection: SourceSelection,
    history: History,
}

impl TextDoc {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let line_index = LineIndex::new(&text);
        Self {
            text,
            line_index,
            revision: 0,
            selection: SourceSelection::default(),
            history: History::default(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn selection(&self) -> SourceSelection {
        self.selection
    }

    /// 设置规范选区；越界/非字符边界吸附到左侧字符边界。
    pub fn set_selection(&mut self, selection: SourceSelection) {
        self.selection = selection.snapped(&self.text);
    }

    /// 原子提交：替换字节范围、合并撤销组、更新选区；返回文档或选区是否改变。
    pub fn apply(&mut self, edit: TextEdit) -> bool {
        let range = clamp_range(&self.text, edit.range);
        let before_selection = self.selection.snapped(&self.text);
        let removed = self.text[range.clone()].to_owned();
        if removed == edit.insert {
            let before = self.selection;
            self.set_selection(edit.selection_after);
            return self.selection != before;
        }
        self.text.replace_range(range.clone(), &edit.insert);
        let selection_after = edit.selection_after.snapped(&self.text);
        self.line_index = LineIndex::new(&self.text);
        self.revision = self.revision.wrapping_add(1);
        self.history.push(Step {
            start: range.start,
            removed,
            inserted: edit.insert,
            selection_before: before_selection,
            selection_after,
            kind: edit.kind,
        });
        self.selection = selection_after;
        true
    }

    pub fn undo(&mut self) -> Option<SourceSelection> {
        let step = self.history.undo.pop()?;
        self.history.undo_bytes = self.history.undo_bytes.saturating_sub(step.bytes());
        let range = step.start..step.start + step.inserted.len();
        if self.text.get(range.clone()) == Some(step.inserted.as_str()) {
            self.text.replace_range(range, &step.removed);
        }
        self.line_index = LineIndex::new(&self.text);
        self.revision = self.revision.wrapping_add(1);
        self.selection = step.selection_before.snapped(&self.text);
        let restored = self.selection;
        self.history.redo.push(step);
        Some(restored)
    }

    pub fn redo(&mut self) -> Option<SourceSelection> {
        let step = self.history.redo.pop()?;
        let range = step.start..step.start + step.removed.len();
        if self.text.get(range.clone()) == Some(step.removed.as_str()) {
            self.text.replace_range(range, &step.inserted);
        }
        self.line_index = LineIndex::new(&self.text);
        self.revision = self.revision.wrapping_add(1);
        self.selection = step.selection_after.snapped(&self.text);
        let restored = self.selection;
        self.history.push_undo_raw(step);
        Some(restored)
    }

    pub fn is_dirty_vs(&self, baseline: &str) -> bool {
        self.text != baseline
    }

    /// 源字节所在逻辑行号（1 起，整篇口径）。
    pub fn line_of(&self, byte: usize) -> usize {
        let byte = clamp_pos(&self.text, byte);
        self.line_index.line_of(byte) + 1
    }

    pub fn line_count(&self) -> usize {
        self.line_index.count()
    }

    /// 外部装载/切换文档：替换文本、清空历史并把选区重置到文首。
    pub fn reset(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.line_index = LineIndex::new(&self.text);
        self.revision = self.revision.wrapping_add(1);
        self.selection = SourceSelection::default();
        self.history.clear();
    }
}

fn clamp_range(text: &str, range: Range<usize>) -> Range<usize> {
    let start = clamp_pos(text, range.start);
    let end = clamp_pos(text, range.end).max(start);
    start..end
}

#[cfg(test)]
#[path = "text_doc_tests.rs"]
mod tests;
