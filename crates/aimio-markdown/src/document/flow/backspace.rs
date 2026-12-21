use super::list::outdent_item;
use super::*;

// ---------------------------------------------------------------------------
// Backspace
// ---------------------------------------------------------------------------

/// 结构退格规则（空选区、offset==0）：命中返回 `Some(Plan)`，否则 `None` 回退既有删除。
pub fn backspace(doc: &RichDoc, selection: &DocSelection) -> Result<Option<EditPlan>, EditError> {
    if doc.blocks.is_empty() {
        return Ok(None);
    }
    validate_selection(doc, selection)?;
    if !selection.is_empty() {
        return Ok(None);
    }
    let caret = &selection.caret;
    if caret.offset != 0 {
        return Ok(None);
    }
    let mut work = doc.clone();
    let loc = match locate(&work, caret) {
        Some(loc) => loc,
        None => return Ok(None),
    };
    if loc.cell.is_some() {
        return Ok(None);
    }
    if source_text_at(&work, caret).is_some() {
        return Ok(None);
    }
    let leaf_kind = block_at_path(&work, loc.top, &loc.path)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("backspace target missing".into()))?;
    if matches!(leaf_kind, BlockKind::CodeBlock { .. }) {
        return Ok(None);
    }
    let top_id = work.blocks[loc.top].id;

    // 1) 列表项首段 offset 0
    if !loc.path.is_empty()
        && loc.path.last() == Some(&0)
        && matches!(leaf_kind, BlockKind::Paragraph)
    {
        let item_path = &loc.path[..loc.path.len() - 1];
        let parent_kind = block_at_path(&work, loc.top, item_path).map(|block| block.kind.clone());
        if matches!(parent_kind, Some(BlockKind::ListItem { .. })) {
            let (list_path, item_index) = super::split_item_path(&loc.path);
            if !list_path.is_empty() {
                // 嵌套层级 → 反缩进
                let new_caret = outdent_item(
                    &mut work,
                    top_id,
                    loc.top,
                    list_path,
                    item_index,
                    caret.offset,
                    false,
                )?;
                return Ok(Some(finish_plan(
                    doc,
                    work,
                    EditKind::Structure,
                    DocSelection::caret(new_caret),
                )?));
            }
            if item_index > 0 {
                // 顶层非首项 → 并入前一同级项
                let caret_pos = merge_into_previous_item(&mut work, top_id, loc.top, item_index)?;
                return Ok(Some(finish_plan(
                    doc,
                    work,
                    EditKind::Structure,
                    DocSelection::caret(caret_pos),
                )?));
            }
            // 顶层首项 → 退出列表为顶层 Paragraph
            let new_caret = outdent_item(
                &mut work,
                top_id,
                loc.top,
                &[],
                item_index,
                caret.offset,
                true,
            )?;
            return Ok(Some(finish_plan(
                doc,
                work,
                EditKind::Structure,
                DocSelection::caret(new_caret),
            )?));
        }
    }

    // 2) 引用/callout/脚注定义内首段段首（顶层容器）→ 退出容器
    if !loc.path.is_empty()
        && loc.path.last() == Some(&0)
        && matches!(leaf_kind, BlockKind::Paragraph)
    {
        let container_path = &loc.path[..loc.path.len() - 1];
        let container_kind =
            block_at_path(&work, loc.top, container_path).map(|block| block.kind.clone());
        if matches!(
            container_kind,
            Some(BlockKind::Blockquote { .. } | BlockKind::FootnoteDefinition { .. })
        ) && loc.path.len() == 1
        {
            let top = loc.top;
            let para = {
                let container = &mut work.blocks[top];
                if container.children.is_empty() {
                    return Ok(None);
                }
                container.children.remove(0)
            };
            let para_id = para.id;
            if work.blocks[top].children.is_empty() {
                work.blocks[top] = para;
            } else {
                work.blocks.insert(top, para);
            }
            return Ok(Some(finish_plan(
                doc,
                work,
                EditKind::Structure,
                DocSelection::caret(DocPos {
                    block: para_id,
                    path: PlacePath::Text,
                    offset: 0,
                }),
            )?));
        }
    }

    // 3) 任意块首且前一顶层块为分隔线 → 删除分隔线
    if is_first_editable_in_top_block(&work, loc.top, caret)
        && loc.top > 0
        && matches!(work.blocks[loc.top - 1].kind, BlockKind::ThematicBreak)
    {
        work.blocks.remove(loc.top - 1);
        return Ok(Some(finish_plan(
            doc,
            work,
            EditKind::Structure,
            DocSelection::caret(caret.clone()),
        )?));
    }
    Ok(None)
}

fn is_first_editable_in_top_block(work: &RichDoc, top_index: usize, caret: &DocPos) -> bool {
    let block_id = work.blocks[top_index].id;
    work.editable_leaves()
        .into_iter()
        .find(|(start, _)| start.block == block_id)
        .is_some_and(|(start, _)| {
            start.block == caret.block && start.path == caret.path && start.offset == 0
        })
}

// 与 `mutation.rs` 跨块删除的「文本合并」是两份实现（段首退格 vs 选区删除），
// 行为靠约定同步；改动须互相核对（审计 27·20），回归由 fuzz 与门面测试把守。
fn merge_into_previous_item(
    work: &mut RichDoc,
    _top_id: BlockId,
    top_index: usize,
    item_index: usize,
) -> Result<DocPos, EditError> {
    let top_id = work.blocks[top_index].id;
    let current = {
        let list = block_mut_at(work, top_index, &[])
            .ok_or_else(|| EditError::InvalidPosition("top list missing".into()))?;
        if item_index == 0 || item_index >= list.children.len() {
            return Err(EditError::InvalidPosition("list item missing".into()));
        }
        list.children.remove(item_index)
    };
    let mut current_children = current.children.into_iter();
    let mut first_para = match current_children.next() {
        Some(block) if matches!(block.kind, BlockKind::Paragraph) => block,
        Some(_) => {
            return Err(EditError::Unsupported(
                "list item has no leading paragraph".into(),
            ));
        }
        None => {
            return Err(EditError::Unsupported("list item is empty".into()));
        }
    };
    let extras: Vec<Block> = current_children.collect();
    let prev_path = [item_index - 1];
    let (target_para_index, offset_before, moved_first_block) = {
        let prev = block_mut_at(work, top_index, &prev_path)
            .ok_or_else(|| EditError::InvalidPosition("previous item missing".into()))?;
        let last_para = prev
            .children
            .iter()
            .rposition(|block| matches!(block.kind, BlockKind::Paragraph));
        if let Some(index) = last_para {
            let len = prev.children[index].text.text.len();
            prev.children[index]
                .text
                .append(std::mem::take(&mut first_para.text));
            (Some(index), len, false)
        } else if prev.children.is_empty() {
            (Some(0), 0, true)
        } else {
            // 无段落子块：把首段块放到最前承接文本
            (Some(0), 0, true)
        }
    };
    if moved_first_block {
        let prev = block_mut_at(work, top_index, &prev_path)
            .ok_or_else(|| EditError::InvalidPosition("previous item missing".into()))?;
        if prev.children.is_empty() {
            prev.children.push(first_para);
        } else {
            prev.children.insert(0, first_para);
        }
    }
    {
        let prev = block_mut_at(work, top_index, &prev_path)
            .ok_or_else(|| EditError::InvalidPosition("previous item missing".into()))?;
        prev.children.extend(extras);
    }
    let para_idx = target_para_index.unwrap_or(0);
    let indices = vec![item_index - 1, para_idx];
    let path = path_from_indices(&u32s(&indices), PlacePath::Text);
    let probe = DocPos {
        block: top_id,
        path,
        offset: 0,
    };
    let target_offset = work
        .text_at(&probe)
        .map_or(0, |text| clamp_offset(&text.text, offset_before));
    Ok(DocPos {
        offset: target_offset,
        ..probe
    })
}
