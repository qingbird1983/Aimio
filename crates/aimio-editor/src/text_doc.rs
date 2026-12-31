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
struct Patch {
    start: usize,
    removed: String,
    inserted: String,
}

#[derive(Clone)]
struct Step {
    edits: Vec<Patch>,
    selection_before: SourceSelection,
    selection_after: SourceSelection,
    kind: EditKind,
}

impl Step {
    fn bytes(&self) -> usize {
        self.edits
            .iter()
            .map(|edit| edit.removed.len() + edit.inserted.len())
            .sum()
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
            || last.edits.len() != 1
            || fresh.edits.len() != 1
        {
            return false;
        }
        let (Some(old), Some(new)) = (last.edits.first_mut(), fresh.edits.first()) else {
            return false;
        };
        match fresh.kind {
            EditKind::Typing => {
                if !old.removed.is_empty()
                    || !new.removed.is_empty()
                    || new.start != old.start + old.inserted.len()
                {
                    return false;
                }
                let added = new.inserted.len();
                old.inserted.push_str(&new.inserted);
                last.selection_after = fresh.selection_after;
                self.undo_bytes += added;
                true
            }
            EditKind::Deleting => {
                if !old.inserted.is_empty()
                    || !new.inserted.is_empty()
                    || old.removed.is_empty()
                    || new.removed.is_empty()
                {
                    return false;
                }
                if new.start + new.removed.len() == old.start {
                    // 连续 Backspace：新删除段位于旧段之前。
                    let mut removed = new.removed.clone();
                    removed.push_str(&old.removed);
                    old.removed = removed;
                    old.start = new.start;
                } else if new.start == old.start {
                    // 连续 Delete：新删除段接在旧段之后。
                    old.removed.push_str(&new.removed);
                } else {
                    return false;
                }
                last.selection_after = fresh.selection_after;
                self.undo_bytes += new.removed.len();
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
        self.apply_batch([(edit.range, edit.insert)], edit.selection_after, edit.kind)
    }

    /// 多个不重叠区间一次性提交为单步撤销（缩进/全量替换等）。
    pub fn apply_batch(
        &mut self,
        edits: impl IntoIterator<Item = (Range<usize>, String)>,
        selection_after: SourceSelection,
        kind: EditKind,
    ) -> bool {
        let before_selection = self.selection.snapped(&self.text);
        let mut patches: Vec<Patch> = edits
            .into_iter()
            .filter_map(|(range, insert)| {
                let range = clamp_range(&self.text, range);
                let removed = self.text[range.clone()].to_owned();
                (removed != insert).then_some(Patch {
                    start: range.start,
                    removed,
                    inserted: insert,
                })
            })
            .collect();
        patches.sort_by_key(|patch| patch.start);
        let mut sane: Vec<Patch> = Vec::with_capacity(patches.len());
        let mut end = 0usize;
        for patch in patches {
            if patch.start < end {
                continue;
            }
            end = patch.start + patch.removed.len();
            sane.push(patch);
        }
        if sane.is_empty() {
            let before = self.selection;
            self.set_selection(selection_after);
            return self.selection != before;
        }
        for patch in sane.iter().rev() {
            let end = patch.start + patch.removed.len();
            self.text.replace_range(patch.start..end, &patch.inserted);
        }
        let selection_after = selection_after.snapped(&self.text);
        self.line_index = LineIndex::new(&self.text);
        self.revision = self.revision.wrapping_add(1);
        self.history.push(Step {
            edits: sane,
            selection_before: before_selection,
            selection_after,
            kind,
        });
        self.selection = selection_after;
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }

    pub fn undo(&mut self) -> Option<SourceSelection> {
        let step = self.history.undo.pop()?;
        self.history.undo_bytes = self.history.undo_bytes.saturating_sub(step.bytes());
        for patch in &step.edits {
            let end = patch.start + patch.inserted.len();
            if self.text.get(patch.start..end) == Some(patch.inserted.as_str()) {
                self.text.replace_range(patch.start..end, &patch.removed);
            }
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
        for patch in step.edits.iter().rev() {
            let end = patch.start + patch.removed.len();
            if self.text.get(patch.start..end) == Some(patch.removed.as_str()) {
                self.text.replace_range(patch.start..end, &patch.inserted);
            }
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

    pub fn line_index(&self) -> &LineIndex {
        &self.line_index
    }

    /// `pos` 所在逻辑行的字节范围（不含行尾换行，CRLF 不含 `\r`）。
    pub fn logical_line(&self, pos: usize) -> Range<usize> {
        let pos = clamp_pos(&self.text, pos);
        self.line_index.line_range(self.line_index.line_of(pos))
    }

    /// 外部装载/切换文档：替换文本、清空历史并把选区重置到文首。
    pub fn reset(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.line_index = LineIndex::new(&self.text);
        self.revision = self.revision.wrapping_add(1);
        self.selection = SourceSelection::default();
        self.history.clear();
    }

    /// 外部改写：钳制原选区、清空历史但不强制回到文首。
    pub fn invalidate(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.line_index = LineIndex::new(&self.text);
        self.revision = self.revision.wrapping_add(1);
        self.selection = self.selection.snapped(&self.text);
        self.history.clear();
    }
}

/// 求新旧源文本的最小替换区间：公共 UTF-8 边界前缀/后缀，返回 `(start, old_end, new_end)`。
pub fn diff_bounds(old: &str, new: &str) -> (usize, usize, usize) {
    let old_bytes = old.as_bytes();
    let new_bytes = new.as_bytes();
    let mut prefix = 0usize;
    let max_prefix = old_bytes.len().min(new_bytes.len());
    while prefix < max_prefix && old_bytes[prefix] == new_bytes[prefix] {
        prefix += 1;
    }
    while prefix > 0 && (!old.is_char_boundary(prefix) || !new.is_char_boundary(prefix)) {
        prefix -= 1;
    }
    let mut suffix = 0usize;
    let max_suffix = (old_bytes.len() - prefix).min(new_bytes.len() - prefix);
    while suffix < max_suffix
        && old_bytes[old_bytes.len() - 1 - suffix] == new_bytes[new_bytes.len() - 1 - suffix]
    {
        suffix += 1;
    }
    while suffix > 0
        && (!old.is_char_boundary(old_bytes.len() - suffix)
            || !new.is_char_boundary(new_bytes.len() - suffix))
    {
        suffix -= 1;
    }
    (prefix, old_bytes.len() - suffix, new_bytes.len() - suffix)
}

fn clamp_range(text: &str, range: Range<usize>) -> Range<usize> {
    let start = clamp_pos(text, range.start);
    let end = clamp_pos(text, range.end).max(start);
    start..end
}

#[cfg(test)]
#[path = "text_doc_tests.rs"]
mod tests;
