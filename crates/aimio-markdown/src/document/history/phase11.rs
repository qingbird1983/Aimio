use super::*;

impl RichEditor {
    // ---- Phase-11 模型规则 façade ----

    /// 回车 / Shift+Enter（结构编辑；表格非 Shift/源码框返回 `Unsupported`）。
    pub fn enter(&mut self, shift: bool) -> Result<(), EditError> {
        let plan = crate::document::flow::enter(&self.doc, &self.selection, shift)?;
        self.apply(plan);
        Ok(())
    }

    /// Tab / Shift+Tab（列表项缩进/反缩进、代码块单行/多行；未命中 `Unsupported`）。
    pub fn tab(&mut self, shift: bool) -> Result<(), EditError> {
        let plan = crate::document::flow::tab(&self.doc, &self.selection, shift)?;
        self.apply(plan);
        Ok(())
    }

    /// 退格：先走结构规则（列表/引用/分隔线），未命中回落既有 `delete_backward`。
    pub fn backspace(&mut self) -> Result<(), EditError> {
        if let Some(plan) = crate::document::flow::backspace(&self.doc, &self.selection)? {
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
        let plan =
            crate::document::convert::set_block_kind(&self.doc, &self.selection, cleanup, target)?;
        self.apply(plan);
        Ok(())
    }

    /// 插入块（可带清理选区，单步撤销）。
    pub fn insert_block(
        &mut self,
        block: crate::document::convert::InsertBlock,
        cleanup: Option<DocSelection>,
    ) -> Result<(), EditError> {
        let plan =
            crate::document::convert::insert_block(&self.doc, &self.selection, cleanup, block)?;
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
        let plan = edit::apply_link(&self.doc, &self.selection, text, url, title)?;
        self.apply(plan);
        Ok(())
    }

    /// 设置/清除 callout 头。
    pub fn set_callout_head(
        &mut self,
        block_id: BlockId,
        head: Option<(crate::document::callout::CalloutKind, Option<&str>)>,
    ) -> Result<(), EditError> {
        let plan =
            crate::document::source::set_callout_head(&self.doc, block_id, head, &self.selection)?;
        self.apply(plan);
        Ok(())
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
        let plan = crate::document::paste::paste_markdown(&self.doc, &self.selection, text)?;
        self.apply(plan);
        Ok(())
    }

    /// 替换单个查找命中（独立撤销步）。
    pub fn replace_match(
        &mut self,
        matched: &crate::document::search::FindMatch,
        replacement: &str,
    ) -> Result<(), EditError> {
        let plan = crate::document::search::replace_match(
            &self.doc,
            &self.selection,
            matched,
            replacement,
        )?;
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
