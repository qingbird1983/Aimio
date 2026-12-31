use super::*;

impl EditPlanner {
    // ---- Phase-11 模型规则 façade ----

    /// Backspace：删除选区或光标前一个字符；块首跨块合并前一可编辑叶（顶层段落/标题）。
    /// 代码块与表格单元格首不跨块/跨格（M2）。
    pub fn delete_backward(&mut self) -> Result<(), EditError> {
        let current = self.doc_selection();
        if !current.is_empty() {
            return self.delete_selection(EditKind::Deleting);
        }
        let caret = current.caret;
        let text = self
            .doc
            .text_at(&caret)
            .ok_or_else(|| EditError::InvalidPosition("caret is not an editable leaf".into()))?;
        if caret.offset == 0 {
            if self.leaf_boundary_locked(&caret) {
                return Err(EditError::EmptySelection);
            }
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
    /// 代码块与表格单元格尾不跨块/跨格（M2）。
    pub fn delete_forward(&mut self) -> Result<(), EditError> {
        let current = self.doc_selection();
        if !current.is_empty() {
            return self.delete_selection(EditKind::Deleting);
        }
        let caret = current.caret;
        let text = self
            .doc
            .text_at(&caret)
            .ok_or_else(|| EditError::InvalidPosition("caret is not an editable leaf".into()))?;
        if caret.offset >= text.text.len() {
            if self.leaf_boundary_locked(&caret) {
                return Err(EditError::EmptySelection);
            }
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

    /// 回车 / Shift+Enter（结构编辑；表格非 Shift/源码框返回 `Unsupported`）。
    pub fn enter(&mut self, shift: bool) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = crate::document::flow::enter(&self.doc, &selection, shift)?;
        self.apply(plan);
        Ok(())
    }

    /// Tab / Shift+Tab（列表项缩进/反缩进、代码块单行/多行；未命中 `Unsupported`）。
    pub fn tab(&mut self, shift: bool) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = crate::document::flow::tab(&self.doc, &selection, shift)?;
        self.apply(plan);
        Ok(())
    }

    /// 智能输入转换后紧接 Backspace：还原字面原文（如 `**粗**` / `—` / `…`）。
    fn rollback_smart_input(&mut self) -> Result<bool, EditError> {
        let Some((revision, rollback)) = self.smart_rollback.take() else {
            return Ok(false);
        };
        let current = self.doc_selection();
        if revision != self.revision || !current.is_empty() {
            return Ok(false);
        }
        let caret = &current.caret;
        if caret.block != rollback.block
            || caret.path != rollback.path
            || caret.offset != rollback.caret_after
        {
            return Ok(false);
        }
        let Some(text) = self.doc.text_at(caret) else {
            return Ok(false);
        };
        if rollback.range.end > text.text.len()
            || !text.text.is_char_boundary(rollback.range.start)
            || !text.text.is_char_boundary(rollback.range.end)
        {
            return Ok(false);
        }
        let mut work = self.doc.clone();
        let Some(work_text) = work.text_at_mut(caret) else {
            return Ok(false);
        };
        work_text.replace_range(
            rollback.range.clone(),
            &rollback.literal,
            rollback.marks.clone(),
        );
        let new_caret = rollback.range.start + rollback.literal.len();
        let selection_after = DocSelection::caret(DocPos {
            offset: new_caret,
            block: rollback.block,
            path: rollback.path,
        });
        let plan = edit::finish_plan(&self.doc, work, EditKind::Typing, selection_after)?;
        self.apply(plan);
        Ok(true)
    }

    /// 空配对（`()` `[]` `""` `''`）上退格一次删整对。
    fn delete_empty_pair(&mut self) -> Result<bool, EditError> {
        let current = self.doc_selection();
        if !current.is_empty() {
            return Ok(false);
        }
        let caret = current.caret;
        let Some(text) = self.doc.text_at(&caret) else {
            return Ok(false);
        };
        let offset = caret.offset;
        if offset == 0 || offset > text.text.len() || !text.text.is_char_boundary(offset) {
            return Ok(false);
        }
        let Some(open) = text.text[..offset].chars().next_back() else {
            return Ok(false);
        };
        let Some(close) = crate::document::inline_rules::closing_for(open) else {
            return Ok(false);
        };
        if !text.text[offset..].starts_with(close) {
            return Ok(false);
        }
        let selection = DocSelection::new(
            DocPos {
                offset: offset - open.len_utf8(),
                ..caret.clone()
            },
            DocPos {
                offset: offset + close.len_utf8(),
                ..caret
            },
        );
        let plan = edit::delete_selection(&self.doc, &selection, EditKind::Deleting)?;
        self.apply(plan);
        Ok(true)
    }

    /// Tab：光标被配对包围时跳到闭合符之后（不插入缩进/不占撤销步）。
    pub fn tab_out_pair(&mut self) -> bool {
        let current = self.doc_selection();
        if !current.is_empty() {
            return false;
        }
        let caret = current.caret;
        if crate::document::edit::leaf_block_ref(&self.doc, &caret)
            .is_some_and(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
        {
            return false;
        }
        let Some(text) = self.doc.text_at(&caret) else {
            return false;
        };
        let Some(end) = crate::document::inline_rules::enclosing_pair_end(&text.text, caret.offset)
        else {
            return false;
        };
        if end == caret.offset {
            return false;
        }
        self.set_selection(DocSelection::caret(DocPos {
            offset: end,
            ..caret
        }));
        true
    }

    /// 退格：智能输入转化先还原字面原文 / 空配对整对删除，再走结构规则（列表/引用/分隔线），
    /// 未命中回落既有 `delete_backward`。
    pub fn backspace(&mut self) -> Result<(), EditError> {
        if self.rollback_smart_input()? {
            return Ok(());
        }
        if self.delete_empty_pair()? {
            return Ok(());
        }
        let selection = self.doc_selection();
        if let Some(plan) = crate::document::flow::backspace(&self.doc, &selection)? {
            self.apply(plan);
            return Ok(());
        }
        self.delete_backward()
    }

    /// 顶层块类型转换（可带清理选区，单步撤销）。
    pub fn set_block_kind(
        &mut self,
        target: crate::document::convert::BlockTarget,
        cleanup: Option<DocSelection>,
    ) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan =
            crate::document::convert::set_block_kind(&self.doc, &selection, cleanup, target)?;
        self.apply(plan);
        Ok(())
    }

    /// 插入块（可带清理选区，单步撤销）。
    pub fn insert_block(
        &mut self,
        block: crate::document::convert::InsertBlock,
        cleanup: Option<DocSelection>,
    ) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = crate::document::convert::insert_block(&self.doc, &selection, cleanup, block)?;
        self.apply(plan);
        Ok(())
    }

    /// 链接命令（选区改/建链接、光标处在链接内编辑、空选区新建）。
    pub fn apply_link(
        &mut self,
        text: Option<&str>,
        url: Option<&str>,
        title: Option<&str>,
    ) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = edit::apply_link(&self.doc, &selection, text, url, title)?;
        self.apply(plan);
        Ok(())
    }

    /// 设置/清除 callout 头。
    pub fn set_callout_head(
        &mut self,
        block_id: BlockId,
        head: Option<(crate::document::callout::CalloutKind, Option<&str>)>,
    ) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan =
            crate::document::source::set_callout_head(&self.doc, block_id, head, &selection)?;
        self.apply(plan);
        Ok(())
    }

    /// 表格 Tab/Shift+Tab：上/下一单元格并全选其内容；首/末格不动返回 `false`。
    pub fn table_tab(&mut self, shift: bool) -> bool {
        let selection = self.doc_selection();
        let Some(next) =
            crate::document::table::table_step_selection(&self.doc, &selection, !shift)
        else {
            return false;
        };
        self.set_selection(next);
        true
    }

    /// 表格 Enter：同列下一行（保持列内偏移）；末行插入新行并落同列（一步撤销）。
    /// 不在表格单元格内返回 `Ok(false)`（调用方走普通拆分）。
    pub fn table_enter(&mut self) -> Result<bool, EditError> {
        let selection = self.doc_selection();
        let Some(action) = crate::document::table::table_enter_action(&self.doc, &selection) else {
            return Ok(false);
        };
        match action {
            crate::document::table::TableEnter::Select(selection) => {
                self.set_selection(selection);
                Ok(true)
            }
            crate::document::table::TableEnter::InsertRow => {
                let ctx = crate::document::table::table_context(&self.doc, &selection.caret)
                    .ok_or_else(|| EditError::InvalidPosition("table context missing".into()))?;
                self.edit_table(ctx.block, ctx.row, ctx.col, TableEdit::InsertRowBelow)?;
                Ok(true)
            }
        }
    }

    /// 修改行内图片 `url`/`alt`/`title`。
    pub fn set_inline_image_full(
        &mut self,
        pos: &DocPos,
        url: &str,
        alt: &str,
        title: Option<&str>,
    ) -> Result<(), EditError> {
        let plan = crate::document::source::set_inline_image_full(&self.doc, pos, url, alt, title)?;
        self.apply(plan);
        Ok(())
    }

    /// 修改行内引用图 标识/label/alt。
    pub fn set_inline_image_ref(
        &mut self,
        pos: &DocPos,
        identifier: &str,
        label: Option<&str>,
        alt: &str,
    ) -> Result<(), EditError> {
        let plan =
            crate::document::source::set_inline_image_ref(&self.doc, pos, identifier, label, alt)?;
        self.apply(plan);
        Ok(())
    }

    /// 结构化 Markdown/TSV 粘贴（失败时由调用方回退普通 `paste`）。
    pub fn paste_markdown(&mut self, text: &str) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan = crate::document::paste::paste_markdown(&self.doc, &selection, text)?;
        self.apply(plan);
        Ok(())
    }

    /// 替换单个查找命中（独立撤销步）。
    pub fn replace_match(
        &mut self,
        matched: &crate::document::search::FindMatch,
        replacement: &str,
    ) -> Result<(), EditError> {
        let selection = self.doc_selection();
        let plan =
            crate::document::search::replace_match(&self.doc, &selection, matched, replacement)?;
        self.apply(plan);
        Ok(())
    }

    /// 全部替换（一步撤销）。
    pub fn replace_all(&mut self, query: &str, replacement: &str) -> Result<(), EditError> {
        let plan = crate::document::search::replace_all(&self.doc, query, replacement)?;
        self.apply(plan);
        Ok(())
    }
}

pub(super) fn prev_char_boundary(text: &str, at: usize) -> usize {
    let mut pos = at.min(text.len());
    if pos == 0 {
        return 0;
    }
    pos -= 1;
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

pub(super) fn next_char_boundary(text: &str, at: usize) -> usize {
    let mut pos = at.min(text.len());
    if pos >= text.len() {
        return text.len();
    }
    pos += 1;
    while pos < text.len() && !text.is_char_boundary(pos) {
        pos += 1;
    }
    pos
}
