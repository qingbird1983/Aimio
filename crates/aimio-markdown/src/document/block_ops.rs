//! 顶层块重排/删除事务与块 Markdown 导出（Phase-20 M3）：仅顶层块；
//! 移动后光标/选区随被移动块保持相对位置，删除后落邻块起点，均一步撤销（`Structure`）。

use crate::document::edit::{EditError, EditKind, EditPlan, finish_plan, validate_selection};
use crate::document::export::{ExportError, serialize_block};
use crate::document::model::*;

/// 顶层块移动方向（上移/下移一步）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockMove {
    Up,
    Down,
}

fn top_index_of(doc: &RichDoc, block: BlockId) -> Result<usize, EditError> {
    doc.top_index(block)
        .ok_or_else(|| EditError::InvalidPosition(format!("unknown top-level block id {block}")))
}

/// 顶层块在 `dir` 方向是否可移动（首块上移/末块下移为 `false`）。
pub fn can_move_block(doc: &RichDoc, block: BlockId, dir: BlockMove) -> bool {
    match (doc.top_index(block), dir) {
        (Some(index), BlockMove::Up) => index > 0,
        (Some(index), BlockMove::Down) => index + 1 < doc.blocks.len(),
        _ => false,
    }
}

/// 相邻移动一步（`Up`/`Down`）；边界返回 `Unsupported`。
pub fn move_block(
    doc: &RichDoc,
    selection: &DocSelection,
    block: BlockId,
    dir: BlockMove,
) -> Result<EditPlan, EditError> {
    if !can_move_block(doc, block, dir) {
        return Err(EditError::Unsupported(
            "block cannot move further in that direction".into(),
        ));
    }
    let from = top_index_of(doc, block)?;
    let target = match dir {
        BlockMove::Up => from - 1,
        BlockMove::Down => from + 1,
    };
    move_block_to(doc, selection, block, target)
}

/// 把顶层块重排到最终下标 `target_index`（`0..blocks.len()`；相邻与跨多块同口径，M4 拖拽复用）。
pub fn move_block_to(
    doc: &RichDoc,
    selection: &DocSelection,
    block: BlockId,
    target_index: usize,
) -> Result<EditPlan, EditError> {
    let from = top_index_of(doc, block)?;
    if target_index >= doc.blocks.len() {
        return Err(EditError::InvalidPosition(
            "move target index is out of bounds".into(),
        ));
    }
    // 原位放回（from == target）是拖拽的正常结束而非错误（Nice 项，审计 35）：
    // 返回文档未变的 Structure 计划（patches 空），调用方按常规事务应用，不再吞假错误。
    validate_selection(doc, selection)?;
    let mut work = doc.clone();
    if from != target_index {
        let moved = work.blocks.remove(from);
        work.blocks.insert(target_index, moved);
    }
    validate_selection(doc, selection)?;
    let mut work = doc.clone();
    let moved = work.blocks.remove(from);
    work.blocks.insert(target_index, moved);
    // 选区跨被移动块与外部块时折叠到 caret，避免移动后选区夹住无关块。
    let moved_anchor = doc.top_index(selection.anchor.block) == Some(from);
    let moved_caret = doc.top_index(selection.caret.block) == Some(from);
    let selection_after = if moved_anchor != moved_caret {
        DocSelection::caret(selection.caret.clone())
    } else {
        selection.clone()
    };
    finish_plan(doc, work, EditKind::Structure, selection_after)
}

fn block_start_pos(block: &Block) -> Option<DocPos> {
    if let Some(pos) = first_pos_in_block(block, block.id, &mut Vec::new()) {
        return Some(pos);
    }
    source_text(block).map(|_| DocPos {
        block: block.id,
        path: PlacePath::Text,
        offset: 0,
    })
}

/// 删除顶层块：一步撤销；光标落下一块起点，否则上一块起点，空文档落占位起点。
pub fn delete_block(
    doc: &RichDoc,
    block: BlockId,
    selection: &DocSelection,
) -> Result<EditPlan, EditError> {
    let index = top_index_of(doc, block)?;
    validate_selection(doc, selection)?;
    let mut work = doc.clone();
    work.blocks.remove(index);
    let selection_after = if work.blocks.is_empty() {
        DocSelection::caret(DocPos::start())
    } else {
        let next = work.blocks.get(index).and_then(block_start_pos);
        let prev = (0..index.min(work.blocks.len()))
            .rev()
            .find_map(|i| block_start_pos(&work.blocks[i]));
        let any = work.blocks.iter().find_map(block_start_pos);
        let pos = next.or(prev).or(any).unwrap_or(DocPos {
            block: work.blocks[0].id,
            path: PlacePath::Text,
            offset: 0,
        });
        DocSelection::caret(pos)
    };
    finish_plan(doc, work, EditKind::Structure, selection_after)
}

/// 顶层块的规范 Markdown（复制块用；不改文档）。未知块/序列化失败返回 `ExportError`。
pub fn block_markdown(doc: &RichDoc, block_id: BlockId) -> Result<String, ExportError> {
    let index = doc
        .top_index(block_id)
        .ok_or_else(|| ExportError::new(format!("unknown top-level block id {block_id}")))?;
    serialize_block(&doc.blocks[index], doc.eol)
}
