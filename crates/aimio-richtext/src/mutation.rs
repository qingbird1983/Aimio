//! 编辑规则在模型克隆上的变更实现（供 `edit` 的纯函数规划调用）。

use crate::edit::{EditError, leaf_block_ref, validate_pos, validate_selection};
use crate::model::*;

fn prune_empty_paragraph(work: &mut RichDoc, at: &DocPos) -> bool {
    if at.path == PlacePath::Text {
        let Some(top_index) = work.top_index(at.block) else {
            return false;
        };
        let empty = work.blocks.get(top_index).is_some_and(|block| {
            block.kind.is_paragraph() && block.text.is_empty() && block.children.is_empty()
        });
        if empty {
            work.blocks.remove(top_index);
            return true;
        }
        return false;
    }
    let Some(top_index) = work.top_index(at.block) else {
        return false;
    };
    prune_nested(&mut work.blocks[top_index].children, &at.path)
}

fn prune_nested(children: &mut Vec<Block>, path: &PlacePath) -> bool {
    match path {
        PlacePath::Child(index, rest) => {
            let at = *index as usize;
            if at >= children.len() {
                return false;
            }
            if matches!(**rest, PlacePath::Text) {
                let empty = children[at].kind.is_paragraph()
                    && children[at].text.is_empty()
                    && children[at].children.is_empty();
                if empty {
                    children.remove(at);
                    return true;
                }
                return false;
            }
            prune_nested(&mut children[at].children, rest)
        }
        _ => false,
    }
}

fn caret_after_removal(work: &RichDoc, leaf_ordinal: Option<usize>) -> DocPos {
    let leaves = work.editable_leaves();
    match leaf_ordinal {
        Some(ordinal) if ordinal < leaves.len() => leaves[ordinal].0.clone(),
        _ => leaves
            .last()
            .map(|(_, end)| end.clone())
            .unwrap_or_else(DocPos::start),
    }
}

// ---------------------------------------------------------------------------
// 模型变更（在克隆文档上操作；投影由 finish_plan 统一补丁）
// ---------------------------------------------------------------------------

fn fix_empty_task_items(blocks: &mut [Block]) {
    for block in blocks {
        fix_empty_task_items(&mut block.children);
        if matches!(block.kind, BlockKind::ListItem { checked: Some(_) })
            && block.children.is_empty()
        {
            block.kind = BlockKind::ListItem { checked: None };
        }
    }
}

pub(crate) fn delete_selection_in_work(
    work: &mut RichDoc,
    selection: &DocSelection,
) -> Result<DocPos, EditError> {
    if work.blocks.is_empty() {
        return Err(EditError::InvalidPosition("document is empty".into()));
    }
    validate_selection(work, selection)?;
    if selection.is_empty() {
        return Err(EditError::EmptySelection);
    }
    let (start, end) = work.ordered_selection(selection);
    let leaves_before = work.editable_leaves();
    let leaf_ordinal = leaves_before.iter().position(|(leaf_start, _)| {
        leaf_start.block == start.block && leaf_start.path == start.path
    });
    let same_leaf = start.block == end.block && start.path == end.path;
    if same_leaf {
        let text = work
            .text_at_mut(&start)
            .ok_or_else(|| EditError::InvalidPosition("selection leaf missing".into()))?;
        text.delete_range(start.offset..end.offset);
        let removed = prune_empty_paragraph(work, &start);
        if removed {
            fix_empty_task_items(&mut work.blocks);
            return Ok(caret_after_removal(work, leaf_ordinal));
        }
        return Ok(DocPos {
            offset: start.offset,
            ..start
        });
    }
    // 同一表格内跨单元格选区：截断首格、清中间格、删末格前缀。
    if start.block == end.block
        && matches!(start.path, PlacePath::Cell(_))
        && matches!(end.path, PlacePath::Cell(_))
    {
        let (PlacePath::Cell(start_cell), PlacePath::Cell(end_cell)) = (&start.path, &end.path)
        else {
            unreachable!()
        };
        if start_cell < end_cell {
            if let Some(text) = work.text_at_mut(&start) {
                text.truncate(start.offset);
            }
            for cell in (*start_cell + 1)..*end_cell {
                let mid = DocPos {
                    block: start.block,
                    path: PlacePath::Cell(cell),
                    offset: 0,
                };
                if let Some(text) = work.text_at_mut(&mid) {
                    text.text.clear();
                    text.runs.clear();
                }
            }
            if let Some(text) = work.text_at_mut(&end) {
                text.delete_range(0..end.offset);
            }
            return Ok(DocPos {
                offset: start.offset,
                ..start
            });
        }
    }
    // 顶层可编辑叶块之间跨块选区：末块后缀并入首块、删中间顶层块。
    if start.path == PlacePath::Text && end.path == PlacePath::Text {
        let (Some(start_index), Some(end_index)) =
            (work.top_index(start.block), work.top_index(end.block))
        else {
            return Err(EditError::InvalidPosition("unknown block id".into()));
        };
        if start_index < end_index {
            let start_ok = matches!(
                work.blocks[start_index].kind,
                BlockKind::Paragraph | BlockKind::Heading { .. }
            );
            let end_ok = matches!(
                work.blocks[end_index].kind,
                BlockKind::Paragraph | BlockKind::Heading { .. }
            );
            if start_ok && end_ok {
                let tail = {
                    let text = work.text_at_mut(&end).ok_or_else(|| {
                        EditError::InvalidPosition("selection end leaf missing".into())
                    })?;
                    text.split_off(end.offset)
                };
                {
                    let text = work.text_at_mut(&start).ok_or_else(|| {
                        EditError::InvalidPosition("selection start leaf missing".into())
                    })?;
                    text.truncate(start.offset);
                    text.append(tail);
                }
                work.blocks.drain(start_index + 1..=end_index);
                let collapsed = DocPos {
                    offset: start.offset,
                    ..start.clone()
                };
                let removed = prune_empty_paragraph(work, &collapsed);
                if removed {
                    fix_empty_task_items(&mut work.blocks);
                    return Ok(caret_after_removal(work, leaf_ordinal));
                }
                return Ok(collapsed);
            }
        }
    }
    Err(EditError::Unsupported(
        "cross-leaf selection spans unsupported structure".into(),
    ))
}

pub(crate) fn insert_text_in_work(
    work: &mut RichDoc,
    selection: &DocSelection,
    text: &str,
) -> Result<DocPos, EditError> {
    if work.blocks.is_empty() {
        if text.contains('\n') {
            return Err(EditError::Unsupported(
                "newline insertion requires a code block".into(),
            ));
        }
        let id = work.alloc_id();
        let mut rich = RichText::default();
        rich.push(text, Marks::default());
        let mut block = Block::new(BlockKind::Paragraph, rich, Vec::new());
        block.id = id;
        work.blocks.push(block);
        return Ok(DocPos {
            block: id,
            path: PlacePath::Text,
            offset: text.len(),
        });
    }
    let caret = if selection.is_empty() {
        selection.caret.clone()
    } else {
        let caret = delete_selection_in_work(work, selection)?;
        if work.blocks.is_empty() {
            if text.contains('\n') {
                return Err(EditError::Unsupported(
                    "newline insertion requires a code block".into(),
                ));
            }
            let id = work.alloc_id();
            let mut rich = RichText::default();
            rich.push(text, Marks::default());
            let mut block = Block::new(BlockKind::Paragraph, rich, Vec::new());
            block.id = id;
            work.blocks.push(block);
            return Ok(DocPos {
                block: id,
                path: PlacePath::Text,
                offset: text.len(),
            });
        }
        caret
    };
    validate_pos(work, &caret)?;
    if text.contains('\n')
        && leaf_block_ref(work, &caret)
            .is_none_or(|block| !matches!(block.kind, BlockKind::CodeBlock { .. }))
    {
        return Err(EditError::Unsupported(
            "newline insertion requires a code block".into(),
        ));
    }
    let rich = work
        .text_at_mut(&caret)
        .ok_or_else(|| EditError::InvalidPosition("insert target leaf missing".into()))?;
    rich.insert_text(caret.offset, text, Marks::default());
    Ok(DocPos {
        offset: caret.offset + text.len(),
        ..caret
    })
}
