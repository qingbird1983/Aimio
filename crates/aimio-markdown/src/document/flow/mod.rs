//! 结构编辑规则（Phase-11 §4.1）：Enter / Shift+Enter / Tab / Shift+Tab / Backspace。
//!
//! 全部返回 `EditPlan`（`EditKind::Structure` 不合并撤销步）；`Unsupported` 表示未命中本规则、
//! 由 UI 走既有源码框/表格/普通输入分支；`backspace` 返回 `None` 同理。

use std::cmp::Ordering;

use crate::document::edit::{
    EditError, EditKind, EditPlan, finish_plan, split_block_in_work, validate_pos,
    validate_selection,
};
use crate::document::model::*;
use crate::document::mutation::{delete_selection_in_work, insert_text_in_work};
use crate::document::source::source_text_at;

mod backspace;
mod code;
mod list;
pub use backspace::backspace;
pub use code::tab;
use list::outdent_item;

#[derive(Clone, Debug)]
struct Loc {
    top: usize,
    path: Vec<usize>,
    cell: Option<usize>,
}

fn locate(doc: &RichDoc, pos: &DocPos) -> Option<Loc> {
    let top = doc.top_index(pos.block)?;
    let mut path = Vec::new();
    let mut cursor = &pos.path;
    loop {
        match cursor {
            PlacePath::Child(index, rest) => {
                path.push(*index as usize);
                cursor = rest;
            }
            PlacePath::Cell(cell) => {
                return Some(Loc {
                    top,
                    path,
                    cell: Some(*cell as usize),
                });
            }
            PlacePath::Text => {
                return Some(Loc {
                    top,
                    path,
                    cell: None,
                });
            }
        }
    }
}

fn block_at_path<'a>(doc: &'a RichDoc, top: usize, path: &[usize]) -> Option<&'a Block> {
    let mut block = doc.blocks.get(top)?;
    for &index in path {
        block = block.children.get(index)?;
    }
    Some(block)
}

fn block_mut_at<'a>(doc: &'a mut RichDoc, top: usize, path: &[usize]) -> Option<&'a mut Block> {
    let mut block = doc.blocks.get_mut(top)?;
    for &index in path {
        block = block.children.get_mut(index)?;
    }
    Some(block)
}

fn u32s(indices: &[usize]) -> Vec<u32> {
    indices.iter().map(|&index| index as u32).collect()
}

fn clamp_offset(text: &str, offset: usize) -> usize {
    let mut at = offset.min(text.len());
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn is_in_table_cell(doc: &RichDoc, pos: &DocPos) -> bool {
    locate(doc, pos).is_some_and(|loc| loc.cell.is_some())
}

fn insert_break_at(work: &mut RichDoc, caret: &DocPos) -> Result<(), EditError> {
    let marks = Marks {
        inline: Some(InlineObject::Break { hard: true }),
        ..Marks::default()
    };
    let rich = work
        .text_at_mut(caret)
        .ok_or_else(|| EditError::InvalidPosition("break target missing".into()))?;
    rich.insert_text(caret.offset, &OBJECT_CHAR.to_string(), marks);
    Ok(())
}

fn enter_empty(doc: &RichDoc, mut work: RichDoc) -> Result<EditPlan, EditError> {
    let (_, second_id) = crate::document::edit::empty_doc_two_paragraphs(&mut work);
    finish_plan(
        doc,
        work,
        EditKind::Structure,
        DocSelection::caret(DocPos {
            block: second_id,
            path: PlacePath::Text,
            offset: 0,
        }),
    )
}

fn code_newline_insert(text: &str, offset: usize) -> String {
    let line_start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
    let line_end = text[offset..]
        .find('\n')
        .map_or(text.len(), |index| offset + index);
    let line = &text[line_start..line_end];
    let indent_len: usize = line
        .chars()
        .take_while(|ch| matches!(ch, ' ' | '\t'))
        .map(char::len_utf8)
        .sum();
    // 光标在行首空白区内（缩进末尾之前）时只换行，避免插入缩进与原行缩进
    // 落在同一物理行造成缩进翻倍与幻影空行（审计 27·1）
    if offset < line_start + indent_len {
        return "\n".to_string();
    }
    format!("\n{}", &line[..indent_len])
}

/// 回车/Shift+Enter 规划。
pub fn enter(doc: &RichDoc, selection: &DocSelection, shift: bool) -> Result<EditPlan, EditError> {
    let mut work = doc.clone();
    if work.blocks.is_empty() {
        if selection.anchor != DocPos::start() || selection.caret != DocPos::start() {
            return Err(EditError::InvalidPosition(
                "empty document only accepts sentinel caret".into(),
            ));
        }
        return enter_empty(doc, work);
    }
    validate_selection(doc, selection)?;
    let (sel_start, _) = doc.ordered_selection(selection);
    if !shift && is_in_table_cell(doc, &sel_start) {
        return Err(EditError::Unsupported(
            "table enter is handled by caller".into(),
        ));
    }
    if source_text_at(doc, &sel_start).is_some() {
        return Err(EditError::Unsupported(
            "source box enter is handled by caller".into(),
        ));
    }
    let caret = if selection.is_empty() {
        selection.caret.clone()
    } else {
        delete_selection_in_work(&mut work, selection)?
    };
    if work.blocks.is_empty() {
        return enter_empty(doc, work);
    }
    validate_pos(&work, &caret)?;
    let loc = locate(&work, &caret)
        .ok_or_else(|| EditError::InvalidPosition("enter caret missing".into()))?;
    if loc.cell.is_some() {
        if !shift {
            return Err(EditError::Unsupported(
                "table enter is handled by caller".into(),
            ));
        }
        insert_break_at(&mut work, &caret)?;
        let after = DocPos {
            offset: caret.offset + OBJECT_CHAR.len_utf8(),
            ..caret
        };
        return finish_plan(doc, work, EditKind::Structure, DocSelection::caret(after));
    }
    if source_text_at(&work, &caret).is_some() {
        return Err(EditError::Unsupported(
            "source box enter is handled by caller".into(),
        ));
    }
    let leaf_kind = block_at_path(&work, loc.top, &loc.path)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("enter target missing".into()))?;
    if matches!(leaf_kind, BlockKind::CodeBlock { .. }) {
        let code = work
            .text_at(&caret)
            .map(|text| text.text.clone())
            .unwrap_or_default();
        let insert = code_newline_insert(&code, caret.offset);
        let end = insert_text_in_work(
            &mut work,
            &DocSelection::caret(caret.clone()),
            &insert,
            &Marks::default(),
        )?;
        return finish_plan(doc, work, EditKind::Structure, DocSelection::caret(end));
    }
    if shift && matches!(leaf_kind, BlockKind::Paragraph) {
        insert_break_at(&mut work, &caret)?;
        let after = DocPos {
            offset: caret.offset + OBJECT_CHAR.len_utf8(),
            ..caret
        };
        return finish_plan(doc, work, EditKind::Structure, DocSelection::caret(after));
    }
    // 标题内 Shift+Enter 不支持硬换行 → 回退普通 Enter。
    enter_normal(doc, work, &caret, &loc)
}

fn enter_normal(
    doc: &RichDoc,
    mut work: RichDoc,
    caret: &DocPos,
    loc: &Loc,
) -> Result<EditPlan, EditError> {
    if loc.path.is_empty() {
        let new_caret = split_block_in_work(&mut work, caret)?;
        return finish_plan(
            doc,
            work,
            EditKind::Structure,
            DocSelection::caret(new_caret),
        );
    }
    let parent_path = &loc.path[..loc.path.len() - 1];
    let parent_kind = block_at_path(&work, loc.top, parent_path)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("enter parent missing".into()))?;
    let child_index = *loc.path.last().unwrap_or(&0);
    let leaf_kind = block_at_path(&work, loc.top, &loc.path)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("enter leaf missing".into()))?;
    match parent_kind {
        BlockKind::ListItem { .. }
            if child_index == 0 && matches!(leaf_kind, BlockKind::Paragraph) =>
        {
            enter_list_item(doc, work, caret, loc)
        }
        BlockKind::Blockquote { .. } | BlockKind::FootnoteDefinition { .. }
            if matches!(leaf_kind, BlockKind::Paragraph) =>
        {
            enter_quote_child(doc, work, caret, loc)
        }
        BlockKind::ListItem { .. }
        | BlockKind::Blockquote { .. }
        | BlockKind::FootnoteDefinition { .. } => {
            let new_caret = split_block_in_work(&mut work, caret)?;
            finish_plan(
                doc,
                work,
                EditKind::Structure,
                DocSelection::caret(new_caret),
            )
        }
        _ => Err(EditError::Unsupported(
            "enter is not supported in this context".into(),
        )),
    }
}

/// 从项内文本路径（形如 `[..., item_index, 0]`）拆出（列表路径, 项索引）。
/// 父层经 `ListItem` 判定保证层级守卫防下溢（审计 27·20；三处调用点同源）。
pub(super) fn split_item_path(path: &[usize]) -> (&[usize], usize) {
    if path.len() >= 2 {
        (&path[..path.len() - 2], path[path.len() - 2])
    } else {
        (path, 0)
    }
}

fn enter_list_item(
    doc: &RichDoc,
    mut work: RichDoc,
    caret: &DocPos,
    loc: &Loc,
) -> Result<EditPlan, EditError> {
    let (list_path, item_index) = split_item_path(&loc.path);
    let top_id = work.blocks[loc.top].id;
    let (empty, tail) = {
        let text = work
            .text_at_mut(caret)
            .ok_or_else(|| EditError::InvalidPosition("list item text missing".into()))?;
        if text.text.is_empty() {
            (true, None)
        } else {
            let mut tail = text.split_off(caret.offset);
            tail.trim_edge_breaks();
            text.trim_edge_breaks();
            (false, Some(tail))
        }
    };
    if !empty {
        let checked =
            match block_at_path(&work, loc.top, &loc.path[..loc.path.len() - 1]).map(|b| &b.kind) {
                Some(BlockKind::ListItem { checked }) => *checked,
                _ => {
                    return Err(EditError::InvalidPosition(
                        "list item parent missing".into(),
                    ));
                }
            };
        let new_checked = checked.map(|_| false);
        let para_id = work.alloc_id();
        let item_id = work.alloc_id();
        let mut para = Block::new(BlockKind::Paragraph, tail.unwrap_or_default(), Vec::new());
        para.id = para_id;
        let mut item = Block::new(
            BlockKind::ListItem {
                checked: new_checked,
            },
            RichText::default(),
            vec![para],
        );
        item.id = item_id;
        {
            let list = block_mut_at(&mut work, loc.top, list_path)
                .ok_or_else(|| EditError::InvalidPosition("list parent missing".into()))?;
            list.children.insert(item_index + 1, item);
        }
        let mut indices = list_path.to_vec();
        indices.push(item_index + 1);
        indices.push(0);
        let caret_pos = DocPos {
            block: top_id,
            path: path_from_indices(&u32s(&indices), PlacePath::Text),
            offset: 0,
        };
        return finish_plan(
            doc,
            work,
            EditKind::Structure,
            DocSelection::caret(caret_pos),
        );
    }
    let has_extra = block_at_path(&work, loc.top, &loc.path[..loc.path.len() - 1])
        .map(|item| item.children.len() > 1)
        .unwrap_or(false);
    if !list_path.is_empty() || has_extra {
        let new_caret = outdent_item(
            &mut work,
            top_id,
            loc.top,
            list_path,
            item_index,
            caret.offset,
            false,
        )?;
        return finish_plan(
            doc,
            work,
            EditKind::Structure,
            DocSelection::caret(new_caret),
        );
    }
    // 顶层空项无子块：List 按项位置拆前后两段，中间插顶层空段落。
    let list_kind = work.blocks[loc.top].kind.clone();
    let (ordered, orig_start) = match list_kind {
        BlockKind::List { ordered, start } => (ordered, start.unwrap_or(1)),
        _ => return Err(EditError::InvalidPosition("list block missing".into())),
    };
    let old_list_id = work.blocks[loc.top].id;
    let items: Vec<Block> = std::mem::take(&mut work.blocks[loc.top].children);
    if item_index >= items.len() {
        return Err(EditError::InvalidPosition("list item missing".into()));
    }
    let mut iter = items.into_iter();
    let before: Vec<Block> = iter.by_ref().take(item_index).collect();
    let _removed = iter.next();
    let after: Vec<Block> = iter.collect();
    let mut replacement = Vec::new();
    if !before.is_empty() {
        let mut list = Block::new(
            BlockKind::List {
                ordered,
                start: if ordered { Some(orig_start) } else { None },
            },
            RichText::default(),
            before,
        );
        list.id = old_list_id;
        replacement.push(list);
    }
    let para_id = work.alloc_id();
    let mut para = Block::new(BlockKind::Paragraph, RichText::default(), Vec::new());
    para.id = para_id;
    replacement.push(para);
    if !after.is_empty() {
        let after_id = work.alloc_id();
        let mut list = Block::new(
            BlockKind::List {
                ordered,
                start: if ordered {
                    Some(orig_start + item_index as u32 + 1)
                } else {
                    None
                },
            },
            RichText::default(),
            after,
        );
        list.id = after_id;
        replacement.push(list);
    }
    work.blocks.splice(loc.top..=loc.top, replacement);
    let caret_pos = DocPos {
        block: para_id,
        path: PlacePath::Text,
        offset: 0,
    };
    finish_plan(
        doc,
        work,
        EditKind::Structure,
        DocSelection::caret(caret_pos),
    )
}

fn enter_quote_child(
    doc: &RichDoc,
    mut work: RichDoc,
    caret: &DocPos,
    loc: &Loc,
) -> Result<EditPlan, EditError> {
    let parent_index = *loc.path.last().unwrap_or(&0);
    let container_path = &loc.path[..loc.path.len() - 1];
    let (child_count, top_level) = {
        let container = block_at_path(&work, loc.top, container_path)
            .ok_or_else(|| EditError::InvalidPosition("quote container missing".into()))?;
        (container.children.len(), loc.path.len() == 1)
    };
    let is_empty = work.text_at(caret).is_some_and(|text| text.text.is_empty());
    if top_level && parent_index + 1 == child_count && is_empty {
        let top = loc.top;
        let remaining = {
            let container = &mut work.blocks[top];
            container.children.pop();
            container.children.is_empty()
        };
        let para_id = work.alloc_id();
        let mut para = Block::new(BlockKind::Paragraph, RichText::default(), Vec::new());
        para.id = para_id;
        if remaining {
            work.blocks[top] = para;
        } else {
            work.blocks.insert(top + 1, para);
        }
        return finish_plan(
            doc,
            work,
            EditKind::Structure,
            DocSelection::caret(DocPos {
                block: para_id,
                path: PlacePath::Text,
                offset: 0,
            }),
        );
    }
    let tail = {
        let text = work
            .text_at_mut(caret)
            .ok_or_else(|| EditError::InvalidPosition("quote paragraph missing".into()))?;
        let mut tail = text.split_off(caret.offset);
        tail.trim_edge_breaks();
        text.trim_edge_breaks();
        tail
    };
    let para_id = work.alloc_id();
    let mut para = Block::new(BlockKind::Paragraph, tail, Vec::new());
    para.id = para_id;
    {
        let container = block_mut_at(&mut work, loc.top, container_path)
            .ok_or_else(|| EditError::InvalidPosition("quote container missing".into()))?;
        container.children.insert(parent_index + 1, para);
    }
    let mut indices = loc.path.clone();
    let last = indices.len() - 1;
    indices[last] = parent_index + 1;
    let top_id = work.blocks[loc.top].id;
    let caret_pos = DocPos {
        block: top_id,
        path: path_from_indices(&u32s(&indices), PlacePath::Text),
        offset: 0,
    };
    finish_plan(
        doc,
        work,
        EditKind::Structure,
        DocSelection::caret(caret_pos),
    )
}
