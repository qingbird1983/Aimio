//! W4 源码框与代码块语言规则：整体替换 MathBlock/HtmlBlock/… 源字符串、改代码围栏语言。

use std::ops::Range;

use crate::document::callout::{CalloutKind, format_head};
use crate::document::edit::{
    EditError, EditKind, EditPlan, finish_plan, validate_pos, validate_selection,
};
use crate::document::model::*;

/// 按块 id 定位任意（顶层或嵌套）块：返回 `(顶层块 id, 从顶层到该块子索引路径)`。
pub(crate) fn locate_block(doc: &RichDoc, id: BlockId) -> Option<(BlockId, Vec<u32>)> {
    fn search(blocks: &[Block], id: BlockId, indices: &mut Vec<u32>) -> bool {
        for (index, block) in blocks.iter().enumerate() {
            indices.push(index as u32);
            if block.id == id || search(&block.children, id, indices) {
                return true;
            }
            indices.pop();
        }
        false
    }
    for top in &doc.blocks {
        if top.id == id {
            return Some((top.id, Vec::new()));
        }
        let mut indices = Vec::new();
        if search(&top.children, id, &mut indices) {
            return Some((top.id, indices));
        }
    }
    None
}

/// 位置是否指向源码框块的源字符串（路径终点为 `Text` 且该块带可编辑源码）。
pub(crate) fn source_text_at<'a>(doc: &'a RichDoc, pos: &DocPos) -> Option<&'a str> {
    let mut block = doc.find_block(pos.block)?;
    let mut path = &pos.path;
    loop {
        match path {
            PlacePath::Text => return source_text(block),
            PlacePath::Cell(_) => return None,
            PlacePath::Child(index, rest) => {
                block = block.children.get(*index as usize)?;
                path = rest;
            }
        }
    }
}

fn object_run_at(text: &RichText, offset: usize) -> Option<Range<usize>> {
    let find = |start: bool| {
        text.runs.iter().find_map(|run| {
            let hit = run.marks.inline.is_some()
                && if start {
                    run.range.start == offset
                } else {
                    run.range.end == offset
                };
            hit.then(|| run.range.clone())
        })
    };
    find(true).or_else(|| find(false))
}

/// 修改行内图片对象的 `url`/`alt`（`pos` 落在对象 run 起点或终点；保留 title）。
pub fn set_inline_image(
    doc: &RichDoc,
    pos: &DocPos,
    url: &str,
    alt: &str,
) -> Result<EditPlan, EditError> {
    validate_pos(doc, pos)?;
    let text = doc
        .text_at(pos)
        .ok_or_else(|| EditError::InvalidPosition("image target missing".into()))?;
    let range = object_run_at(text, pos.offset)
        .ok_or_else(|| EditError::Unsupported("caret is not on an inline object".into()))?;
    let existing_title = text
        .runs
        .iter()
        .find(|run| run.range == range)
        .and_then(|run| match &run.marks.inline {
            Some(InlineObject::Image { title, .. }) => Some(title.clone()),
            _ => None,
        })
        .ok_or_else(|| EditError::Unsupported("inline object is not an image".into()))?;
    set_inline_image_full(doc, pos, url, alt, existing_title.as_deref())
}

/// 修改行内图片对象的 `url`/`alt`/`title`（`title` 空白等价清除）。
pub fn set_inline_image_full(
    doc: &RichDoc,
    pos: &DocPos,
    url: &str,
    alt: &str,
    title: Option<&str>,
) -> Result<EditPlan, EditError> {
    validate_pos(doc, pos)?;
    let url = url.trim();
    if url.is_empty() {
        return Err(EditError::InvalidText("image url is empty".into()));
    }
    let mut work = doc.clone();
    let text = work
        .text_at_mut(pos)
        .ok_or_else(|| EditError::InvalidPosition("image target missing".into()))?;
    let range = object_run_at(text, pos.offset)
        .ok_or_else(|| EditError::Unsupported("caret is not on an inline object".into()))?;
    let is_image = text
        .runs
        .iter()
        .find(|run| run.range == range)
        .is_some_and(|run| matches!(run.marks.inline, Some(InlineObject::Image { .. })));
    if !is_image {
        return Err(EditError::Unsupported(
            "inline object is not an image".into(),
        ));
    }
    let title = title
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    if let Some(run) = text.runs.iter_mut().find(|run| run.range == range) {
        run.marks.inline = Some(InlineObject::Image {
            url: url.to_owned(),
            alt: alt.to_owned(),
            title,
        });
    }
    finish_plan(
        doc,
        work,
        EditKind::Format,
        DocSelection::caret(DocPos {
            offset: range.start,
            ..pos.clone()
        }),
    )
}

/// 修改行内引用图对象的标识 / label / alt（`pos` 落在对象 run 起点或终点）。
pub fn set_inline_image_ref(
    doc: &RichDoc,
    pos: &DocPos,
    identifier: &str,
    label: Option<&str>,
    alt: &str,
) -> Result<EditPlan, EditError> {
    validate_pos(doc, pos)?;
    let identifier = identifier.trim();
    if identifier.is_empty() {
        return Err(EditError::InvalidText("image identifier is empty".into()));
    }
    let mut work = doc.clone();
    let text = work
        .text_at_mut(pos)
        .ok_or_else(|| EditError::InvalidPosition("image target missing".into()))?;
    let range = object_run_at(text, pos.offset)
        .ok_or_else(|| EditError::Unsupported("caret is not on an inline object".into()))?;
    let is_ref = text
        .runs
        .iter()
        .find(|run| run.range == range)
        .is_some_and(|run| matches!(run.marks.inline, Some(InlineObject::ImageRef { .. })));
    if !is_ref {
        return Err(EditError::Unsupported(
            "inline object is not an image reference".into(),
        ));
    }
    let label = label
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    if let Some(run) = text.runs.iter_mut().find(|run| run.range == range) {
        run.marks.inline = Some(InlineObject::ImageRef {
            identifier: identifier.to_owned(),
            label,
            alt: alt.to_owned(),
        });
    }
    finish_plan(
        doc,
        work,
        EditKind::Format,
        DocSelection::caret(DocPos {
            offset: range.start,
            ..pos.clone()
        }),
    )
}

/// 设置/清除 callout 头（`None` 变普通引用；未编辑的 raw 保留原样）。
pub fn set_callout_head(
    doc: &RichDoc,
    block_id: BlockId,
    head: Option<(CalloutKind, Option<&str>)>,
    selection: &DocSelection,
) -> Result<EditPlan, EditError> {
    validate_selection(doc, selection)?;
    let mut work = doc.clone();
    let block = work
        .find_block_mut(block_id)
        .ok_or_else(|| EditError::InvalidPosition(format!("unknown block id {block_id}")))?;
    let BlockKind::Blockquote { callout } = &mut block.kind else {
        return Err(EditError::Unsupported("block is not a blockquote".into()));
    };
    *callout = match head {
        Some((kind, title)) => {
            if title.is_some_and(|value| value.contains(['\n', '\r'])) {
                return Err(EditError::InvalidText(
                    "callout title must be single line".into(),
                ));
            }
            Some(CalloutHead {
                raw: format_head(kind, title),
            })
        }
        None => None,
    };
    finish_plan(doc, work, EditKind::Structure, selection.clone())
}

/// 修改行内公式对象的 TeX 源码（`pos` 落在对象 run 起点或终点）。
pub fn set_inline_math(doc: &RichDoc, pos: &DocPos, tex: &str) -> Result<EditPlan, EditError> {
    validate_pos(doc, pos)?;
    if tex.trim().is_empty() {
        return Err(EditError::InvalidText("math source is empty".into()));
    }
    if tex.contains('\n') {
        return Err(EditError::Unsupported(
            "inline math cannot contain newlines".into(),
        ));
    }
    // 裸 `$` 会破坏 `$...$` 行内定界（审计 27·5）
    if tex.contains('$') {
        return Err(EditError::InvalidText(
            "inline math cannot contain dollar sign".into(),
        ));
    }
    let mut work = doc.clone();
    let text = work
        .text_at_mut(pos)
        .ok_or_else(|| EditError::InvalidPosition("math target missing".into()))?;
    let range = object_run_at(text, pos.offset)
        .ok_or_else(|| EditError::Unsupported("caret is not on an inline object".into()))?;
    let is_math = text
        .runs
        .iter()
        .find(|run| run.range == range)
        .is_some_and(|run| matches!(run.marks.inline, Some(InlineObject::Math(_))));
    if !is_math {
        return Err(EditError::Unsupported(
            "inline object is not a formula".into(),
        ));
    }
    if let Some(run) = text.runs.iter_mut().find(|run| run.range == range) {
        run.marks.inline = Some(InlineObject::Math(tex.to_owned()));
    }
    finish_plan(
        doc,
        work,
        EditKind::Format,
        DocSelection::caret(DocPos {
            offset: range.start,
            ..pos.clone()
        }),
    )
}

/// 把顶层/嵌套源码框块的源字符串替换为 `text`，选区落 `(block_id, Text, offset)`。
pub fn set_source_block(
    doc: &RichDoc,
    block_id: BlockId,
    text: &str,
    offset: usize,
    kind: EditKind,
) -> Result<EditPlan, EditError> {
    if offset > text.len() || !text.is_char_boundary(offset) {
        return Err(EditError::InvalidPosition(format!(
            "source offset {offset} invalid for length {}",
            text.len()
        )));
    }
    if text.contains(OBJECT_CHAR) {
        return Err(EditError::InvalidText("text contains U+FFFC".into()));
    }
    let mut work = doc.clone();
    let (top, indices) = locate_block(&work, block_id)
        .ok_or_else(|| EditError::InvalidPosition(format!("unknown block id {block_id}")))?;
    let block = work
        .find_block_mut(block_id)
        .ok_or_else(|| EditError::InvalidPosition(format!("unknown block id {block_id}")))?;
    // 空 frontmatter 无法导出合法 `---` 头：拒绝并保持原值（W4 边界）。
    if matches!(block.kind, BlockKind::Frontmatter { .. }) && text.trim().is_empty() {
        return Err(EditError::InvalidText(
            "frontmatter source cannot be empty".into(),
        ));
    }
    // 空 Definition 无合法 Markdown 表示（Phase-20 M2）：拒绝并保持原值。
    if matches!(block.kind, BlockKind::Definition { .. }) && text.trim().is_empty() {
        return Err(EditError::InvalidText(
            "definition source cannot be empty".into(),
        ));
    }
    let field = crate::document::model::source_text_mut(block)
        .ok_or_else(|| EditError::Unsupported("block has no editable source".into()))?;
    *field = text.to_owned();
    finish_plan(
        doc,
        work,
        kind,
        DocSelection::caret(DocPos {
            block: top,
            path: path_from_indices(&indices, PlacePath::Text),
            offset,
        }),
    )
}

/// 修改代码块围栏语言（空/纯空白等价清除为无语言）。
pub fn set_code_language(
    doc: &RichDoc,
    block_id: BlockId,
    language: Option<&str>,
    selection: &DocSelection,
) -> Result<EditPlan, EditError> {
    validate_selection(doc, selection)?;
    let mut work = doc.clone();
    let block = work
        .find_block_mut(block_id)
        .ok_or_else(|| EditError::InvalidPosition(format!("unknown block id {block_id}")))?;
    let BlockKind::CodeBlock { lang } = &mut block.kind else {
        return Err(EditError::Unsupported("block is not a code block".into()));
    };
    // 语言含反引号会破坏围栏闭合（审计 27·5）
    if language.is_some_and(|value| value.trim().contains('`')) {
        return Err(EditError::InvalidText(
            "code language contains backtick".into(),
        ));
    }
    *lang = language
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    finish_plan(doc, work, EditKind::Structure, selection.clone())
}
