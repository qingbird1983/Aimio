use super::*;

fn first_editable_in_top_block(work: &RichDoc, block_id: BlockId) -> Option<DocPos> {
    let block = work.blocks.iter().find(|block| block.id == block_id)?;
    if source_text(block).is_some() {
        return Some(DocPos {
            block: block_id,
            path: PlacePath::Text,
            offset: 0,
        });
    }
    let mut indices = Vec::new();
    if let Some(pos) = first_pos_in_block(block, block_id, &mut indices) {
        return Some(pos);
    }
    work.editable_leaves()
        .into_iter()
        .find(|(start, _)| start.block == block_id)
        .map(|(start, _)| start)
}

fn fallback_caret_pos(work: &RichDoc) -> Result<DocPos, EditError> {
    if work.blocks.is_empty() {
        return Ok(DocPos::start());
    }
    if let Some((start, _)) = work.editable_leaves().into_iter().next() {
        return Ok(start);
    }
    Err(EditError::Unsupported(
        "document has no editable position".into(),
    ))
}

/// 列表项反缩进（嵌套项升为父级同级项；顶层项转 Paragraph/提升子块）。
pub(super) fn outdent_item(
    work: &mut RichDoc,
    top_id: BlockId,
    top_index: usize,
    list_path: &[usize],
    item_index: usize,
    old_offset: usize,
    keep_empty_paragraph: bool,
) -> Result<DocPos, EditError> {
    if list_path.is_empty() {
        let list_kind = work
            .blocks
            .get(top_index)
            .map(|block| block.kind.clone())
            .ok_or_else(|| EditError::InvalidPosition("list block missing".into()))?;
        let old_list_id = work.blocks[top_index].id;
        let (ordered, orig_start) = match list_kind {
            BlockKind::List { ordered, start } => (ordered, start.unwrap_or(1)),
            _ => return Err(EditError::InvalidPosition("list block missing".into())),
        };
        let items: Vec<Block> = std::mem::take(&mut work.blocks[top_index].children);
        if item_index >= items.len() {
            return Err(EditError::InvalidPosition("list item missing".into()));
        }
        let mut iter = items.into_iter();
        let before: Vec<Block> = iter.by_ref().take(item_index).collect();
        let item = iter.next().unwrap();
        let after: Vec<Block> = iter.collect();
        if !matches!(item.kind, BlockKind::ListItem { .. }) {
            return Err(EditError::Invariant("list child is not a list item".into()));
        }
        let mut kids = item.children.into_iter();
        let first = kids.next();
        let mut extras: Vec<Block> = kids.collect();
        let mut para: Option<Block> = None;
        let mut prefix_block: Option<Block> = None;
        match first {
            Some(block) if matches!(block.kind, BlockKind::Paragraph) => {
                if keep_empty_paragraph || !block.text.text.is_empty() {
                    para = Some(block);
                }
            }
            Some(block) => prefix_block = Some(block),
            None => {}
        }
        if let Some(block) = prefix_block {
            extras.insert(0, block);
        }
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
        let para_caret = para
            .as_ref()
            .map(|block| (block.id, clamp_offset(&block.text.text, old_offset)));
        if let Some(block) = para {
            replacement.push(block);
        }
        let promoted_first = extras.first().map(|block| block.id);
        replacement.extend(extras);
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
        work.blocks.splice(top_index..=top_index, replacement);
        if let Some((block, offset)) = para_caret {
            return Ok(DocPos {
                block,
                path: PlacePath::Text,
                offset,
            });
        }
        if let Some(block) = promoted_first
            && let Some(pos) = first_editable_in_top_block(work, block)
        {
            return Ok(pos);
        }
        return fallback_caret_pos(work);
    }

    // 嵌套项：从子 List 移出，插到父 ListItem 之后的父级 List。
    let parent_path = &list_path[..list_path.len() - 1];
    let parent_kind = block_at_path(work, top_index, parent_path)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("nested list parent missing".into()))?;
    if !matches!(parent_kind, BlockKind::ListItem { .. }) {
        return Err(EditError::Unsupported(
            "nested list outdent requires a list item parent".into(),
        ));
    }
    let inner_slot = *list_path.last().unwrap_or(&0);
    let parent_item_index = *parent_path.last().unwrap_or(&0);
    let grandparent_path = &parent_path[..parent_path.len() - 1];
    let (item, inner_empty) = {
        let inner = block_mut_at(work, top_index, list_path)
            .ok_or_else(|| EditError::InvalidPosition("inner list missing".into()))?;
        if item_index >= inner.children.len() {
            return Err(EditError::InvalidPosition("nested item missing".into()));
        }
        let item = inner.children.remove(item_index);
        (item, inner.children.is_empty())
    };
    if inner_empty {
        let parent = block_mut_at(work, top_index, parent_path)
            .ok_or_else(|| EditError::InvalidPosition("nested list parent missing".into()))?;
        if inner_slot >= parent.children.len() {
            return Err(EditError::InvalidPosition(
                "nested list slot missing".into(),
            ));
        }
        parent.children.remove(inner_slot);
    }
    let insert_at = parent_item_index + 1;
    {
        let gp = block_mut_at(work, top_index, grandparent_path)
            .ok_or_else(|| EditError::InvalidPosition("parent list missing".into()))?;
        if !matches!(gp.kind, BlockKind::List { .. }) || insert_at > gp.children.len() {
            return Err(EditError::InvalidPosition(
                "parent list slot missing".into(),
            ));
        }
        gp.children.insert(insert_at, item);
    }
    let mut indices = grandparent_path.to_vec();
    indices.push(insert_at);
    indices.push(0);
    let path = path_from_indices(&u32s(&indices), PlacePath::Text);
    let probe = DocPos {
        block: top_id,
        path,
        offset: 0,
    };
    let offset = work
        .text_at(&probe)
        .map_or(0, |text| clamp_offset(&text.text, old_offset));
    Ok(DocPos { offset, ..probe })
}

pub(super) fn indent_item(
    work: &mut RichDoc,
    top_index: usize,
    list_path: &[usize],
    item_index: usize,
    old_offset: usize,
) -> Result<DocPos, EditError> {
    if item_index == 0 {
        return Err(EditError::Unsupported(
            "first sibling list item cannot be indented".into(),
        ));
    }
    let top_id = work.blocks[top_index].id;
    let (ordered, item) = {
        let list = block_mut_at(work, top_index, list_path)
            .ok_or_else(|| EditError::InvalidPosition("list missing".into()))?;
        let ordered = match &list.kind {
            BlockKind::List { ordered, .. } => *ordered,
            _ => return Err(EditError::InvalidPosition("list missing".into())),
        };
        if item_index >= list.children.len() {
            return Err(EditError::InvalidPosition("list item missing".into()));
        }
        (ordered, list.children.remove(item_index))
    };
    let mut prev_indices = list_path.to_vec();
    prev_indices.push(item_index - 1);
    let (nested_exists, nested_idx, nested_count) = {
        let prev = block_at_path(work, top_index, &prev_indices)
            .ok_or_else(|| EditError::InvalidPosition("previous item missing".into()))?;
        if !matches!(prev.kind, BlockKind::ListItem { .. }) {
            return Err(EditError::Unsupported(
                "previous sibling is not a list item".into(),
            ));
        }
        match prev.children.last() {
            Some(last) if matches!(last.kind, BlockKind::List { .. }) => {
                (true, prev.children.len() - 1, last.children.len())
            }
            _ => (false, prev.children.len(), 0),
        }
    };
    if nested_exists {
        let prev = block_mut_at(work, top_index, &prev_indices)
            .ok_or_else(|| EditError::InvalidPosition("previous item missing".into()))?;
        if let Some(BlockKind::List { .. }) = prev.children.get(nested_idx).map(|b| &b.kind) {
            prev.children[nested_idx].children.push(item);
        } else {
            return Err(EditError::Invariant("nested list vanished".into()));
        }
    } else {
        let nested_id = work.alloc_id();
        let mut nested = Block::new(
            BlockKind::List {
                ordered,
                start: if ordered { Some(1) } else { None },
            },
            RichText::default(),
            vec![item],
        );
        nested.id = nested_id;
        let prev = block_mut_at(work, top_index, &prev_indices)
            .ok_or_else(|| EditError::InvalidPosition("previous item missing".into()))?;
        prev.children.push(nested);
    }
    let mut indices = prev_indices;
    indices.push(nested_idx);
    indices.push(nested_count);
    indices.push(0);
    let path = path_from_indices(&u32s(&indices), PlacePath::Text);
    let probe = DocPos {
        block: top_id,
        path,
        offset: 0,
    };
    let offset = work
        .text_at(&probe)
        .map_or(0, |text| clamp_offset(&text.text, old_offset));
    Ok(DocPos { offset, ..probe })
}
