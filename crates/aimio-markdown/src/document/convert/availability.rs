//! 块转换/插入的可用性查询（Phase-13 M1c；工具栏转换下拉与右键菜单禁用态共用，零 UI）。

use super::BlockTarget;
use crate::document::model::*;

fn top_blocks<'a>(doc: &'a RichDoc, selection: &DocSelection) -> Vec<&'a Block> {
    if doc.blocks.is_empty() {
        return Vec::new();
    }
    let (start, end) = doc.ordered_selection(selection);
    let (Some(a), Some(b)) = (doc.top_index(start.block), doc.top_index(end.block)) else {
        return Vec::new();
    };
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    doc.blocks
        .get(lo..=hi)
        .map(|slice| slice.iter().collect())
        .unwrap_or_default()
}

fn convert_allowed(block: &Block, target: BlockTarget) -> bool {
    let text = &block.text.text;
    let has_object = text.contains(OBJECT_CHAR);
    match target {
        BlockTarget::Paragraph => match &block.kind {
            BlockKind::Paragraph | BlockKind::Heading { .. } => true,
            BlockKind::CodeBlock { .. } => !has_object,
            BlockKind::List { .. } | BlockKind::Blockquote { .. } => true,
            _ => false,
        },
        BlockTarget::Heading(_) => match &block.kind {
            BlockKind::Paragraph
            | BlockKind::Heading { .. }
            | BlockKind::List { .. }
            | BlockKind::Blockquote { .. } => true,
            BlockKind::CodeBlock { .. } => {
                !has_object && !text.contains('\n') && !text.contains('\r')
            }
            _ => false,
        },
        BlockTarget::BulletList | BlockTarget::OrderedList | BlockTarget::TaskList => {
            match &block.kind {
                BlockKind::Paragraph
                | BlockKind::Heading { .. }
                | BlockKind::List { .. }
                | BlockKind::Blockquote { .. } => true,
                BlockKind::CodeBlock { .. } => !has_object,
                _ => false,
            }
        }
        BlockTarget::Blockquote => match &block.kind {
            BlockKind::Paragraph
            | BlockKind::Heading { .. }
            | BlockKind::List { .. }
            | BlockKind::Blockquote { .. } => true,
            BlockKind::CodeBlock { .. } => !has_object,
            _ => false,
        },
        BlockTarget::CodeBlock => match &block.kind {
            BlockKind::Paragraph | BlockKind::Heading { .. } => !has_object,
            BlockKind::Blockquote { .. } => block.children.iter().all(|child| {
                matches!(child.kind, BlockKind::Paragraph) && !child.text.text.contains(OBJECT_CHAR)
            }),
            BlockKind::CodeBlock { .. } => true,
            _ => false,
        },
        BlockTarget::ThematicBreak => false,
    }
}

/// 选区覆盖的顶层块是否都允许转换为 `target`（空文档/无效选区为 `false`）。
pub fn can_convert_target(doc: &RichDoc, selection: &DocSelection, target: BlockTarget) -> bool {
    let blocks = top_blocks(doc, selection);
    !blocks.is_empty() && blocks.iter().all(|block| convert_allowed(block, target))
}

/// 当前选区是否允许插入新块（空文档允许；顶层段落/标题的文本叶才允许）。
pub fn can_insert_block(doc: &RichDoc, selection: &DocSelection) -> bool {
    if doc.blocks.is_empty() {
        return true;
    }
    let pos = if selection.is_empty() {
        selection.caret.clone()
    } else {
        doc.ordered_selection(selection).0
    };
    if pos.path != PlacePath::Text {
        return false;
    }
    let Some(index) = doc.top_index(pos.block) else {
        return false;
    };
    doc.blocks
        .get(index)
        .is_some_and(|block| matches!(block.kind, BlockKind::Paragraph | BlockKind::Heading { .. }))
}
