//! W4 表格结构编辑规则：行/列增删与列对齐（纯函数规划）；M2 增单元格上下文/导航查询。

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

/// 光标所在表格单元格上下文（仅顶层表格；行 0 为表头）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableContext {
    pub block: BlockId,
    pub row: usize,
    pub col: usize,
    pub cols: usize,
    pub rows: usize,
}

impl TableContext {
    /// 单元格在 `PlacePath::Cell` 中的行主序索引。
    pub fn cell_index(&self) -> u32 {
        (self.row * self.cols + self.col) as u32
    }

    /// 结构操作可用性（app 菜单禁用态消费；表头禁上插/删行，单列禁删列）。
    pub fn can(&self, op: TableEdit) -> bool {
        match op {
            TableEdit::InsertRowAbove | TableEdit::DeleteRow => self.row > 0,
            TableEdit::DeleteCol => self.cols > 1,
            _ => true,
        }
    }
}

/// 光标位置所在单元格的表格上下文；非表格单元格返回 `None`。
pub fn table_context(doc: &RichDoc, pos: &DocPos) -> Option<TableContext> {
    let PlacePath::Cell(cell) = &pos.path else {
        return None;
    };
    let top = doc.top_index(pos.block)?;
    let block = doc.blocks.get(top)?;
    let BlockKind::Table { header, rows, .. } = &block.kind else {
        return None;
    };
    let cols = header.len();
    if cols == 0 {
        return None;
    }
    let cell = *cell as usize;
    if cell >= cols * (1 + rows.len()) {
        return None;
    }
    Some(TableContext {
        block: block.id,
        row: cell / cols,
        col: cell % cols,
        cols,
        rows: rows.len(),
    })
}

fn cell_selection(
    doc: &RichDoc,
    block: BlockId,
    cell: u32,
    caret_offset: Option<usize>,
) -> DocSelection {
    let len = doc
        .find_block(block)
        .and_then(|table| table_cell_ref(table, cell as usize))
        .map_or(0, |text| text.text.len());
    let path = PlacePath::Cell(cell);
    match caret_offset {
        Some(offset) => DocSelection::caret(DocPos {
            block,
            path,
            offset: offset.min(len),
        }),
        None => DocSelection::new(
            DocPos {
                block,
                path: path.clone(),
                offset: 0,
            },
            DocPos {
                block,
                path,
                offset: len,
            },
        ),
    }
}

/// 表格 Tab/Shift+Tab 目标选区：下一/上一单元格并全选其内容；首/末格越界返回 `None`。
pub fn table_step_selection(
    doc: &RichDoc,
    selection: &DocSelection,
    forward: bool,
) -> Option<DocSelection> {
    let ctx = table_context(doc, &selection.caret)?;
    let total = ctx.cols * (1 + ctx.rows);
    let current = ctx.row * ctx.cols + ctx.col;
    let next = if forward {
        current.checked_add(1).filter(|&index| index < total)?
    } else {
        current.checked_sub(1)?
    };
    Some(cell_selection(doc, ctx.block, next as u32, None))
}

/// 表格 Enter 动作：同列下一行（保持列内偏移 clamp）；末行要求调用方插入新行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableEnter {
    Select(DocSelection),
    InsertRow,
}

/// 光标在表格单元格时的 Enter 规划；不在表格返回 `None`。
pub fn table_enter_action(doc: &RichDoc, selection: &DocSelection) -> Option<TableEnter> {
    let ctx = table_context(doc, &selection.caret)?;
    if ctx.row + 1 < 1 + ctx.rows {
        let next = ((ctx.row + 1) * ctx.cols + ctx.col) as u32;
        return Some(TableEnter::Select(cell_selection(
            doc,
            ctx.block,
            next,
            Some(selection.caret.offset),
        )));
    }
    Some(TableEnter::InsertRow)
}
