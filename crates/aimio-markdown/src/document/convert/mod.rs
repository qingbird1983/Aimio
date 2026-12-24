//! 块类型转换与插入块（Phase-11 §4.2）：顶层块作用域；多块一步事务；
//! 支持 cleanup（斜杠/输入规则的前缀清理）与转换后的 caret 映射。

use crate::document::callout::{CalloutKind, format_head};
use crate::document::edit::{EditError, EditKind, EditPlan, finish_plan, validate_selection};
use crate::document::model::*;
use crate::document::mutation::delete_selection_in_work;

mod apply;
mod availability;
mod nested;
pub use apply::{insert_block, set_block_kind, set_block_kind_with};
pub use availability::{can_convert_target, can_insert_block};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockTarget {
    Paragraph,
    Heading(u8),
    BulletList,
    OrderedList,
    TaskList,
    Blockquote,
    CodeBlock,
    /// 仅输入规则 `---` 使用；`set_block_kind` 拒绝，走 `insert_block(ThematicBreak)`。
    ThematicBreak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InsertBlock {
    Table { cols: usize },
    CodeBlock,
    MathBlock,
    Callout,
    ThematicBreak,
    Image,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConvertOptions {
    pub ordered_start: Option<u32>,
    pub task_checked: Option<bool>,
    pub code_lang: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MergeMode {
    None,
    List,
    Quote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MergeTag {
    None,
    List,
    Quote,
}

fn apply_cleanup(work: &mut RichDoc, cleanup: &DocSelection) -> Result<DocPos, EditError> {
    validate_selection(work, cleanup)?;
    let (start, end) = work.ordered_selection(cleanup);
    if start == end {
        return Ok(cleanup.caret.clone());
    }
    if start.block != end.block || start.path != end.path {
        return Err(EditError::Unsupported(
            "cleanup selection spans multiple leaves".into(),
        ));
    }
    let len = work
        .text_at(&start)
        .ok_or_else(|| EditError::Unsupported("cleanup target is not editable text".into()))?
        .text
        .len();
    if start.offset > end.offset
        || end.offset > len
        || !work.text_at(&start).is_some_and(|text| {
            text.text.is_char_boundary(start.offset) && text.text.is_char_boundary(end.offset)
        })
    {
        return Err(EditError::InvalidRange(
            "cleanup range is not on character boundaries".into(),
        ));
    }
    let text = work
        .text_at_mut(&start)
        .ok_or_else(|| EditError::Unsupported("cleanup target is not editable text".into()))?;
    text.delete_range(start.offset..end.offset);
    Ok(DocPos {
        offset: start.offset,
        ..start
    })
}

fn top_block_bounds(work: &RichDoc, top_index: usize) -> Option<(DocPos, DocPos)> {
    let block = work.blocks.get(top_index)?;
    let top_id = block.id;
    let first = first_pos_in_block(block, top_id, &mut Vec::new())?;
    let last = last_pos_in_block(block, top_id, &mut Vec::new())?;
    Some((first, last))
}

fn is_convertible_source(kind: &BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Paragraph
            | BlockKind::Heading { .. }
            | BlockKind::List { .. }
            | BlockKind::Blockquote { .. }
            | BlockKind::CodeBlock { .. }
    )
}

fn list_kind_for(target: BlockTarget, options: &ConvertOptions) -> Option<(bool, Option<u32>)> {
    match target {
        BlockTarget::OrderedList => Some((true, Some(options.ordered_start.unwrap_or(1)))),
        BlockTarget::BulletList | BlockTarget::TaskList => Some((false, None)),
        _ => None,
    }
}

fn new_para(work: &mut RichDoc, text: RichText) -> Block {
    let id = work.alloc_id();
    let mut block = Block::new(BlockKind::Paragraph, text, Vec::new());
    block.id = id;
    block
}

fn code_to_paragraph(code: &str) -> RichText {
    let mut rich = RichText::default();
    for (index, line) in code.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if index > 0 {
            let marks = Marks {
                inline: Some(InlineObject::Break { hard: true }),
                ..Marks::default()
            };
            rich.push(&OBJECT_CHAR.to_string(), marks);
        }
        rich.push(line, Marks::default());
    }
    rich.trim_edge_breaks();
    rich
}

fn convert_text(
    work: &mut RichDoc,
    mut old: Block,
    target: BlockTarget,
    options: &ConvertOptions,
) -> Result<(Vec<Block>, MergeMode), EditError> {
    match target {
        BlockTarget::Paragraph => {
            old.kind = BlockKind::Paragraph;
            Ok((vec![old], MergeMode::None))
        }
        BlockTarget::Heading(level) => {
            old.kind = BlockKind::Heading {
                level: level.clamp(1, 6),
            };
            Ok((vec![old], MergeMode::None))
        }
        BlockTarget::BulletList | BlockTarget::OrderedList | BlockTarget::TaskList => {
            let (ordered, start) = list_kind_for(target, options).unwrap();
            let checked = if matches!(target, BlockTarget::TaskList) {
                Some(options.task_checked.unwrap_or(false))
            } else {
                None
            };
            old.kind = BlockKind::Paragraph;
            let item_id = work.alloc_id();
            let mut item = Block::new(
                BlockKind::ListItem { checked },
                RichText::default(),
                vec![old],
            );
            item.id = item_id;
            let list = work.new_block(
                BlockKind::List { ordered, start },
                RichText::default(),
                vec![item],
            );
            Ok((vec![list], MergeMode::List))
        }
        BlockTarget::Blockquote => {
            old.kind = BlockKind::Paragraph;
            let quote = work.new_block(
                BlockKind::Blockquote { callout: None },
                RichText::default(),
                vec![old],
            );
            Ok((vec![quote], MergeMode::Quote))
        }
        BlockTarget::CodeBlock => {
            if old.text.text.contains(OBJECT_CHAR) {
                return Err(EditError::Unsupported(
                    "cannot convert inline objects to a code block".into(),
                ));
            }
            let code = RichText::plain(old.text.text.clone());
            old.kind = BlockKind::CodeBlock {
                lang: options.code_lang.clone(),
            };
            old.text = code;
            old.children.clear();
            Ok((vec![old], MergeMode::None))
        }
        BlockTarget::ThematicBreak => Err(EditError::Unsupported(
            "thematic break must be inserted through insert_block".into(),
        )),
    }
}

fn convert_code(
    work: &mut RichDoc,
    mut old: Block,
    target: BlockTarget,
    options: &ConvertOptions,
) -> Result<(Vec<Block>, MergeMode), EditError> {
    let code = old.text.text.clone();
    match target {
        BlockTarget::Paragraph => {
            if code.contains(OBJECT_CHAR) {
                return Err(EditError::Unsupported(
                    "cannot convert inline objects to a paragraph".into(),
                ));
            }
            old.kind = BlockKind::Paragraph;
            old.text = code_to_paragraph(&code);
            Ok((vec![old], MergeMode::None))
        }
        BlockTarget::Heading(level) => {
            if code.contains('\n') || code.contains('\r') {
                return Err(EditError::Unsupported(
                    "multi-line code cannot become a heading".into(),
                ));
            }
            if code.contains(OBJECT_CHAR) {
                return Err(EditError::Unsupported(
                    "cannot convert inline objects to a heading".into(),
                ));
            }
            old.kind = BlockKind::Heading {
                level: level.clamp(1, 6),
            };
            old.text = if code.is_empty() {
                RichText::default()
            } else {
                RichText::plain(code)
            };
            Ok((vec![old], MergeMode::None))
        }
        BlockTarget::BulletList | BlockTarget::OrderedList | BlockTarget::TaskList => {
            let (ordered, start) = list_kind_for(target, options).unwrap();
            let checked = if matches!(target, BlockTarget::TaskList) {
                Some(options.task_checked.unwrap_or(false))
            } else {
                None
            };
            let mut items = Vec::new();
            for line in code.split('\n') {
                if line.trim().is_empty() {
                    continue;
                }
                let line = line.strip_suffix('\r').unwrap_or(line);
                if line.contains(OBJECT_CHAR) {
                    return Err(EditError::Unsupported(
                        "cannot convert inline objects into a list".into(),
                    ));
                }
                let para = new_para(work, RichText::plain(line));
                let item_id = work.alloc_id();
                let mut item = Block::new(
                    BlockKind::ListItem { checked },
                    RichText::default(),
                    vec![para],
                );
                item.id = item_id;
                items.push(item);
            }
            if items.is_empty() {
                let para = new_para(work, RichText::default());
                let item_id = work.alloc_id();
                let mut item = Block::new(
                    BlockKind::ListItem { checked },
                    RichText::default(),
                    vec![para],
                );
                item.id = item_id;
                items.push(item);
            }
            let list = work.new_block(
                BlockKind::List { ordered, start },
                RichText::default(),
                items,
            );
            Ok((vec![list], MergeMode::List))
        }
        BlockTarget::Blockquote => {
            let mut paras = Vec::new();
            for line in code.split('\n') {
                if line.trim().is_empty() {
                    continue;
                }
                let line = line.strip_suffix('\r').unwrap_or(line);
                if line.contains(OBJECT_CHAR) {
                    return Err(EditError::Unsupported(
                        "cannot convert inline objects into a blockquote".into(),
                    ));
                }
                paras.push(new_para(work, RichText::plain(line)));
            }
            if paras.is_empty() {
                paras.push(new_para(work, RichText::default()));
            }
            let quote = work.new_block(
                BlockKind::Blockquote { callout: None },
                RichText::default(),
                paras,
            );
            Ok((vec![quote], MergeMode::None))
        }
        BlockTarget::CodeBlock => Ok((vec![old], MergeMode::None)),
        BlockTarget::ThematicBreak => Err(EditError::Unsupported(
            "thematic break must be inserted through insert_block".into(),
        )),
    }
}

fn convert_list(
    work: &mut RichDoc,
    mut old: Block,
    target: BlockTarget,
    options: &ConvertOptions,
) -> Result<(Vec<Block>, MergeMode), EditError> {
    let BlockKind::List {
        ordered: src_ordered,
        start: src_start,
    } = old.kind.clone()
    else {
        return Err(EditError::InvalidPosition("list kind missing".into()));
    };
    let items = old.children;
    match target {
        BlockTarget::Paragraph => {
            let mut out = Vec::new();
            for item in items {
                if !matches!(item.kind, BlockKind::ListItem { .. }) {
                    out.push(item);
                    continue;
                }
                let mut kids = item.children.into_iter();
                match kids.next() {
                    Some(mut first) if matches!(first.kind, BlockKind::Paragraph) => {
                        first.kind = BlockKind::Paragraph;
                        out.push(first);
                    }
                    Some(first) => out.push(first),
                    None => out.push(new_para(work, RichText::default())),
                }
                out.extend(kids);
            }
            Ok((out, MergeMode::None))
        }
        BlockTarget::Heading(level) => {
            let level = level.clamp(1, 6);
            let mut out = Vec::new();
            for item in items {
                if !matches!(item.kind, BlockKind::ListItem { .. }) {
                    out.push(item);
                    continue;
                }
                let mut kids = item.children.into_iter();
                match kids.next() {
                    Some(mut first) if matches!(first.kind, BlockKind::Paragraph) => {
                        if first.text.text.is_empty() && first.children.is_empty() {
                            first.kind = BlockKind::Paragraph;
                        } else {
                            first.kind = BlockKind::Heading { level };
                        }
                        out.push(first);
                    }
                    Some(first) => out.push(first),
                    None => out.push(new_para(work, RichText::default())),
                }
                out.extend(kids);
            }
            Ok((out, MergeMode::None))
        }
        BlockTarget::BulletList | BlockTarget::OrderedList | BlockTarget::TaskList => {
            let any_task = items
                .iter()
                .any(|item| matches!(item.kind, BlockKind::ListItem { checked: Some(_) }));
            let (ordered, start) = match target {
                BlockTarget::OrderedList => {
                    if src_ordered && !any_task {
                        (true, src_start)
                    } else {
                        (true, Some(options.ordered_start.unwrap_or(1)))
                    }
                }
                BlockTarget::BulletList => {
                    if !src_ordered && !any_task {
                        (false, src_start)
                    } else {
                        (false, None)
                    }
                }
                _ => (false, None),
            };
            let mut new_items = Vec::with_capacity(items.len());
            for mut item in items {
                let BlockKind::ListItem { checked } = item.kind else {
                    return Err(EditError::Invariant("list child is not a list item".into()));
                };
                let new_checked = match target {
                    BlockTarget::TaskList => {
                        Some(checked.unwrap_or(options.task_checked.unwrap_or(false)))
                    }
                    _ => None,
                };
                item.kind = BlockKind::ListItem {
                    checked: new_checked,
                };
                new_items.push(item);
            }
            old.kind = BlockKind::List { ordered, start };
            old.children = new_items;
            Ok((vec![old], MergeMode::List))
        }
        BlockTarget::Blockquote => {
            let mut children = Vec::new();
            for item in items {
                if matches!(item.kind, BlockKind::ListItem { .. }) {
                    children.extend(item.children);
                } else {
                    children.push(item);
                }
            }
            if children.is_empty() {
                children.push(new_para(work, RichText::default()));
            }
            let quote = work.new_block(
                BlockKind::Blockquote { callout: None },
                RichText::default(),
                children,
            );
            Ok((vec![quote], MergeMode::None))
        }
        BlockTarget::CodeBlock => Err(EditError::Unsupported(
            "a list cannot be converted to a code block".into(),
        )),
        BlockTarget::ThematicBreak => Err(EditError::Unsupported(
            "thematic break must be inserted through insert_block".into(),
        )),
    }
}

fn convert_quote(
    work: &mut RichDoc,
    old: Block,
    target: BlockTarget,
    options: &ConvertOptions,
) -> Result<(Vec<Block>, MergeMode), EditError> {
    let BlockKind::Blockquote { callout } = old.kind.clone() else {
        return Err(EditError::InvalidPosition("blockquote kind missing".into()));
    };
    let children = old.children.clone();
    match target {
        BlockTarget::Paragraph => Ok((children, MergeMode::None)),
        BlockTarget::Heading(level) => {
            let level = level.clamp(1, 6);
            let out = children
                .into_iter()
                .map(|mut child| {
                    if matches!(child.kind, BlockKind::Paragraph) {
                        child.kind = BlockKind::Heading { level };
                    }
                    child
                })
                .collect();
            Ok((out, MergeMode::None))
        }
        BlockTarget::BulletList | BlockTarget::OrderedList | BlockTarget::TaskList => {
            let (ordered, start) = list_kind_for(target, options).unwrap();
            let checked = if matches!(target, BlockTarget::TaskList) {
                Some(options.task_checked.unwrap_or(false))
            } else {
                None
            };
            let mut items = Vec::with_capacity(children.len());
            for child in children {
                let item_id = work.alloc_id();
                let mut item = Block::new(
                    BlockKind::ListItem { checked },
                    RichText::default(),
                    vec![child],
                );
                item.id = item_id;
                items.push(item);
            }
            if items.is_empty() {
                let para = new_para(work, RichText::default());
                let item_id = work.alloc_id();
                let mut item = Block::new(
                    BlockKind::ListItem { checked },
                    RichText::default(),
                    vec![para],
                );
                item.id = item_id;
                items.push(item);
            }
            let list = work.new_block(
                BlockKind::List { ordered, start },
                RichText::default(),
                items,
            );
            Ok((vec![list], MergeMode::List))
        }
        BlockTarget::Blockquote => {
            if callout.is_none() {
                return Ok((vec![old], MergeMode::None));
            }
            let mut quote = old;
            quote.kind = BlockKind::Blockquote { callout: None };
            Ok((vec![quote], MergeMode::None))
        }
        BlockTarget::CodeBlock => {
            if !children
                .iter()
                .all(|child| matches!(child.kind, BlockKind::Paragraph))
            {
                return Err(EditError::Unsupported(
                    "blockquote contains non-paragraph blocks".into(),
                ));
            }
            let mut lines = Vec::new();
            for child in &children {
                if child.text.text.contains(OBJECT_CHAR) {
                    return Err(EditError::Unsupported(
                        "cannot convert inline objects to a code block".into(),
                    ));
                }
                lines.push(child.text.text.clone());
            }
            let code = lines.join("\n");
            let mut quote = old;
            quote.kind = BlockKind::CodeBlock {
                lang: options.code_lang.clone(),
            };
            quote.text = if code.is_empty() {
                RichText::default()
            } else {
                RichText::plain(code)
            };
            quote.children.clear();
            Ok((vec![quote], MergeMode::None))
        }
        BlockTarget::ThematicBreak => Err(EditError::Unsupported(
            "thematic break must be inserted through insert_block".into(),
        )),
    }
}
