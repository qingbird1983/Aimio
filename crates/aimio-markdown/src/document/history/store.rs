//! 撤销/重做历史存储与快照字节估算（自 `history/mod.rs` 外移控体量）。

use super::*;

pub const MAX_HISTORY_STEPS: usize = 100;
pub const MAX_HISTORY_BYTES: usize = 256 * 1024 * 1024;

struct Step {
    kind: EditKind,
    group: u64,
    /// undo 栈存变更前文档；redo 栈存变更后文档。
    doc: RichDoc,
    selection_before: DocSelection,
    selection_after: DocSelection,
    bytes: usize,
}

/// 撤销/重做历史（快照式；与 `RichEditor` 配合）。
#[derive(Default)]
pub struct History {
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    undo_bytes: usize,
    redo_bytes: usize,
    group: u64,
    merge_blocked: bool,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.undo_bytes = 0;
        self.redo_bytes = 0;
        self.group = self.group.wrapping_add(1);
        self.merge_blocked = false;
    }

    /// 手动断开连续合并组（UI 在光标移动/失焦/切文档时调用）。
    pub fn break_group(&mut self) {
        self.group = self.group.wrapping_add(1);
        self.merge_blocked = false;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_steps(&self) -> usize {
        self.undo.len()
    }

    pub(crate) fn record(
        &mut self,
        before_doc: &RichDoc,
        before_selection: &DocSelection,
        after_selection: &DocSelection,
        kind: EditKind,
    ) {
        let merge = !self.merge_blocked
            && kind.mergeable()
            && self.undo.back().is_some_and(|last| {
                last.kind == kind
                    && last.group == self.group
                    && last.selection_after == *before_selection
            });
        if merge {
            if let Some(last) = self.undo.back_mut() {
                last.selection_after = after_selection.clone();
            }
            self.redo.clear();
            self.redo_bytes = 0;
            return;
        }
        let bytes = snapshot_bytes(before_doc);
        self.undo.push_back(Step {
            kind,
            group: self.group,
            doc: before_doc.clone(),
            selection_before: before_selection.clone(),
            selection_after: after_selection.clone(),
            bytes,
        });
        self.undo_bytes += bytes;
        self.redo.clear();
        self.redo_bytes = 0;
        self.merge_blocked = false;
        self.trim();
    }

    fn trim(&mut self) {
        while self.undo.len() > MAX_HISTORY_STEPS {
            if let Some(step) = self.undo.pop_front() {
                self.undo_bytes = self.undo_bytes.saturating_sub(step.bytes);
            }
        }
        while self.undo.len() > 1 && self.undo_bytes + self.redo_bytes > MAX_HISTORY_BYTES {
            if let Some(step) = self.undo.pop_front() {
                self.undo_bytes = self.undo_bytes.saturating_sub(step.bytes);
            }
        }
    }

    pub(crate) fn undo(&mut self, doc: &mut RichDoc, selection: &mut DocSelection) -> bool {
        let Some(step) = self.undo.pop_back() else {
            return false;
        };
        self.undo_bytes = self.undo_bytes.saturating_sub(step.bytes);
        let current = doc.clone();
        let bytes = snapshot_bytes(&current);
        self.redo.push(Step {
            kind: step.kind,
            group: step.group,
            doc: current,
            selection_before: step.selection_before.clone(),
            selection_after: step.selection_after.clone(),
            bytes,
        });
        self.redo_bytes += bytes;
        *doc = step.doc;
        *selection = step.selection_before;
        self.merge_blocked = true;
        true
    }

    pub(crate) fn redo(&mut self, doc: &mut RichDoc, selection: &mut DocSelection) -> bool {
        let Some(step) = self.redo.pop() else {
            return false;
        };
        self.redo_bytes = self.redo_bytes.saturating_sub(step.bytes);
        let current = doc.clone();
        let bytes = snapshot_bytes(&current);
        self.undo.push_back(Step {
            kind: step.kind,
            group: self.group,
            doc: current,
            selection_before: step.selection_before.clone(),
            selection_after: step.selection_after.clone(),
            bytes,
        });
        self.undo_bytes += bytes;
        *doc = step.doc;
        *selection = step.selection_after;
        self.merge_blocked = true;
        true
    }
}

fn snapshot_bytes(doc: &RichDoc) -> usize {
    fn add(blocks: &[Block], bytes: &mut usize) {
        for block in blocks {
            *bytes += block.text.text.len();
            if let BlockKind::Table { header, rows, .. } = &block.kind {
                *bytes += header.iter().map(|cell| cell.text.len()).sum::<usize>();
                *bytes += rows
                    .iter()
                    .flatten()
                    .map(|cell| cell.text.len())
                    .sum::<usize>();
            }
            add(&block.children, bytes);
        }
    }
    let mut bytes = doc.source.len();
    add(&doc.blocks, &mut bytes);
    bytes
}
