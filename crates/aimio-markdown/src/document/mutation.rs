//! 编辑规则在模型克隆上的变更实现（供 `edit` 的纯函数规划调用）。

use crate::document::edit::{EditError, leaf_block_ref, validate_pos, validate_selection};
use crate::document::model::*;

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

/// 删除后的规范光标：优先原序号处的剩余叶，其次最后一个叶末端。
/// 剩余文档只有不可编辑块（分隔线/HTML/图片等）时补一个空段落作编辑锚点，
/// 否则返回 `DocPos::start()`（block 0）会让后续键入/校验失败（审计 47·2）。
fn caret_after_removal(
    work: &mut RichDoc,
    leaf_ordinal: Option<usize>,
    insert_at: usize,
) -> DocPos {
    let leaves = work.editable_leaves();
    if let Some(ordinal) = leaf_ordinal
        && ordinal < leaves.len()
    {
        return leaves[ordinal].0.clone();
    }
    if let Some((_, end)) = leaves.last() {
        return end.clone();
    }
    if work.blocks.is_empty() {
        return DocPos::start();
    }
    let id = work.alloc_id();
    let mut block = Block::new(BlockKind::Paragraph, RichText::default(), Vec::new());
    block.id = id;
    let at = insert_at.min(work.blocks.len());
    work.blocks.insert(at, block);
    DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 0,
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

/// 递归清理选区范围内已清空的块：空段落、空列表项、空列表/引用/脚注容器删除；
/// 空标题/代码块/表格结构保留（全块覆盖时由顶层移除）。
fn prune_after_clear(block: &mut Block) -> bool {
    block.children.retain_mut(|child| !prune_after_clear(child));
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } | BlockKind::CodeBlock { .. } => {
            block.text.is_empty() && block.children.is_empty()
        }
        BlockKind::ListItem { .. }
        | BlockKind::List { .. }
        | BlockKind::Blockquote { .. }
        | BlockKind::FootnoteDefinition { .. } => block.children.is_empty(),
        _ => false,
    }
}

/// 清除从 `path` 指向的叶到本子树末尾的全部结构（起始叶文本已由叶阶段截断）。
fn clear_from(block: &mut Block, path: &PlacePath) {
    let PlacePath::Child(index, rest) = path else {
        return;
    };
    let index = *index as usize;
    if index >= block.children.len() {
        return;
    }
    clear_from(&mut block.children[index], rest);
    if index + 1 < block.children.len() {
        block.children.drain(index + 1..);
    }
}

/// 清除从本子树开头到 `path` 指向的叶的全部结构（末尾叶文本已由叶阶段删前缀）。
fn clear_to(block: &mut Block, path: &PlacePath) {
    let PlacePath::Child(index, rest) = path else {
        return;
    };
    let index = *index as usize;
    if index >= block.children.len() {
        return;
    }
    if index > 0 {
        block.children.drain(..index);
    }
    if let Some(child) = block.children.first_mut() {
        clear_to(child, rest);
    }
}

/// 同一容器内从 `start` 到 `end` 的跨子块清除（中段子块整块删，起止子树按路径清理）。
fn clear_between(block: &mut Block, start: &PlacePath, end: &PlacePath) {
    let (PlacePath::Child(start_index, start_rest), PlacePath::Child(end_index, end_rest)) =
        (start, end)
    else {
        return;
    };
    let (start_index, end_index) = (*start_index as usize, *end_index as usize);
    if start_index >= block.children.len() || end_index >= block.children.len() {
        return;
    }
    if start_index == end_index {
        clear_between(&mut block.children[start_index], start_rest, end_rest);
        return;
    }
    if start_index > end_index {
        return;
    }
    clear_from(&mut block.children[start_index], start_rest);
    if start_index + 1 < end_index {
        block.children.drain(start_index + 1..end_index);
    }
    // 中段 drain 后，原 end 子块落在 start_index + 1。
    let end_index = start_index + 1;
    if let Some(child) = block.children.get_mut(end_index) {
        clear_to(child, end_rest);
    }
}

fn leaf_matches(leaf: &DocPos, pos: &DocPos) -> bool {
    leaf.block == pos.block && leaf.path == pos.path
}

fn text_leaf_kind(work: &RichDoc, pos: &DocPos) -> Option<BlockKind> {
    leaf_block_ref(work, pos)
        .filter(|block| {
            matches!(
                block.kind,
                BlockKind::Paragraph | BlockKind::Heading { .. } | BlockKind::CodeBlock { .. }
            )
        })
        .map(|block| block.kind.clone())
}

fn delete_cross_leaf(
    work: &mut RichDoc,
    start: &DocPos,
    end: &DocPos,
    leaves: &[(DocPos, DocPos)],
    si: usize,
    ei: usize,
    leaf_ordinal: Option<usize>,
) -> Result<DocPos, EditError> {
    let start_top = work
        .top_index(start.block)
        .ok_or_else(|| EditError::InvalidPosition("unknown block id".into()))?;
    let end_top = work
        .top_index(end.block)
        .ok_or_else(|| EditError::InvalidPosition("unknown block id".into()))?;
    let same_top = start_top == end_top;
    let block_leaves = |block_id: BlockId| -> Vec<usize> {
        leaves
            .iter()
            .enumerate()
            .filter(|(_, (leaf_start, _))| leaf_start.block == block_id)
            .map(|(index, _)| index)
            .collect()
    };
    let start_block_leaves = block_leaves(start.block);
    let end_block_leaves = block_leaves(end.block);
    let end_leaf_len = leaves[ei].1.offset;
    let start_first = start_block_leaves.first().copied() == Some(si);
    let end_last = end_block_leaves.last().copied() == Some(ei);
    let start_fully = start_first && start.offset == 0;
    let end_fully = end_last && end.offset == end_leaf_len;
    let full_top = start_fully && end_fully;
    let start_block_removed = if same_top { full_top } else { start_fully };

    let start_kind = text_leaf_kind(work, start);
    let end_kind = text_leaf_kind(work, end);
    let can_merge = !start_block_removed && start_kind.is_some() && end_kind.is_some();
    let mut merge = can_merge;
    if merge && matches!(start_kind, Some(BlockKind::CodeBlock { .. })) {
        merge = work.text_at(end).is_some_and(|suffix| {
            !suffix.text.contains(OBJECT_CHAR) && suffix.runs.iter().all(|run| run.marks.is_plain())
        });
    }

    // 叶阶段：起始叶截断、末尾叶删前缀、中段叶清空；可合并时把末尾叶后缀并入起始叶。
    // 与 `flow/backspace.rs::merge_into_previous_item` 的单步并块规则是两份实现
    // （选区删除 vs 段首退格），行为靠约定同步；两边任何一侧改动须互相核对，
    // 回归由 fuzz（backspace 算子 + 每步 roundtrip）与门面跨块删除测试把守。
    if let Some(text) = work.text_at_mut(end) {
        text.delete_range(0..end.offset);
    }
    for (leaf_start, _) in leaves.iter().take(ei).skip(si + 1) {
        if let Some(text) = work.text_at_mut(leaf_start) {
            text.text.clear();
            text.runs.clear();
        }
    }
    if let Some(text) = work.text_at_mut(start) {
        text.truncate(start.offset);
    }
    let mut merged_suffix_empty = false;
    if merge {
        let suffix = work
            .text_at_mut(end)
            .map(std::mem::take)
            .unwrap_or_default();
        merged_suffix_empty = suffix.text.is_empty();
        if let Some(text) = work.text_at_mut(start) {
            text.append(suffix);
        }
    }
    if let Some(text) = work.text_at_mut(start) {
        text.trim_edge_breaks();
    }
    if !merge && let Some(text) = work.text_at_mut(end) {
        text.trim_edge_breaks();
    }

    // 结构阶段：删整块/中段子树，保留部分覆盖的起止容器并递归 prune。
    if same_top {
        let top_block = &mut work.blocks[start_top];
        clear_between(top_block, &start.path, &end.path);
    } else {
        clear_from(&mut work.blocks[start_top], &start.path);
        clear_to(&mut work.blocks[end_top], &end.path);
    }
    let top_pruned = if same_top {
        full_top || prune_after_clear(&mut work.blocks[start_top])
    } else {
        false
    };
    let start_pruned = if same_top {
        top_pruned
    } else if start_fully {
        true
    } else {
        prune_after_clear(&mut work.blocks[start_top])
    };
    let end_pruned = if same_top {
        top_pruned
    } else if end_fully {
        true
    } else {
        prune_after_clear(&mut work.blocks[end_top])
    };
    let drop_any = if same_top {
        top_pruned
    } else {
        start_pruned || end_pruned || end_top > start_top + 1
    };
    if drop_any {
        let mut kept = Vec::with_capacity(work.blocks.len());
        for (index, block) in std::mem::take(&mut work.blocks).into_iter().enumerate() {
            let drop = if same_top {
                index == start_top && top_pruned
            } else {
                index == start_top && start_pruned
                    || index == end_top && end_pruned
                    || index > start_top && index < end_top
            };
            if !drop {
                kept.push(block);
            }
        }
        work.blocks = kept;
    }
    fix_empty_task_items(&mut work.blocks);

    let keeps_empty_leaf = !matches!(start_kind, Some(BlockKind::Paragraph));
    let suffix_in_start = merge && !merged_suffix_empty;
    let start_survives = !start_pruned && (suffix_in_start || start.offset > 0 || keeps_empty_leaf);
    if start_survives {
        let offset = work
            .text_at(start)
            .map_or(start.offset, |text| start.offset.min(text.text.len()));
        return Ok(DocPos {
            offset,
            ..start.clone()
        });
    }
    Ok(caret_after_removal(work, leaf_ordinal, start_top))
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
    let leaf_ordinal = leaves_before
        .iter()
        .position(|(leaf_start, _)| leaf_matches(leaf_start, &start));
    let same_leaf = start.block == end.block && start.path == end.path;
    if same_leaf {
        let top_index = work.top_index(start.block).unwrap_or(0);
        let text = work
            .text_at_mut(&start)
            .ok_or_else(|| EditError::InvalidPosition("selection leaf missing".into()))?;
        text.delete_range(start.offset..end.offset);
        let removed = prune_empty_paragraph(work, &start);
        if removed {
            fix_empty_task_items(&mut work.blocks);
            return Ok(caret_after_removal(work, leaf_ordinal, top_index));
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
                text.trim_edge_breaks();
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
                text.trim_edge_breaks();
            }
            let offset = work
                .text_at(&start)
                .map_or(start.offset, |text| start.offset.min(text.text.len()));
            return Ok(DocPos { offset, ..start });
        }
    }
    // 任意跨叶选区（列表/引用/脚注/嵌套叶/跨顶层块）：按文档序清空范围、合并首尾文本叶、
    // 删除完整块与空容器，返回规范 caret。
    let ei = leaves_before
        .iter()
        .position(|(leaf_start, _)| leaf_matches(leaf_start, &end))
        .ok_or_else(|| {
            EditError::Unsupported("cross-leaf selection spans unsupported structure".into())
        })?;
    let si = leaf_ordinal.ok_or_else(|| {
        EditError::Unsupported("cross-leaf selection spans unsupported structure".into())
    })?;
    delete_cross_leaf(work, &start, &end, &leaves_before, si, ei, leaf_ordinal)
}

pub(crate) fn insert_text_in_work(
    work: &mut RichDoc,
    selection: &DocSelection,
    text: &str,
    marks: &Marks,
) -> Result<DocPos, EditError> {
    let style = marks.text_style();
    if work.blocks.is_empty() {
        if text.contains('\n') {
            return Err(EditError::Unsupported(
                "newline insertion requires a code block".into(),
            ));
        }
        let id = work.alloc_id();
        let mut rich = RichText::default();
        rich.push(text, style);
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
            rich.push(text, style);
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
    let is_code = leaf_block_ref(work, &caret)
        .is_some_and(|block| matches!(block.kind, BlockKind::CodeBlock { .. }));
    if text.contains('\n') && !is_code {
        return Err(EditError::Unsupported(
            "newline insertion requires a code block".into(),
        ));
    }
    // 代码块文本必须无 marks；其余叶按传入文本样式写入。
    let style = if is_code { Marks::default() } else { style };
    let rich = work
        .text_at_mut(&caret)
        .ok_or_else(|| EditError::InvalidPosition("insert target leaf missing".into()))?;
    rich.insert_text(caret.offset, text, style);
    Ok(DocPos {
        offset: caret.offset + text.len(),
        ..caret
    })
}

/// 合并相邻同类顶层列表块（审计 27·12 fuzz 发现）。
///
/// Markdown 无法表达相邻列表的边界（空行 + 任意缩进的项标记都会被重解析
/// 并回同一列表），「相邻两个顶层 List」是导出必失真的结构；任何编辑事务
/// 产出列表块后都应调用本函数维持「可表达」不变量。有序列表按块 start
/// 连续编号，合并后导出/重导入语义保持一致（不同 ordered 标记的相邻列表
/// 是不同列表，重解析不会合并，保留原样）。
pub(crate) fn merge_adjacent_lists(blocks: &mut Vec<Block>) {
    loop {
        let mut merged = false;
        for index in 0..blocks.len().saturating_sub(1) {
            let mergeable = match (&blocks[index].kind, &blocks[index + 1].kind) {
                (BlockKind::List { ordered: a, .. }, BlockKind::List { ordered: b, .. }) => a == b,
                _ => false,
            };
            if mergeable {
                let mut next = blocks.remove(index + 1);
                blocks[index].children.append(&mut next.children);
                merged = true;
                break;
            }
        }
        if !merged {
            break;
        }
    }
}
