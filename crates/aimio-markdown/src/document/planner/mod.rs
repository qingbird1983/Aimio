//! 编辑规划器（Phase-29 M3）：读派生 `RichDoc` + 选区，规划编辑并产出 `TextEdit`。
//!
//! 不持有撤销历史/对外真源：文本真源与撤销归 `aimio-editor::TextDoc`；
//! 每次规划把最小 `TextEdit` 入待提交队列，由上层提交并从新源重建派生视图。

use crate::parse::ParseError;

use crate::document::SourceSelection;
use crate::document::edit::{self, EditError, EditKind, EditPlan, FormatMark};
use crate::document::import::import;
use crate::document::model::*;
use crate::document::table::TableEdit;

mod phase11;
use phase11::prev_char_boundary;

/// 编辑规划器状态：派生文档模型 + 规范选区 + 待定样式；所有编辑经纯函数规划后落位。
pub struct EditPlanner {
    pub doc: RichDoc,
    /// Phase-29：唯一规范选区（整篇源码字节），模型内 `DocSelection` 作为瞬时坐标。
    pub selection: SourceSelection,
    /// 空选区格式命令待定样式（只含 5 个文本样式位；不进撤销快照）。
    pub pending_marks: Option<Marks>,
    /// 当前 `doc` 的语义哈希：apply 用它 O(1) 判定 plan 是否改变文档（审计 27·11）。
    doc_hash: u64,
    revision: u64,
    /// 最近一次智能输入转换的回退记录（转换后紧接 Backspace 还原字面原文）。
    smart_rollback: Option<(u64, crate::document::inline_rules::SmartRollback)>,
    /// 规划器产出的待提交源编辑（按产生顺序）；上层统一按序提交 `TextDoc::apply`。
    pending_edits: Vec<crate::document::TextEdit>,
}

/// 把块级源补丁收缩为最小字节编辑（公共前后缀裁到 UTF-8 字符边界）。
fn shrink_patch(
    old_text: &str,
    span: &std::ops::Range<usize>,
    replacement: &str,
) -> (std::ops::Range<usize>, String) {
    let old_bytes = old_text.as_bytes();
    let new_bytes = replacement.as_bytes();
    let max_prefix = old_bytes.len().min(new_bytes.len());
    let mut prefix = 0;
    while prefix < max_prefix && old_bytes[prefix] == new_bytes[prefix] {
        prefix += 1;
    }
    while prefix > 0
        && (!old_text.is_char_boundary(prefix) || !replacement.is_char_boundary(prefix))
    {
        prefix -= 1;
    }
    let old_rest = &old_text[prefix..];
    let new_rest = &replacement[prefix..];
    let max_suffix = old_rest.len().min(new_rest.len());
    let mut suffix = 0;
    while suffix < max_suffix
        && old_rest.as_bytes()[old_rest.len() - 1 - suffix]
            == new_rest.as_bytes()[new_rest.len() - 1 - suffix]
    {
        suffix += 1;
    }
    while suffix > 0
        && (!old_rest.is_char_boundary(old_rest.len() - suffix)
            || !new_rest.is_char_boundary(new_rest.len() - suffix))
    {
        suffix -= 1;
    }
    (
        span.start + prefix..span.end - suffix,
        new_rest[..new_rest.len() - suffix].to_owned(),
    )
}

/// 按最小源编辑增量更新 `doc_after` 的源映射：局部计划时用 `reparse_blocks` 的局部拼结果
/// （块 id/源区间与规划结果一致时采用），否则返回 `None` 由调用方整篇重建（审计 47·5）。
fn incremental_source_map(
    old: &RichDoc,
    doc_after: &RichDoc,
    range: std::ops::Range<usize>,
    insert: &str,
) -> Option<crate::document::source_map::SourceMap> {
    let plan = crate::document::plan_reparse(old, range, insert);
    if plan.full {
        return None;
    }
    let reparsed = crate::document::reparse_blocks(old, &doc_after.source, &plan).ok()?;
    fn same_shape(x: &[Block], y: &[Block]) -> bool {
        x.len() == y.len()
            && x.iter().zip(y).all(|(a, b)| {
                a.id == b.id
                    && a.source == b.source
                    && std::mem::discriminant(&a.kind) == std::mem::discriminant(&b.kind)
                    && same_shape(&a.children, &b.children)
            })
    }
    same_shape(&doc_after.blocks, &reparsed.blocks).then(|| reparsed.source_map().clone())
}

impl EditPlanner {
    pub fn new(doc: RichDoc) -> Self {
        let selection = doc.source_selection(&DocSelection::caret(doc.start_pos()));
        let doc_hash = doc.semantic_hash();
        Self {
            doc,
            selection,
            pending_marks: None,
            doc_hash,
            revision: 0,
            smart_rollback: None,
            pending_edits: Vec::new(),
        }
    }

    /// 从 Markdown 源文本导入派生文档并构造规划器。
    pub fn from_markdown(source: &str) -> Result<Self, ParseError> {
        Ok(Self::new(import(source)?))
    }

    /// 取出规划器产出的待提交源编辑（按产生顺序）。
    pub fn take_pending_edits(&mut self) -> Vec<crate::document::TextEdit> {
        std::mem::take(&mut self.pending_edits)
    }

    /// 文档修订号（每次规划提交/外部派生重建自增；UI 查找/高亮缓存以此失效）。
    pub fn rev(&self) -> u64 {
        self.revision
    }

    /// 统一 `TextDoc` 直写源码后采用从新源重建的派生文档，仅同步哈希/选区/修订号。
    pub fn adopt_doc(&mut self, doc: RichDoc, selection: SourceSelection) {
        self.doc_hash = doc.semantic_hash();
        self.selection = selection.snapped(&doc.source);
        self.doc = doc;
        self.smart_rollback = None;
        self.pending_edits.clear();
        self.revision = self.revision.wrapping_add(1);
    }

    /// 规划提交：把规划结果转为源文本 `TextEdit`（进 `pending_edits` 供上层提交 `TextDoc`），
    /// 并采用规划器的派生 `RichDoc`（保留块身份/选区）。
    pub fn apply(&mut self, plan: EditPlan) {
        self.smart_rollback = None;
        self.revision = self.revision.wrapping_add(1);
        // 哈希不同必变化（常态路径 O(1)）；哈希相同再深比较兜哈希冲突
        // （审计 27·11：此前每次按键全文档深比较）。
        let changed = plan.doc_hash != self.doc_hash || plan.doc_after != self.doc;
        let selection_after = if changed {
            // 规划器已精确保留块身份/选区；直接采用其派生模型（文本真源仍由 `TextEdit` 写入）。
            let mut doc_after = plan.doc_after;
            // 最小源编辑：在规划事务给出的源区间补丁内收缩公共前后缀，
            // 不再对前后全文做 diff（审计 47·5）。
            let (range, insert) = match plan.patches.as_slice() {
                [patch] => shrink_patch(
                    &self.doc.source[patch.range.clone()],
                    &patch.range,
                    &patch.replacement,
                ),
                [] => {
                    crate::document::source_map::refresh(&mut doc_after);
                    (0..0, String::new())
                }
                _ => {
                    let (start, old_end, new_end) =
                        crate::document::diff_bounds(&self.doc.source, &doc_after.source);
                    (start..old_end, doc_after.source[start..new_end].to_owned())
                }
            };
            if !(range.is_empty() && insert.is_empty() && plan.patches.is_empty()) {
                match incremental_source_map(&self.doc, &doc_after, range.clone(), &insert) {
                    Some(map) => doc_after.set_source_map(map),
                    None => crate::document::source_map::refresh(&mut doc_after),
                }
            }
            let selection_after = doc_after.source_selection(&plan.selection_after);
            if !(range.is_empty() && insert.is_empty() && plan.patches.is_empty()) {
                let edit =
                    crate::document::TextEdit::new(range, insert, selection_after, plan.kind);
                self.pending_edits.push(edit);
            }
            self.doc_hash = doc_after.semantic_hash();
            self.doc = doc_after;
            selection_after
        } else {
            self.doc.source_selection(&plan.selection_after)
        };
        self.selection = selection_after;
        if !matches!(
            plan.kind,
            EditKind::Typing | EditKind::Deleting | EditKind::Ime
        ) {
            self.pending_marks = None;
        }
    }

    /// 代码块与表格单元格的首/尾退格删除不跨叶（避免删掉邻块/邻格文本）。
    fn leaf_boundary_locked(&self, pos: &DocPos) -> bool {
        matches!(pos.path, PlacePath::Cell(_))
            || crate::document::edit::leaf_block_ref(&self.doc, pos)
                .is_some_and(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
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
        let selection = self.doc_selection();
        if !self.doc.blocks.is_empty() && self.plain_leaf_at(&selection.caret) {
            return Marks::default();
        }
        if let Some(pending) = &self.pending_marks {
            return pending.text_style();
        }
        if selection.is_empty() {
            return self.effective_at(&self.doc, &selection.caret);
        }
        let mut scratch = self.doc.clone();
        let caret = crate::document::mutation::delete_selection_in_work(&mut scratch, &selection)
            .unwrap_or_else(|_| selection.caret.clone());
        self.effective_at(&scratch, &caret)
    }

    /// 当前有效文本样式（pending 优先，否则继承光标前一个字符的文本样式；
    /// 空选区格式命令/浮动工具栏激活态共用）。
    pub fn effective_marks(&self) -> Marks {
        let selection = self.doc_selection();
        if !self.doc.blocks.is_empty() && self.plain_leaf_at(&selection.caret) {
            return Marks::default();
        }
        if selection.is_empty() {
            if let Some(pending) = &self.pending_marks {
                return pending.text_style();
            }
            return self.effective_at(&self.doc, &selection.caret);
        }
        self.pending_marks
            .as_ref()
            .map(Marks::text_style)
            .unwrap_or_default()
    }

    /// 空选区格式命令：切换待定样式位（不记历史、不改文档）。
    pub fn toggle_pending(&mut self, mark: FormatMark) {
        let selection = self.doc_selection();
        if !self.doc.blocks.is_empty() && self.plain_leaf_at(&selection.caret) {
            return;
        }
        let mut base = match &self.pending_marks {
            Some(pending) => pending.text_style(),
            None => self.effective_at(&self.doc, &selection.caret),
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
        let selection = self.doc_selection();
        let plan = edit::insert_text_styled(&self.doc, &selection, text, kind, Some(&marks))?;
        self.apply(plan);
        Ok(())
    }

    /// 模型选区视图（由唯一 `SourceSelection` 经 `SourceMap` 换算，仅作规划输入）。
    pub fn doc_selection(&self) -> DocSelection {
        self.doc.doc_selection(self.selection)
    }

    pub fn doc_caret(&self) -> DocPos {
        self.doc_selection().caret
    }

    pub fn type_text(&mut self, text: &str) -> Result<(), EditError> {
        self.insert_text(text, EditKind::Typing)
    }

    /// 键入文本（Phase-20 M1 编辑页输入辅助接线）：单个 ASCII 字符先试行内规则
    /// （定界符转换/智能标点/自动配对），命中走单事务；否则退普通键入。
    pub fn type_text_assisted(&mut self, text: &str) -> Result<(), EditError> {
        let mut chars = text.chars();
        if let (Some(ch), None) = (chars.next(), chars.next())
            && matches!(
                ch,
                '*' | '_' | '~' | '=' | '`' | '-' | '.' | '(' | '[' | ')' | ']' | '"' | '\''
            )
        {
            let marks = self.effective_marks_for_insert();
            let selection = self.doc_selection();
            if let Some(hit) = crate::document::inline_rules::apply_input_assist(
                &self.doc, &selection, ch, &marks,
            )? {
                match hit {
                    crate::document::inline_rules::InputAssistHit::Plan {
                        plan,
                        exit_marks,
                        rollback,
                    } => {
                        self.apply(*plan);
                        if let Some(exit) = exit_marks {
                            self.pending_marks = Some(exit);
                        }
                        if let Some(rollback) = rollback {
                            self.smart_rollback = Some((self.revision, *rollback));
                        }
                    }
                    // 文档未变（type-over 闭字符跳过）：只移动光标，不占撤销步、
                    // 不打断键入分组（审计 35·19）。
                    crate::document::inline_rules::InputAssistHit::Selection(selection_after) => {
                        self.selection = self.doc.source_selection(&selection_after);
                    }
                }
                return Ok(());
            }
        }
        self.type_text(text)
    }

    pub fn ime_commit(&mut self, text: &str) -> Result<(), EditError> {
        self.insert_text(text, EditKind::Ime)
    }

    pub fn delete_selection(&mut self, kind: EditKind) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = edit::delete_selection(&self.doc, &selection, kind)?;
        self.apply(plan);
        Ok(())
    }

    /// 设置/清除选区行内链接（W3）。
    pub fn set_link(&mut self, url: Option<&str>) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = edit::set_link(&self.doc, &selection, url)?;
        self.apply(plan);
        Ok(())
    }

    /// 粘贴纯文本（W3）：多行按硬换行/空行分段规则插入，独立撤销步。
    pub fn paste(&mut self, text: &str) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = edit::paste(&self.doc, &selection, text)?;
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
        let selection = self.doc_selection();
        let plan =
            crate::document::table::edit_table(&self.doc, block_id, row, col, op, &selection)?;
        self.apply(plan);
        Ok(())
    }

    /// 修改代码块围栏语言（W4）。
    pub fn set_code_language(
        &mut self,
        block_id: BlockId,
        language: Option<&str>,
    ) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan =
            crate::document::source::set_code_language(&self.doc, block_id, language, &selection)?;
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
        let caret = self.doc_caret();
        let plan = edit::split_block(&self.doc, &caret)?;
        self.apply(plan);
        Ok(())
    }

    pub fn toggle_format(&mut self, mark: FormatMark) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = edit::toggle_format(&self.doc, &selection, mark)?;
        self.apply(plan);
        Ok(())
    }

    pub fn toggle_task(&mut self, block_id: BlockId) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = edit::toggle_task(&self.doc, block_id, &selection)?;
        self.apply(plan);
        Ok(())
    }

    /// 顶层块上移/下移一步（Phase-20 M3；`Structure` 一步撤销，选区随块保持）。
    pub fn move_block(
        &mut self,
        block: BlockId,
        dir: crate::document::block_ops::BlockMove,
    ) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = crate::document::block_ops::move_block(&self.doc, &selection, block, dir)?;
        self.apply(plan);
        Ok(())
    }

    /// 顶层块重排到最终下标（M4 拖拽复用；`Structure` 一步撤销）。
    pub fn move_block_to(&mut self, block: BlockId, target_index: usize) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan =
            crate::document::block_ops::move_block_to(&self.doc, &selection, block, target_index)?;
        self.apply(plan);
        Ok(())
    }

    /// 删除顶层块（`Structure` 一步撤销；光标落邻块起点，空文档落占位起点）。
    pub fn delete_block(&mut self, block: BlockId) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = crate::document::block_ops::delete_block(&self.doc, block, &selection)?;
        self.apply(plan);
        Ok(())
    }

    /// 写模型选区（仅作局部坐标，换算为唯一 `SourceSelection` 存储）。
    pub fn set_selection(&mut self, selection: DocSelection) {
        let source = self.doc.source_selection(&selection);
        self.set_source_selection(source);
    }

    /// 写唯一规范选区（源字节）。
    pub fn set_source_selection(&mut self, selection: SourceSelection) {
        self.selection = selection.snapped(&self.doc.source);
        self.pending_marks = None;
        self.smart_rollback = None;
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

    /// 当前派生源文本（只读）。
    pub fn source(&self) -> &str {
        &self.doc.source
    }
}
