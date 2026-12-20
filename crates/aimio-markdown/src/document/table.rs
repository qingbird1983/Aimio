//! W4 表格结构编辑规则：行/列增删与列对齐（纯函数规划）。

use crate::document::edit::{EditError, EditKind, EditPlan, finish_plan, validate_selection};
use crate::document::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableEdit {
    InsertRowAbove,
    InsertRowBelow,
    DeleteRow,
    InsertColLeft,
    InsertColRight,
    DeleteCol,
    SetAlign(Align),
}

fn cell_pos(top: BlockId, indices: &[u32], row: usize, col: usize, cols: usize) -> DocPos {
    DocPos {
        block: top,
        path: crate::document::model::path_from_indices(
            indices,
            PlacePath::Cell((row * cols + col) as u32),
        ),
        offset: 0,
    }
}

/// 规划表格结构操作：`row` 从 0 起（0 为表头，1.. 为体行），`col` 从 0 起。
pub fn edit_table(
    doc: &RichDoc,
    block_id: BlockId,
    row: usize,
    col: usize,
    op: TableEdit,
    selection: &DocSelection,
) -> Result<EditPlan, EditError> {
    validate_selection(doc, selection)?;
    let mut work = doc.clone();
    let (top, indices) = crate::document::source::locate_block(&work, block_id)
        .ok_or_else(|| EditError::InvalidPosition(format!("unknown block id {block_id}")))?;
    let mut target: Option<DocPos> = None;
    {
        let block = work
            .find_block_mut(block_id)
            .ok_or_else(|| EditError::InvalidPosition(format!("unknown block id {block_id}")))?;
        let BlockKind::Table {
            align,
            header,
            rows,
        } = &mut block.kind
        else {
            return Err(EditError::Unsupported("block is not a table".into()));
        };
        let cols = header.len();
        if cols == 0 {
            return Err(EditError::Unsupported("table has no header".into()));
        }
        if row > rows.len() {
            return Err(EditError::InvalidPosition(format!(
                "table row {row} out of range {}",
                rows.len() + 1
            )));
        }
        if col >= cols {
            return Err(EditError::InvalidPosition(format!(
                "table column {col} out of range {cols}"
            )));
        }
        while align.len() < cols {
            align.push(Align::None);
        }
        align.truncate(cols);
        for cells in rows.iter_mut() {
            if cells.len() < cols {
                cells.resize(cols, RichText::default());
            }
            cells.truncate(cols);
        }
        match op {
            TableEdit::InsertRowAbove => {
                if row == 0 {
                    return Err(EditError::Unsupported(
                        "cannot insert a row above the table header".into(),
                    ));
                }
                rows.insert(row - 1, vec![RichText::default(); cols]);
                target = Some(cell_pos(top, &indices, row, col, cols));
            }
            TableEdit::InsertRowBelow => {
                let at = if row == 0 { 0 } else { row };
                rows.insert(at, vec![RichText::default(); cols]);
                target = Some(cell_pos(top, &indices, row + 1, col, cols));
            }
            TableEdit::DeleteRow => {
                if row == 0 {
                    return Err(EditError::Unsupported(
                        "cannot delete the table header row".into(),
                    ));
                }
                rows.remove(row - 1);
                let new_row = row.min(rows.len());
                target = Some(cell_pos(top, &indices, new_row, col, cols));
            }
            TableEdit::InsertColLeft => {
                header.insert(col, RichText::default());
                for cells in rows.iter_mut() {
                    cells.insert(col, RichText::default());
                }
                align.insert(col, Align::None);
                target = Some(cell_pos(top, &indices, row, col, cols + 1));
            }
            TableEdit::InsertColRight => {
                let at = col + 1;
                header.insert(at, RichText::default());
                for cells in rows.iter_mut() {
                    cells.insert(at, RichText::default());
                }
                align.insert(at, Align::None);
                target = Some(cell_pos(top, &indices, row, at, cols + 1));
            }
            TableEdit::DeleteCol => {
                if cols <= 1 {
                    return Err(EditError::Unsupported(
                        "cannot delete the last table column".into(),
                    ));
                }
                header.remove(col);
                align.remove(col);
                for cells in rows.iter_mut() {
                    cells.remove(col);
                }
                let new_cols = cols - 1;
                target = Some(cell_pos(
                    top,
                    &indices,
                    row,
                    col.min(new_cols - 1),
                    new_cols,
                ));
            }
            TableEdit::SetAlign(value) => {
                align[col] = value;
            }
        }
    }
    let selection_after = match target {
        Some(pos) => DocSelection::caret(pos),
        None => selection.clone(),
    };
    finish_plan(doc, work, EditKind::Structure, selection_after)
}
