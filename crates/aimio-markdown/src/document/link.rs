//! 编辑页链接面板的模型上下文查询（新建/已有链接回显/引用链接转内联；零 UI）。
//!
//! 只读 `RichDoc` + `DocSelection`，返回面板字段；写入仍走 `edit::apply_link`。

use super::{
    Block, BlockKind, DocPos, DocSelection, EditError, LinkTarget, PlacePath, RichDoc, RichText,
};

/// 链接面板模式：非空选区新建、空选区光标新建、光标处已有链接编辑/移除。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkContextMode {
    NewSelected,
    NewAtCaret,
    EditExisting,
}

/// 链接面板预填字段（字段与编辑页顶部条一一对应）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkContext {
    pub mode: LinkContextMode,
    pub text: String,
    pub url: String,
    pub title: String,
    /// 引用链接的 identifier（URL 留空并以此作占位；填 URL 应用即转内联）。
    pub ref_target: Option<String>,
}

impl LinkContext {
    fn empty(mode: LinkContextMode) -> Self {
        Self {
            mode,
            text: String::new(),
            url: String::new(),
            title: String::new(),
            ref_target: None,
        }
    }
}

fn leaf_block<'a>(doc: &'a RichDoc, pos: &DocPos) -> Option<&'a Block> {
    let mut block = doc.find_block(pos.block)?;
    let mut path = &pos.path;
    loop {
        match path {
            PlacePath::Text | PlacePath::Cell(_) => return Some(block),
            PlacePath::Child(index, rest) => {
                block = block.children.get(*index as usize)?;
                path = rest;
            }
        }
    }
}

fn is_code_at(doc: &RichDoc, pos: &DocPos) -> bool {
    matches!(
        leaf_block(doc, pos).map(|block| &block.kind),
        Some(BlockKind::CodeBlock { .. })
    )
}

fn link_fields(target: Option<&LinkTarget>) -> (String, String, Option<String>) {
    match target {
        Some(LinkTarget::Inline { url, title }) => {
            (url.clone(), title.clone().unwrap_or_default(), None)
        }
        Some(LinkTarget::Ref { identifier, .. }) => {
            (String::new(), String::new(), Some(identifier.clone()))
        }
        None => (String::new(), String::new(), None),
    }
}

fn link_covering_run(leaf: &RichText, offset: usize) -> Option<&super::Run> {
    leaf.runs.iter().find(|run| {
        run.marks.link.is_some()
            && run.marks.inline.is_none()
            && run.range.start <= offset
            && offset <= run.range.end
    })
}

/// 链接面板上下文：非空选区单叶新建、空选区光标覆在链接上回显、否则光标处新建。
/// 跨叶/跨块/代码块/空白选区/含行内对象返回 `Err`（调用方拒绝打开并提示）。
pub fn link_context(doc: &RichDoc, selection: &DocSelection) -> Result<LinkContext, EditError> {
    if doc.blocks.is_empty() {
        return if selection.is_empty() {
            Ok(LinkContext::empty(LinkContextMode::NewAtCaret))
        } else {
            Err(EditError::Unsupported("link requires editable text".into()))
        };
    }
    if !selection.is_empty() {
        let (start, end) = doc.ordered_selection(selection);
        if start.block != end.block || start.path != end.path || is_code_at(doc, &start) {
            return Err(EditError::Unsupported(
                "link requires a single editable leaf".into(),
            ));
        }
        let leaf = doc
            .text_at(&start)
            .ok_or_else(|| EditError::Unsupported("link requires editable text".into()))?;
        let slice = leaf
            .text
            .get(start.offset..end.offset)
            .ok_or_else(|| EditError::InvalidPosition("link selection out of range".into()))?;
        let trimmed = slice.trim();
        if trimmed.is_empty() {
            return Err(EditError::Unsupported("link selection is blank".into()));
        }
        let trim_start = start.offset + (slice.len() - slice.trim_start().len());
        let trim_end = trim_start + trimmed.len();
        if leaf.runs.iter().any(|run| {
            run.range.end > trim_start && run.range.start < trim_end && run.marks.inline.is_some()
        }) {
            return Err(EditError::Unsupported(
                "link across an inline object".into(),
            ));
        }
        let target = leaf
            .runs
            .iter()
            .find(|run| {
                run.marks.link.is_some()
                    && run.marks.inline.is_none()
                    && run.range.start <= trim_start
                    && trim_start < run.range.end
            })
            .and_then(|run| run.marks.link.as_ref());
        let (url, title, ref_target) = link_fields(target);
        return Ok(LinkContext {
            mode: LinkContextMode::NewSelected,
            text: trimmed.to_owned(),
            url,
            title,
            ref_target,
        });
    }
    let caret = &selection.caret;
    if is_code_at(doc, caret) {
        return Err(EditError::Unsupported(
            "links are not allowed in code blocks".into(),
        ));
    }
    let leaf = doc
        .text_at(caret)
        .ok_or_else(|| EditError::Unsupported("link requires editable text".into()))?;
    if let Some(run) = link_covering_run(leaf, caret.offset) {
        let text = leaf
            .text
            .get(run.range.clone())
            .ok_or_else(|| EditError::InvalidPosition("link run out of range".into()))?;
        let (url, title, ref_target) = link_fields(run.marks.link.as_ref());
        return Ok(LinkContext {
            mode: LinkContextMode::EditExisting,
            text: text.to_owned(),
            url,
            title,
            ref_target,
        });
    }
    Ok(LinkContext::empty(LinkContextMode::NewAtCaret))
}
