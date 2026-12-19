//! 纯文本粘贴（W3）：单换行在段内转硬换行（`InlineObject::Break`），空行分段；
//! 代码块保留原始换行；多段粘贴仅支持顶层段落（首段并入当前段、末段承接原文尾部）。

use crate::edit::{EditError, leaf_block_ref, validate_pos};
use crate::model::*;

/// 把规范化换行后的纯文本拆成段落片段：每段内单换行以 U+FFFC `Break` 连接，空行分段，
/// 忽略首尾空行与连续空行。单行（含仅空白）仍是一个片段。
pub(crate) fn parse_fragments(text: &str) -> Vec<RichText> {
    if !text.contains('\n') {
        return vec![RichText::plain(text)];
    }
    let mut fragments: Vec<RichText> = Vec::new();
    let mut lines: Vec<&str> = Vec::new();
    let flush = |lines: &mut Vec<&str>, out: &mut Vec<RichText>| {
        if lines.is_empty() {
            return;
        }
        let mut rich = RichText::default();
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                let marks = Marks {
                    inline: Some(InlineObject::Break { hard: true }),
                    ..Marks::default()
                };
                rich.push(&OBJECT_CHAR.to_string(), marks);
            }
            rich.push(line, Marks::default());
        }
        out.push(rich);
        lines.clear();
    };
    for line in text.split('\n') {
        if line.trim().is_empty() {
            flush(&mut lines, &mut fragments);
        } else {
            lines.push(line);
        }
    }
    flush(&mut lines, &mut fragments);
    fragments
}

fn insert_fragment(rich: &mut RichText, offset: usize, fragment: &RichText) -> usize {
    let tail = rich.split_off(offset);
    let inserted = fragment.text.len();
    rich.append(fragment.clone());
    rich.append(tail);
    offset + inserted
}

fn blocks_from_fragments(work: &mut RichDoc, fragments: &[RichText]) -> DocPos {
    let mut last = DocPos::start();
    for fragment in fragments {
        let id = work.alloc_id();
        let mut block = Block::new(BlockKind::Paragraph, fragment.clone(), Vec::new());
        block.id = id;
        last = DocPos {
            block: id,
            path: PlacePath::Text,
            offset: block.text.text.len(),
        };
        work.blocks.push(block);
    }
    last
}

pub(crate) fn paste_in_work(
    work: &mut RichDoc,
    selection: &DocSelection,
    text: &str,
) -> Result<DocPos, EditError> {
    let fragments = parse_fragments(text);
    if fragments.is_empty() {
        return Err(EditError::InvalidText(
            "paste contains only blank lines".into(),
        ));
    }
    if work.blocks.is_empty() {
        return Ok(blocks_from_fragments(work, &fragments));
    }
    let (start, _) = work.ordered_selection(selection);
    let kind = leaf_block_ref(work, &start)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
    if matches!(kind, BlockKind::CodeBlock { .. }) {
        return crate::mutation::insert_text_in_work(work, selection, text);
    }
    let caret = if selection.is_empty() {
        selection.caret.clone()
    } else {
        let caret = crate::mutation::delete_selection_in_work(work, selection)?;
        if work.blocks.is_empty() {
            return Ok(blocks_from_fragments(work, &fragments));
        }
        caret
    };
    validate_pos(work, &caret)?;
    let target_kind = leaf_block_ref(work, &caret)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
    let multi_line = fragments.len() > 1 || fragments[0].text.contains(OBJECT_CHAR);
    if matches!(target_kind, BlockKind::Heading { .. }) && multi_line {
        return Err(EditError::Unsupported(
            "multi-line paste inside a heading".into(),
        ));
    }
    if matches!(target_kind, BlockKind::Table { .. }) && multi_line {
        return Err(EditError::Unsupported(
            "multi-line paste inside a table cell".into(),
        ));
    }
    if fragments.len() == 1 {
        let rich = work
            .text_at_mut(&caret)
            .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
        let new_offset = insert_fragment(rich, caret.offset, &fragments[0]);
        return Ok(DocPos {
            offset: new_offset,
            ..caret
        });
    }
    if caret.path != PlacePath::Text {
        return Err(EditError::Unsupported(
            "multi-paragraph paste inside a nested block".into(),
        ));
    }
    if !matches!(target_kind, BlockKind::Paragraph) {
        return Err(EditError::Unsupported(
            "multi-paragraph paste requires a paragraph".into(),
        ));
    }
    let top_index = work
        .top_index(caret.block)
        .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
    let mut tail = {
        let rich = work
            .text_at_mut(&caret)
            .ok_or_else(|| EditError::InvalidPosition("paste target missing".into()))?;
        let tail = rich.split_off(caret.offset);
        rich.append(fragments[0].clone());
        Some(tail)
    };
    let count = fragments.len();
    let mut new_blocks = Vec::with_capacity(count - 1);
    let mut last_caret = DocPos::start();
    for (index, fragment) in fragments.iter().enumerate().skip(1) {
        let id = work.alloc_id();
        let mut rich = fragment.clone();
        let caret_offset = rich.text.len();
        if index + 1 == count
            && let Some(tail) = tail.take()
        {
            rich.append(tail);
        }
        let mut block = Block::new(BlockKind::Paragraph, rich, Vec::new());
        block.id = id;
        last_caret = DocPos {
            block: id,
            path: PlacePath::Text,
            offset: caret_offset,
        };
        new_blocks.push(block);
    }
    work.blocks.splice(top_index + 1..top_index + 1, new_blocks);
    Ok(last_caret)
}
