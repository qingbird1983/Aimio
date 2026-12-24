//! 嵌套容器内块转换与插入（Phase-20 M2）：局部兄弟块作用域，不脱出容器。
//!
//! 作用域规则：
//! - 选区两端同属一个顶层块且路径含 `Child`（容器内）→ 容器内作用域；
//! - 顶层 `List` 控目标（段落 / 三种列表）与顶层 `Blockquote` 控目标（段落 / 引用）沿用顶层
//!   容器级转换（保留列表类型切换/解散与引用退出）；其余目标在最近公共父容器的局部兄弟块上
//!   转换，结果仍在容器内；
//! - 局部转换/插入不得让容器变空（不变量守卫兜底）。

use std::ops::Range;

use crate::document::edit::{EditError, EditKind, EditPlan, finish_plan, leaf_block_ref};
use crate::document::model::*;
use crate::document::mutation::merge_adjacent_lists;

use super::apply::{build_insert_blocks, convert_one, merge_list, merge_quote};
use super::availability::convert_allowed;
use super::{BlockTarget, ConvertOptions, InsertBlock, MergeMode, MergeTag};

pub(super) enum ConvertScope {
    /// 交给既有顶层容器级转换逻辑（顶层 List/Blockquote 控目标）。
    Container,
    /// 局部兄弟块作用域（`range` 为父容器 children 下标，含两端）。
    Local {
        parent_steps: Vec<u32>,
        range: Range<usize>,
    },
    Unsupported,
}

fn has_child(path: &PlacePath) -> bool {
    matches!(path, PlacePath::Child(..))
}

/// 路径的 Child 索引序列；终点为 `Text` 才返回 `Some`（`Cell` 返回 `None`）。
pub(super) fn text_steps(path: &PlacePath) -> Option<Vec<u32>> {
    fn walk(path: &PlacePath, out: &mut Vec<u32>) -> bool {
        match path {
            PlacePath::Text => true,
            PlacePath::Cell(_) => false,
            PlacePath::Child(index, rest) => {
                out.push(*index);
                if walk(rest, out) {
                    true
                } else {
                    out.pop();
                    false
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(path, &mut out).then_some(out)
}

fn is_list_target(target: BlockTarget) -> bool {
    matches!(
        target,
        BlockTarget::BulletList | BlockTarget::OrderedList | BlockTarget::TaskList
    )
}

fn pos_eq(left: &DocPos, right: &DocPos) -> bool {
    left.block == right.block && left.path == right.path && left.offset == right.offset
}

fn container_children<'a>(
    doc: &'a RichDoc,
    top_id: BlockId,
    parent_steps: &[u32],
) -> Option<&'a [Block]> {
    let mut node = doc.find_block(top_id)?;
    for &index in parent_steps {
        node = node.children.get(index as usize)?;
    }
    Some(&node.children)
}

fn container_children_mut<'a>(
    doc: &'a mut RichDoc,
    top_id: BlockId,
    parent_steps: &[u32],
) -> Option<&'a mut Vec<Block>> {
    let top_index = doc.top_index(top_id)?;
    let mut node = doc.blocks.get_mut(top_index)?;
    for &index in parent_steps {
        node = node.children.get_mut(index as usize)?;
    }
    Some(&mut node.children)
}

/// 判定容器内选区的作用域（`None` = 非嵌套选区，走既有顶层逻辑）。
pub(super) fn convert_scope(
    doc: &RichDoc,
    selection: &DocSelection,
    target: BlockTarget,
) -> Option<ConvertScope> {
    let (start, end) = doc.ordered_selection(selection);
    if start.block != end.block {
        return None;
    }
    if !has_child(&start.path) && !has_child(&end.path) {
        return None;
    }
    let Some(start_steps) = text_steps(&start.path) else {
        return Some(ConvertScope::Unsupported);
    };
    let Some(end_steps) = text_steps(&end.path) else {
        return Some(ConvertScope::Unsupported);
    };
    let top_index = doc.top_index(start.block)?;
    let top_kind = &doc.blocks.get(top_index)?.kind;
    if matches!(top_kind, BlockKind::List { .. })
        && (matches!(target, BlockTarget::Paragraph) || is_list_target(target))
    {
        return Some(ConvertScope::Container);
    }
    if matches!(top_kind, BlockKind::Blockquote { .. })
        && matches!(target, BlockTarget::Paragraph | BlockTarget::Blockquote)
    {
        return Some(ConvertScope::Container);
    }
    let common = start_steps
        .iter()
        .zip(end_steps.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let (parent_steps, lo, hi) = if common == start_steps.len() && common == end_steps.len() {
        let Some((&last, parent)) = start_steps.split_last() else {
            return Some(ConvertScope::Unsupported);
        };
        (parent.to_vec(), last as usize, last as usize)
    } else if common < start_steps.len() && common < end_steps.len() {
        (
            start_steps[..common].to_vec(),
            start_steps[common] as usize,
            end_steps[common] as usize,
        )
    } else {
        return Some(ConvertScope::Unsupported);
    };
    let Some(children) = container_children(doc, start.block, &parent_steps) else {
        return Some(ConvertScope::Unsupported);
    };
    if lo > hi || hi >= children.len() {
        return Some(ConvertScope::Unsupported);
    }
    Some(ConvertScope::Local {
        parent_steps,
        range: lo..hi + 1,
    })
}

pub(super) fn can_convert_local(
    doc: &RichDoc,
    top_id: BlockId,
    parent_steps: &[u32],
    range: Range<usize>,
    target: BlockTarget,
) -> bool {
    if matches!(target, BlockTarget::ThematicBreak) {
        return false;
    }
    let Some(children) = container_children(doc, top_id, parent_steps) else {
        return false;
    };
    let Some(blocks) = children.get(range) else {
        return false;
    };
    !blocks.is_empty() && blocks.iter().all(|block| convert_allowed(block, target))
}

/// 嵌套选区是否允许插入块（`None` = 非嵌套路径，交顶层判定）。
pub(super) fn can_insert_nested(doc: &RichDoc, selection: &DocSelection) -> Option<bool> {
    let (start, _) = doc.ordered_selection(selection);
    let pos = if selection.is_empty() {
        &selection.caret
    } else {
        &start
    };
    if !has_child(&pos.path) {
        return None;
    }
    let Some(steps) = text_steps(&pos.path) else {
        return Some(false);
    };
    if steps.is_empty() {
        return None;
    }
    let Some(block) = leaf_block_ref(doc, pos) else {
        return Some(false);
    };
    Some(matches!(
        block.kind,
        BlockKind::Paragraph | BlockKind::Heading { .. }
    ))
}

pub(super) fn is_nested_text_caret(caret: &DocPos) -> bool {
    has_child(&caret.path) && text_steps(&caret.path).is_some()
}

fn local_first_pos(
    block: &Block,
    top_id: BlockId,
    parent_steps: &[u32],
    local_idx: usize,
) -> Option<DocPos> {
    let mut indices = parent_steps.to_vec();
    indices.push(local_idx as u32);
    first_pos_in_block(block, top_id, &mut indices)
}

fn local_last_pos(
    block: &Block,
    top_id: BlockId,
    parent_steps: &[u32],
    local_idx: usize,
) -> Option<DocPos> {
    let mut indices = parent_steps.to_vec();
    indices.push(local_idx as u32);
    last_pos_in_block(block, top_id, &mut indices)
}

fn nested_care_pos(
    work: &RichDoc,
    top_id: BlockId,
    parent_steps: &[u32],
    local_idx: usize,
    block: &Block,
    desired_offset: usize,
) -> DocPos {
    let mut indices = parent_steps.to_vec();
    indices.push(local_idx as u32);
    if let Some(source) = source_text(block) {
        let mut offset = desired_offset.min(source.len());
        while offset > 0 && !source.is_char_boundary(offset) {
            offset -= 1;
        }
        return DocPos {
            block: top_id,
            path: path_from_indices(&indices, PlacePath::Text),
            offset,
        };
    }
    if let Some(pos) = first_pos_in_block(block, top_id, &mut indices) {
        let offset = work.text_at(&pos).map_or(0, |text| {
            let mut offset = desired_offset.min(text.text.len());
            while offset > 0 && !text.text.is_char_boundary(offset) {
                offset -= 1;
            }
            offset
        });
        return DocPos { offset, ..pos };
    }
    DocPos {
        block: top_id,
        path: path_from_indices(&indices, PlacePath::Text),
        offset: 0,
    }
}

/// 局部块转换：在 `parent_steps` 指向的容器 children 内替换 `range` 的局部兄弟块。
#[allow(clippy::too_many_arguments)]
pub(super) fn set_block_kind_local(
    doc: &RichDoc,
    mut work: RichDoc,
    sel_start: &DocPos,
    sel_end: &DocPos,
    parent_steps: Vec<u32>,
    range: Range<usize>,
    target: BlockTarget,
    options: &ConvertOptions,
    desired_offset: usize,
) -> Result<EditPlan, EditError> {
    let top_id = sel_start.block;
    let mut lo = range.start;
    let mut hi = range.end.saturating_sub(1);
    if range.start >= range.end {
        return Err(EditError::Unsupported(
            "selection covers no nested blocks".into(),
        ));
    }
    if lo < hi {
        let Some(children) = container_children(&work, top_id, &parent_steps) else {
            return Err(EditError::InvalidPosition(
                "nested parent container missing".into(),
            ));
        };
        if local_last_pos(&children[lo], top_id, &parent_steps, lo)
            .is_some_and(|pos| pos_eq(&pos, sel_start))
        {
            lo += 1;
        }
        if local_first_pos(&children[hi], top_id, &parent_steps, hi)
            .is_some_and(|pos| pos_eq(&pos, sel_end))
        {
            if hi == 0 {
                return Err(EditError::Unsupported(
                    "selection covers no nested blocks".into(),
                ));
            }
            hi -= 1;
        }
        if lo > hi {
            return Err(EditError::Unsupported(
                "selection covers no nested blocks".into(),
            ));
        }
    }
    let old_blocks: Vec<Block> = {
        let Some(children) = container_children(&work, top_id, &parent_steps) else {
            return Err(EditError::InvalidPosition(
                "nested parent container missing".into(),
            ));
        };
        children
            .get(lo..=hi)
            .ok_or_else(|| EditError::InvalidPosition("nested block range missing".into()))?
            .to_vec()
    };
    if old_blocks
        .iter()
        .any(|block| !super::is_convertible_source(&block.kind))
    {
        return Err(EditError::Unsupported(
            "block kind cannot be converted".into(),
        ));
    }
    let mut out: Vec<Block> = Vec::new();
    let mut last_tag = MergeTag::None;
    for old in old_blocks {
        let (pieces, mode) = convert_one(&mut work, old, target, options)?;
        match mode {
            MergeMode::List => {
                if last_tag == MergeTag::List {
                    merge_list(&mut out, pieces);
                } else {
                    out.extend(pieces);
                }
                last_tag = MergeTag::List;
            }
            MergeMode::Quote => {
                if last_tag == MergeTag::Quote {
                    merge_quote(&mut out, pieces);
                } else {
                    out.extend(pieces);
                }
                last_tag = MergeTag::Quote;
            }
            MergeMode::None => {
                out.extend(pieces);
                last_tag = MergeTag::None;
            }
        }
    }
    let Some(children) = container_children_mut(&mut work, top_id, &parent_steps) else {
        return Err(EditError::InvalidPosition(
            "nested parent container missing".into(),
        ));
    };
    children.splice(lo..=hi, out);
    merge_adjacent_lists(children);
    let Some(children) = container_children(&work, top_id, &parent_steps) else {
        return Err(EditError::InvalidPosition(
            "nested parent container missing".into(),
        ));
    };
    if children.is_empty() {
        return Err(EditError::Invariant(
            "nested container became empty after conversion".into(),
        ));
    }
    let index = lo.min(children.len() - 1);
    let caret = nested_care_pos(
        &work,
        top_id,
        &parent_steps,
        index,
        &children[index],
        desired_offset,
    );
    finish_plan(doc, work, EditKind::Structure, DocSelection::caret(caret))
}

/// 局部块插入：在嵌套段落/标题处拆分插入新块（空段落则替换），结果留在容器内。
pub(super) fn insert_block_nested(
    doc: &RichDoc,
    mut work: RichDoc,
    caret: &DocPos,
    block: InsertBlock,
) -> Result<EditPlan, EditError> {
    let Some(steps) = text_steps(&caret.path) else {
        return Err(EditError::Unsupported(
            "insert target is not a nested text leaf".into(),
        ));
    };
    let Some((&last, parent_slice)) = steps.split_last() else {
        return Err(EditError::Unsupported(
            "insert requires a paragraph or heading".into(),
        ));
    };
    let parent_steps = parent_slice.to_vec();
    let local_idx = last as usize;
    let top_id = caret.block;
    let Some(local_block) = leaf_block_ref(&work, caret) else {
        return Err(EditError::InvalidPosition(
            "insert target block missing".into(),
        ));
    };
    let kind = local_block.kind.clone();
    if !matches!(kind, BlockKind::Paragraph | BlockKind::Heading { .. }) {
        return Err(EditError::Unsupported(
            "insert requires a paragraph or heading".into(),
        ));
    }
    let offset = caret.offset;
    let len = local_block.text.text.len();
    if offset > len || !local_block.text.text.is_char_boundary(offset) {
        return Err(EditError::InvalidRange(
            "insert caret offset is invalid".into(),
        ));
    }
    let blank = matches!(kind, BlockKind::Paragraph)
        && local_block.text.text.is_empty()
        && local_block.children.is_empty();
    let is_break = matches!(block, InsertBlock::ThematicBreak);
    let mut new_blocks = build_insert_blocks(&mut work, block)?;
    if blank {
        let care = if is_break {
            let para = super::new_para(&mut work, RichText::default());
            new_blocks.push(para);
            let count = new_blocks.len();
            nested_care_pos(
                &work,
                top_id,
                &parent_steps,
                local_idx + count - 1,
                &new_blocks[count - 1],
                0,
            )
        } else {
            nested_care_pos(&work, top_id, &parent_steps, local_idx, &new_blocks[0], 0)
        };
        let Some(children) = container_children_mut(&mut work, top_id, &parent_steps) else {
            return Err(EditError::InvalidPosition(
                "nested parent container missing".into(),
            ));
        };
        children.splice(local_idx..=local_idx, new_blocks);
        return finish_plan(doc, work, EditKind::Structure, DocSelection::caret(care));
    }
    // 段首/段尾插入：直接在当前块前/后拼接，不产生空段落壳。
    if offset == 0 || offset == len {
        let at = if offset == 0 {
            local_idx
        } else {
            local_idx + 1
        };
        let care = if is_break {
            let para = super::new_para(&mut work, RichText::default());
            new_blocks.push(para);
            let count = new_blocks.len();
            nested_care_pos(
                &work,
                top_id,
                &parent_steps,
                at + count - 1,
                &new_blocks[count - 1],
                0,
            )
        } else {
            nested_care_pos(&work, top_id, &parent_steps, at, &new_blocks[0], 0)
        };
        let Some(children) = container_children_mut(&mut work, top_id, &parent_steps) else {
            return Err(EditError::InvalidPosition(
                "nested parent container missing".into(),
            ));
        };
        children.splice(at..at, new_blocks);
        return finish_plan(doc, work, EditKind::Structure, DocSelection::caret(care));
    }
    let tail = {
        let Some(children) = container_children_mut(&mut work, top_id, &parent_steps) else {
            return Err(EditError::InvalidPosition(
                "nested parent container missing".into(),
            ));
        };
        let Some(current) = children.get_mut(local_idx) else {
            return Err(EditError::InvalidPosition(
                "nested insert block missing".into(),
            ));
        };
        let mut tail = current.text.split_off(offset);
        tail.trim_edge_breaks();
        current.text.trim_edge_breaks();
        tail
    };
    let tail_id = work.alloc_id();
    let mut tail_block = Block::new(BlockKind::Paragraph, tail, Vec::new());
    tail_block.id = tail_id;
    let care = if is_break {
        nested_care_pos(
            &work,
            top_id,
            &parent_steps,
            local_idx + 1 + new_blocks.len(),
            &tail_block,
            0,
        )
    } else {
        nested_care_pos(
            &work,
            top_id,
            &parent_steps,
            local_idx + 1,
            &new_blocks[0],
            0,
        )
    };
    new_blocks.push(tail_block);
    let Some(children) = container_children_mut(&mut work, top_id, &parent_steps) else {
        return Err(EditError::InvalidPosition(
            "nested parent container missing".into(),
        ));
    };
    children.splice(local_idx + 1..local_idx + 1, new_blocks);
    finish_plan(doc, work, EditKind::Structure, DocSelection::caret(care))
}
