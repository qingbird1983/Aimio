//! 撤销/重做历史与富编辑器 façade（Phase-10 §4.3）。
//!
//! 历史实现采用整文档快照（W1 实测后定稿，见设计稿 §11）：每次提交保存变更前快照，
//! 撤销/重做同时恢复文档投影 `source` 与选区；连续 Typing / Deleting 合并一步；
//! 上限 100 步、快照字节预算 256 MB。

use std::collections::VecDeque;

use crate::parse::ParseError;

use crate::document::edit::{self, EditError, EditKind, EditPlan, FormatMark};
use crate::document::import::import;
use crate::document::model::*;
use crate::document::table::TableEdit;

mod phase11;
use phase11::{next_char_boundary, prev_char_boundary};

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

    pub fn redo_steps(&self) -> usize {
        self.redo.len()
    }

    pub fn undo_bytes(&self) -> usize {
        self.undo_bytes
    }

    pub fn redo_bytes(&self) -> usize {
        self.redo_bytes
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

/// 富编辑器状态：文档模型 + 选区 + 历史；所有编辑经纯函数规划后统一落位。
pub struct RichEditor {
    pub doc: RichDoc,
    pub selection: DocSelection,
    pub history: History,
    /// 空选区格式命令待定样式（只含 5 个文本样式位；不进撤销快照）。
    pub pending_marks: Option<Marks>,
    /// 当前 `doc` 的语义哈希：apply 用它 O(1) 判定 plan 是否改变文档（审计 27·11）。
    doc_hash: u64,
    revision: u64,
}

impl RichEditor {
    pub fn new(doc: RichDoc) -> Self {
        let selection = DocSelection::caret(doc.start_pos());
        let doc_hash = doc.semantic_hash();
        Self {
            doc,
            selection,
            history: History::new(),
            pending_marks: None,
            doc_hash,
            revision: 0,
        }
    }

    pub fn from_source(source: &str) -> Result<Self, ParseError> {
        Ok(Self::new(import(source)?))
    }

    /// 外部改写/切换文档后重导入：清空历史，选区回到文首。
    pub fn reload(&mut self, source: &str) -> Result<(), ParseError> {
        let doc = import(source)?;
        self.selection = DocSelection::caret(doc.start_pos());
        self.doc_hash = doc.semantic_hash();
        self.doc = doc;
        self.history.clear();
        self.pending_marks = None;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// 文档修订号（每次 apply/undo/redo/reload 自增；UI 查找/高亮缓存以此失效）。
    pub fn rev(&self) -> u64 {
        self.revision
    }

    /// 统一 apply：记录历史并切换到规划结果。
    pub fn apply(&mut self, plan: EditPlan) {
        self.revision = self.revision.wrapping_add(1);
        // 哈希不同必变化（常态路径 O(1)）；哈希相同再深比较兜哈希冲突
        // （审计 27·11：此前每次按键全文档深比较）。
        let changed = plan.doc_hash != self.doc_hash || plan.doc_after != self.doc;
        if changed {
            self.history
                .record(&self.doc, &self.selection, &plan.selection_after, plan.kind);
            self.doc = plan.doc_after;
            self.doc_hash = plan.doc_hash;
        }
        self.selection = plan.selection_after;
        if !matches!(
            plan.kind,
            EditKind::Typing | EditKind::Deleting | EditKind::Ime
        ) {
            self.pending_marks = None;
        }
    }

    fn plain_leaf_at(&self, pos: &DocPos) -> bool {
        if self.doc.blocks.is_empty() {
            return false;
        }
        self.doc.text_at(pos).is_none()
            || crate::document::edit::leaf_block_ref(&self.doc, pos)
                .is_some_and(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
    }

    fn effective_at(&self, doc: &RichDoc, pos: &DocPos) -> Marks {
        let Some(text) = doc.text_at(pos) else {
            return Marks::default();
        };
        if crate::document::edit::leaf_block_ref(doc, pos)
            .is_some_and(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
        {
            return Marks::default();
        }
        if pos.offset == 0 || text.text.is_empty() {
            return Marks::default();
        }
        let prev = prev_char_boundary(&text.text, pos.offset.min(text.text.len()));
        let marks = text.marks_at(prev);
        if marks.inline.is_some() {
            Marks::default()
        } else {
            marks.text_style()
        }
    }

    fn effective_marks_for_insert(&self) -> Marks {
        if !self.doc.blocks.is_empty() && self.plain_leaf_at(&self.selection.caret) {
            return Marks::default();
        }
        if let Some(pending) = &self.pending_marks {
            return pending.text_style();
        }
        if self.selection.is_empty() {
            return self.effective_at(&self.doc, &self.selection.caret);
        }
        let mut scratch = self.doc.clone();
        let caret =
            crate::document::mutation::delete_selection_in_work(&mut scratch, &self.selection)
                .unwrap_or_else(|_| self.selection.caret.clone());
        self.effective_at(&scratch, &caret)
    }

    /// 当前有效文本样式（pending 优先，否则继承光标前一个字符的文本样式；
    /// 空选区格式命令/浮动工具栏激活态共用）。
    pub fn effective_marks(&self) -> Marks {
        if !self.doc.blocks.is_empty() && self.plain_leaf_at(&self.selection.caret) {
            return Marks::default();
        }
        if self.selection.is_empty() {
            if let Some(pending) = &self.pending_marks {
                return pending.text_style();
            }
            return self.effective_at(&self.doc, &self.selection.caret);
        }
        self.pending_marks
            .as_ref()
            .map(Marks::text_style)
            .unwrap_or_default()
    }

    /// 空选区格式命令：切换待定样式位（不记历史、不改文档）。
    pub fn toggle_pending(&mut self, mark: FormatMark) {
        if !self.doc.blocks.is_empty() && self.plain_leaf_at(&self.selection.caret) {
            return;
        }
        let mut base = match &self.pending_marks {
            Some(pending) => pending.text_style(),
            None => self.effective_at(&self.doc, &self.selection.caret),
        };
        match mark {
            FormatMark::Bold => base.bold = !base.bold,
            FormatMark::Italic => base.italic = !base.italic,
            FormatMark::Delete => base.delete = !base.delete,
            FormatMark::Highlight => base.highlight = !base.highlight,
            FormatMark::Code => base.code = !base.code,
        }
        self.pending_marks = Some(base);
    }

    /// 清除待定样式（Esc/失焦/离开编辑页/切布局等）。
    pub fn clear_pending(&mut self) {
        self.pending_marks = None;
    }

    pub fn insert_text(&mut self, text: &str, kind: EditKind) -> Result<(), EditError> {
        let marks = self.effective_marks_for_insert();
        let plan = edit::insert_text_styled(&self.doc, &self.selection, text, kind, Some(&marks))?;
        self.apply(plan);
        Ok(())
    }

    pub fn type_text(&mut self, text: &str) -> Result<(), EditError> {
        self.insert_text(text, EditKind::Typing)
    }

    pub fn ime_commit(&mut self, text: &str) -> Result<(), EditError> {
        self.insert_text(text, EditKind::Ime)
    }

    pub fn delete_selection(&mut self, kind: EditKind) -> Result<(), EditError> {
        let plan = edit::delete_selection(&self.doc, &self.selection, kind)?;
        self.apply(plan);
        Ok(())
    }

    /// Backspace：删除选区或光标前一个字符；块首跨块合并前一可编辑叶（顶层段落/标题）。
    pub fn delete_backward(&mut self) -> Result<(), EditError> {
        if !self.selection.is_empty() {
            return self.delete_selection(EditKind::Deleting);
        }
        let caret = self.selection.caret.clone();
        let text = self
            .doc
            .text_at(&caret)
            .ok_or_else(|| EditError::InvalidPosition("caret is not an editable leaf".into()))?;
        if caret.offset == 0 {
            let leaves = self.doc.editable_leaves();
            let Some(index) = leaves
                .iter()
                .position(|(start, _)| start.block == caret.block && start.path == caret.path)
            else {
                return Err(EditError::EmptySelection);
            };
            if index == 0 {
                return Err(EditError::EmptySelection);
            }
            let prev_end = leaves[index - 1].1.clone();
            let selection = DocSelection::new(prev_end, caret);
            let plan = edit::delete_selection(&self.doc, &selection, EditKind::Deleting)?;
            self.apply(plan);
            return Ok(());
        }
        let before = prev_char_boundary(&text.text, caret.offset);
        let selection = DocSelection::new(
            DocPos {
                offset: before,
                ..caret.clone()
            },
            caret,
        );
        let plan = edit::delete_selection(&self.doc, &selection, EditKind::Deleting)?;
        self.apply(plan);
        Ok(())
    }

    /// Delete：删除选区或光标后一个字符；块尾跨块并入下一可编辑叶（顶层段落/标题）。
    pub fn delete_forward(&mut self) -> Result<(), EditError> {
        if !self.selection.is_empty() {
            return self.delete_selection(EditKind::Deleting);
        }
        let caret = self.selection.caret.clone();
        let text = self
            .doc
            .text_at(&caret)
            .ok_or_else(|| EditError::InvalidPosition("caret is not an editable leaf".into()))?;
        if caret.offset >= text.text.len() {
            let leaves = self.doc.editable_leaves();
            let Some(index) = leaves
                .iter()
                .position(|(start, _)| start.block == caret.block && start.path == caret.path)
            else {
                return Err(EditError::EmptySelection);
            };
            let Some((next_start, _)) = leaves.get(index + 1) else {
                return Err(EditError::EmptySelection);
            };
            let selection = DocSelection::new(caret, next_start.clone());
            let plan = edit::delete_selection(&self.doc, &selection, EditKind::Deleting)?;
            self.apply(plan);
            return Ok(());
        }
        let after = next_char_boundary(&text.text, caret.offset);
        let selection = DocSelection::new(
            caret.clone(),
            DocPos {
                offset: after,
                ..caret
            },
        );
        let plan = edit::delete_selection(&self.doc, &selection, EditKind::Deleting)?;
        self.apply(plan);
        Ok(())
    }

    /// 设置/清除选区行内链接（W3）。
    pub fn set_link(&mut self, url: Option<&str>) -> Result<(), EditError> {
        let plan = edit::set_link(&self.doc, &self.selection, url)?;
        self.apply(plan);
        Ok(())
    }

    /// 粘贴纯文本（W3）：多行按硬换行/空行分段规则插入，独立撤销步。
    pub fn paste(&mut self, text: &str) -> Result<(), EditError> {
        let plan = edit::paste(&self.doc, &self.selection, text)?;
        self.apply(plan);
        Ok(())
    }

    /// 源码框块整体替换源字符串（W4；公式/HTML/…）：选区落原块 `Text` 偏移。
    pub fn edit_source_block(
        &mut self,
        block_id: BlockId,
        text: &str,
        offset: usize,
        kind: EditKind,
    ) -> Result<(), EditError> {
        let plan =
            crate::document::source::set_source_block(&self.doc, block_id, text, offset, kind)?;
        self.apply(plan);
        Ok(())
    }

    /// 表格结构操作（W4：行列增删/列对齐）。
    pub fn edit_table(
        &mut self,
        block_id: BlockId,
        row: usize,
        col: usize,
        op: TableEdit,
    ) -> Result<(), EditError> {
        let plan =
            crate::document::table::edit_table(&self.doc, block_id, row, col, op, &self.selection)?;
        self.apply(plan);
        Ok(())
    }

    /// 修改代码块围栏语言（W4）。
    pub fn set_code_language(
        &mut self,
        block_id: BlockId,
        language: Option<&str>,
    ) -> Result<(), EditError> {
        let plan = crate::document::source::set_code_language(
            &self.doc,
            block_id,
            language,
            &self.selection,
        )?;
        self.apply(plan);
        Ok(())
    }

    /// 修改行内图片 `url`/`alt`（W4）。
    pub fn set_inline_image(
        &mut self,
        pos: &DocPos,
        url: &str,
        alt: &str,
    ) -> Result<(), EditError> {
        let plan = crate::document::source::set_inline_image(&self.doc, pos, url, alt)?;
        self.apply(plan);
        Ok(())
    }

    /// 修改行内公式 TeX（W4）。
    pub fn set_inline_math(&mut self, pos: &DocPos, tex: &str) -> Result<(), EditError> {
        let plan = crate::document::source::set_inline_math(&self.doc, pos, tex)?;
        self.apply(plan);
        Ok(())
    }

    pub fn split_at_caret(&mut self) -> Result<(), EditError> {
        let plan = edit::split_block(&self.doc, &self.selection.caret)?;
        self.apply(plan);
        Ok(())
    }

    pub fn toggle_format(&mut self, mark: FormatMark) -> Result<(), EditError> {
        let plan = edit::toggle_format(&self.doc, &self.selection, mark)?;
        self.apply(plan);
        Ok(())
    }

    pub fn toggle_task(&mut self, block_id: BlockId) -> Result<(), EditError> {
        let plan = edit::toggle_task(&self.doc, block_id, &self.selection)?;
        self.apply(plan);
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        let changed = self.history.undo(&mut self.doc, &mut self.selection);
        if changed {
            self.pending_marks = None;
            self.revision = self.revision.wrapping_add(1);
            self.doc_hash = self.doc.semantic_hash();
        }
        changed
    }

    pub fn redo(&mut self) -> bool {
        let changed = self.history.redo(&mut self.doc, &mut self.selection);
        if changed {
            self.pending_marks = None;
            self.revision = self.revision.wrapping_add(1);
            self.doc_hash = self.doc.semantic_hash();
        }
        changed
    }

    pub fn set_selection(&mut self, selection: DocSelection) {
        self.history.break_group();
        self.selection = selection;
        self.pending_marks = None;
    }

    pub fn select_caret(&mut self, pos: DocPos) {
        self.set_selection(DocSelection::caret(pos));
    }

    pub fn select(&mut self, anchor: DocPos, caret: DocPos) {
        self.set_selection(DocSelection::new(anchor, caret));
    }

    pub fn select_all(&mut self) {
        self.set_selection(DocSelection::new(self.doc.start_pos(), self.doc.end_pos()));
    }

    pub fn export(&self) -> &str {
        self.doc.export()
    }
}
