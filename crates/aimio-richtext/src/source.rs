//! W4 源码框与代码块语言规则：整体替换 MathBlock/HtmlBlock/… 源字符串、改代码围栏语言。

use std::ops::Range;

use crate::edit::{EditError, EditKind, EditPlan, finish_plan, validate_pos, validate_selection};
use crate::model::*;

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
    let title = {
        let run = text
            .runs
            .iter()
            .find(|run| run.range == range)
            .ok_or_else(|| EditError::InvalidPosition("object run missing".into()))?;
        match &run.marks.inline {
            Some(InlineObject::Image { title, .. }) => title.clone(),
            _ => {
                return Err(EditError::Unsupported(
                    "inline object is not an image".into(),
                ));
            }
        }
    };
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
    let field = crate::model::source_text_mut(block)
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
    *lang = language
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    finish_plan(doc, work, EditKind::Structure, selection.clone())
}
