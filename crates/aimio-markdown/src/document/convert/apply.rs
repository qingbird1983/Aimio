use super::*;

pub(super) fn convert_one(
    work: &mut RichDoc,
    old: Block,
    target: BlockTarget,
    options: &ConvertOptions,
) -> Result<(Vec<Block>, MergeMode), EditError> {
    match old.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } => {
            convert_text(work, old, target, options)
        }
        BlockKind::CodeBlock { .. } => convert_code(work, old, target, options),
        BlockKind::List { .. } => convert_list(work, old, target, options),
        BlockKind::Blockquote { .. } => convert_quote(work, old, target, options),
        _ => Err(EditError::Unsupported(
            "block kind cannot be converted".into(),
        )),
    }
}

pub(super) fn merge_list(out: &mut Vec<Block>, mut pieces: Vec<Block>) {
    if pieces.len() == 1
        && matches!(pieces[0].kind, BlockKind::List { .. })
        && let Some(last) = out.last_mut()
        && matches!(last.kind, BlockKind::List { .. })
    {
        let list = pieces.pop().unwrap();
        last.children.extend(list.children);
    } else {
        out.extend(pieces);
    }
}

pub(super) fn merge_quote(out: &mut Vec<Block>, mut pieces: Vec<Block>) {
    if pieces.len() == 1
        && matches!(pieces[0].kind, BlockKind::Blockquote { callout: None })
        && let Some(last) = out.last_mut()
        && matches!(last.kind, BlockKind::Blockquote { callout: None })
    {
        let quote = pieces.pop().unwrap();
        last.children.extend(quote.children);
    } else {
        out.extend(pieces);
    }
}

fn map_caret_after_convert(
    work: &RichDoc,
    start_top: usize,
    desired_offset: usize,
) -> DocSelection {
    if work.blocks.is_empty() {
        return DocSelection::caret(DocPos::start());
    }
    let block = &work.blocks[start_top.min(work.blocks.len() - 1)];
    let top_id = block.id;
    if let Some(source) = source_text(block) {
        let mut offset = desired_offset.min(source.len());
        while offset > 0 && !source.is_char_boundary(offset) {
            offset -= 1;
        }
        return DocSelection::caret(DocPos {
            block: top_id,
            path: PlacePath::Text,
            offset,
        });
    }
    let Some(pos) = first_pos_in_block(block, top_id, &mut Vec::new()) else {
        if let Some((start, _)) = work.editable_leaves().into_iter().next() {
            return DocSelection::caret(start);
        }
        return DocSelection::caret(DocPos::start());
    };
    let offset = work.text_at(&pos).map_or(0, |text| {
        let mut offset = desired_offset.min(text.text.len());
        while offset > 0 && !text.text.is_char_boundary(offset) {
            offset -= 1;
        }
        offset
    });
    DocSelection::caret(DocPos { offset, ..pos })
}

/// 顶层块类型转换（`set_block_kind` 默认参数）。
pub fn set_block_kind(
    doc: &RichDoc,
    selection: &DocSelection,
    cleanup: Option<DocSelection>,
    target: BlockTarget,
) -> Result<EditPlan, EditError> {
    set_block_kind_with(doc, selection, cleanup, target, ConvertOptions::default())
}

/// 顶层块类型转换（可带规则参数：有序起始编号/任务勾选/代码语言）。
pub fn set_block_kind_with(
    doc: &RichDoc,
    selection: &DocSelection,
    cleanup: Option<DocSelection>,
    target: BlockTarget,
    options: ConvertOptions,
) -> Result<EditPlan, EditError> {
    if doc.blocks.is_empty() {
        return Err(EditError::InvalidPosition("document is empty".into()));
    }
    validate_selection(doc, selection)?;
    if let Some(cleanup) = &cleanup {
        validate_selection(doc, cleanup)?;
    }
    if matches!(target, BlockTarget::ThematicBreak) {
        return Err(EditError::Unsupported(
            "thematic break must be inserted through insert_block".into(),
        ));
    }
    let mut work = doc.clone();
    let eff_selection = if let Some(cleanup) = &cleanup {
        DocSelection::caret(apply_cleanup(&mut work, cleanup)?)
    } else {
        selection.clone()
    };
    if work.blocks.is_empty() {
        return Err(EditError::Unsupported("document is empty".into()));
    }
    let (sel_start, sel_end) = work.ordered_selection(&eff_selection);
    if let Some(scope) = super::nested::convert_scope(&work, &eff_selection, target) {
        match scope {
            super::nested::ConvertScope::Container => {}
            super::nested::ConvertScope::Unsupported => {
                return Err(EditError::Unsupported(
                    "nested selection cannot be converted".into(),
                ));
            }
            super::nested::ConvertScope::Local {
                parent_steps,
                range,
            } => {
                let caret_steps = super::nested::text_steps(&selection.caret.path);
                let caret_in_first = cleanup.is_none()
                    && caret_steps.as_ref().is_some_and(|steps| {
                        steps.len() > parent_steps.len()
                            && steps[..parent_steps.len()] == parent_steps[..]
                            && steps[parent_steps.len()] as usize == range.start
                    });
                let desired_offset = if cleanup.is_some() {
                    eff_selection.caret.offset
                } else if caret_in_first {
                    selection.caret.offset
                } else {
                    0
                };
                return super::nested::set_block_kind_local(
                    doc,
                    work,
                    &sel_start,
                    &sel_end,
                    parent_steps,
                    range,
                    target,
                    &options,
                    desired_offset,
                );
            }
        }
    }
    let mut start_top = work
        .top_index(sel_start.block)
        .ok_or_else(|| EditError::InvalidPosition("convert start block missing".into()))?;
    let mut end_top = work
        .top_index(sel_end.block)
        .ok_or_else(|| EditError::InvalidPosition("convert end block missing".into()))?;
    if start_top < end_top {
        if top_block_bounds(&work, start_top).is_some_and(|(_, last)| doc_pos_eq(&last, &sel_start))
        {
            start_top += 1;
        }
        if top_block_bounds(&work, end_top).is_some_and(|(first, _)| doc_pos_eq(&first, &sel_end)) {
            if end_top == 0 {
                return Err(EditError::Unsupported(
                    "selection covers no top-level blocks".into(),
                ));
            }
            end_top -= 1;
        }
    }
    if start_top > end_top || start_top >= work.blocks.len() {
        return Err(EditError::Unsupported(
            "selection covers no top-level blocks".into(),
        ));
    }
    let old_blocks: Vec<Block> = work.blocks[start_top..=end_top].to_vec();
    if old_blocks
        .iter()
        .any(|block| !is_convertible_source(&block.kind))
    {
        return Err(EditError::Unsupported(
            "block kind cannot be converted".into(),
        ));
    }
    let desired_offset = if cleanup.is_some() {
        eff_selection.caret.offset
    } else if work.top_index(selection.caret.block) == Some(start_top) {
        selection.caret.offset
    } else {
        0
    };
    let mut out: Vec<Block> = Vec::new();
    let mut last_tag = MergeTag::None;
    for old in old_blocks {
        let (pieces, mode) = convert_one(&mut work, old, target, &options)?;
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
    work.blocks.splice(start_top..=end_top, out);
    // 转换产物与相邻同类列表合并：Markdown 无法表达相邻列表边界（审计 27·12）。
    crate::document::mutation::merge_adjacent_lists(&mut work.blocks);
    let selection_after = map_caret_after_convert(&work, start_top, desired_offset);
    finish_plan(doc, work, EditKind::Structure, selection_after)
}

fn doc_pos_eq(left: &DocPos, right: &DocPos) -> bool {
    left.block == right.block && left.path == right.path && left.offset == right.offset
}

pub(super) fn build_insert_blocks(
    work: &mut RichDoc,
    block: InsertBlock,
) -> Result<Vec<Block>, EditError> {
    match block {
        InsertBlock::Table { cols } => {
            if cols == 0 {
                return Err(EditError::Unsupported(
                    "table requires at least one column".into(),
                ));
            }
            let table = work.new_block(
                BlockKind::Table {
                    align: vec![Align::None; cols],
                    header: vec![RichText::default(); cols],
                    rows: vec![vec![RichText::default(); cols]],
                },
                RichText::default(),
                Vec::new(),
            );
            Ok(vec![table])
        }
        InsertBlock::CodeBlock => {
            let block = work.new_block(
                BlockKind::CodeBlock { lang: None },
                RichText::default(),
                Vec::new(),
            );
            Ok(vec![block])
        }
        InsertBlock::MathBlock => {
            let block = work.new_block(
                BlockKind::MathBlock { tex: String::new() },
                RichText::default(),
                Vec::new(),
            );
            Ok(vec![block])
        }
        InsertBlock::Callout => {
            let para = new_para(work, RichText::default());
            let head = CalloutHead {
                raw: format_head(CalloutKind::Note, None),
            };
            let block = work.new_block(
                BlockKind::Blockquote {
                    callout: Some(head),
                },
                RichText::default(),
                vec![para],
            );
            Ok(vec![block])
        }
        InsertBlock::ThematicBreak => {
            let block = work.new_block(BlockKind::ThematicBreak, RichText::default(), Vec::new());
            Ok(vec![block])
        }
        InsertBlock::Image => {
            let block = work.new_block(
                BlockKind::Image {
                    source: "![]()".to_owned(),
                },
                RichText::default(),
                Vec::new(),
            );
            Ok(vec![block])
        }
    }
}

fn insert_care(block: &Block) -> DocPos {
    let id = block.id;
    match &block.kind {
        BlockKind::Table { .. } => DocPos {
            block: id,
            path: PlacePath::Cell(0),
            offset: 0,
        },
        BlockKind::Blockquote { callout: Some(_) } => DocPos {
            block: id,
            path: PlacePath::Child(0, Box::new(PlacePath::Text)),
            offset: 0,
        },
        _ => DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 0,
        },
    }
}

/// 插入块（顶层文本块光标处拆分插入；空段落则直接替换）。
pub fn insert_block(
    doc: &RichDoc,
    selection: &DocSelection,
    cleanup: Option<DocSelection>,
    block: InsertBlock,
) -> Result<EditPlan, EditError> {
    let mut work = doc.clone();
    if !work.blocks.is_empty() {
        validate_selection(&work, selection)?;
    }
    if let Some(cleanup) = &cleanup {
        validate_selection(&work, cleanup)?;
    }
    if work.blocks.is_empty()
        && cleanup.is_none()
        && (selection.anchor != DocPos::start() || selection.caret != DocPos::start())
    {
        return Err(EditError::InvalidPosition(
            "empty document only accepts sentinel caret".into(),
        ));
    }
    let caret: Option<DocPos> = if let Some(cleanup) = &cleanup {
        Some(apply_cleanup(&mut work, cleanup)?)
    } else if work.blocks.is_empty() {
        None
    } else if selection.is_empty() {
        Some(selection.caret.clone())
    } else {
        let caret = delete_selection_in_work(&mut work, selection)?;
        if work.blocks.is_empty() {
            None
        } else {
            Some(caret)
        }
    };
    let is_break = matches!(block, InsertBlock::ThematicBreak);
    let mut new_blocks = build_insert_blocks(&mut work, block)?;
    if work.blocks.is_empty() {
        let care = if is_break {
            let para = new_para(&mut work, RichText::default());
            let care = DocPos {
                block: para.id,
                path: PlacePath::Text,
                offset: 0,
            };
            new_blocks.push(para);
            care
        } else {
            insert_care(&new_blocks[0])
        };
        work.blocks.extend(new_blocks);
        return finish_plan(doc, work, EditKind::Structure, DocSelection::caret(care));
    }
    let caret = caret.ok_or_else(|| {
        EditError::InvalidPosition("insert caret missing after deleting selection".into())
    })?;
    crate::document::edit::validate_pos(&work, &caret)?;
    if super::nested::is_nested_text_caret(&caret) {
        return super::nested::insert_block_nested(doc, work, &caret, block);
    }
    let top_index = work
        .top_index(caret.block)
        .ok_or_else(|| EditError::InvalidPosition("insert caret block missing".into()))?;
    if caret.path != PlacePath::Text
        || !matches!(
            work.blocks[top_index].kind,
            BlockKind::Paragraph | BlockKind::Heading { .. }
        )
    {
        return Err(EditError::Unsupported(
            "insert requires a top-level paragraph or heading".into(),
        ));
    }
    let blank = matches!(work.blocks[top_index].kind, BlockKind::Paragraph)
        && work.blocks[top_index].text.text.is_empty()
        && work.blocks[top_index].children.is_empty();
    if blank {
        let care = if is_break {
            let para = new_para(&mut work, RichText::default());
            let care = DocPos {
                block: para.id,
                path: PlacePath::Text,
                offset: 0,
            };
            new_blocks.push(para);
            care
        } else {
            insert_care(&new_blocks[0])
        };
        work.blocks.splice(top_index..=top_index, new_blocks);
        return finish_plan(doc, work, EditKind::Structure, DocSelection::caret(care));
    }
    let tail = {
        let current = &mut work.blocks[top_index];
        let mut tail = current.text.split_off(caret.offset);
        tail.trim_edge_breaks();
        current.text.trim_edge_breaks();
        tail
    };
    let tail_id = work.alloc_id();
    let mut tail_block = Block::new(BlockKind::Paragraph, tail, Vec::new());
    tail_block.id = tail_id;
    let care = if is_break {
        DocPos {
            block: tail_id,
            path: PlacePath::Text,
            offset: 0,
        }
    } else {
        insert_care(&new_blocks[0])
    };
    new_blocks.push(tail_block);
    work.blocks.splice(top_index + 1..top_index + 1, new_blocks);
    finish_plan(doc, work, EditKind::Structure, DocSelection::caret(care))
}
