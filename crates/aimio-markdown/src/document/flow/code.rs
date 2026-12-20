use super::list::{indent_item, outdent_item};
use super::*;

// ---------------------------------------------------------------------------
// Tab / Shift+Tab
// ---------------------------------------------------------------------------

struct LineSpan {
    start: usize,
    content_end: usize,
    full_end: usize,
}

fn line_spans(text: &str) -> Vec<LineSpan> {
    let mut out = Vec::new();
    let mut start = 0usize;
    loop {
        let (content_end, full_end) = match text[start..].find('\n') {
            Some(rel) => (start + rel, start + rel + 1),
            None => (text.len(), text.len()),
        };
        out.push(LineSpan {
            start,
            content_end,
            full_end,
        });
        if full_end >= text.len() {
            break;
        }
        start = full_end;
    }
    out
}

fn line_index_of(text: &str, offset: usize) -> usize {
    let offset = offset.min(text.len());
    text[..offset].bytes().filter(|&b| b == b'\n').count()
}

fn shift_after_insert(offset: usize, inserts: &[usize], delta: usize) -> usize {
    offset + inserts.iter().filter(|&&pos| pos <= offset).count() * delta
}

fn shift_after_removals(offset: usize, removals: &[(usize, usize)]) -> usize {
    let mut delta = 0usize;
    for &(start, len) in removals {
        let end = start + len;
        if offset >= end {
            delta += len;
        } else if offset > start {
            delta += offset - start;
            break;
        } else {
            break;
        }
    }
    offset.saturating_sub(delta)
}

fn code_tab_selection(
    doc: &RichDoc,
    mut work: RichDoc,
    selection: &DocSelection,
    caret: &DocPos,
    shift: bool,
) -> Result<EditPlan, EditError> {
    let ordered = work.ordered_selection(selection);
    let same_leaf = ordered.0.block == caret.block
        && ordered.1.block == caret.block
        && ordered.0.path == caret.path
        && ordered.1.path == caret.path;
    if !same_leaf {
        return Err(EditError::Unsupported(
            "code tab selection spans multiple leaves".into(),
        ));
    }
    let start_off = ordered.0.offset;
    let end_off = ordered.1.offset;
    let rich = work
        .text_at_mut(caret)
        .ok_or_else(|| EditError::InvalidPosition("code block missing".into()))?;
    let text = rich.text.clone();
    let spans = line_spans(&text);
    if !shift {
        let mut inserts = Vec::new();
        for span in &spans {
            if start_off < span.full_end && end_off > span.start && span.content_end > span.start {
                inserts.push(span.start);
            }
        }
        if !inserts.is_empty() {
            let mut next = String::with_capacity(text.len() + inserts.len() * 4);
            let mut cursor = 0usize;
            for &pos in &inserts {
                next.push_str(&text[cursor..pos]);
                next.push_str("    ");
                cursor = pos;
            }
            next.push_str(&text[cursor..]);
            *rich = if next.is_empty() {
                RichText::default()
            } else {
                RichText::plain(next)
            };
        }
        let reversed = work.cmp_pos(&selection.anchor, &selection.caret) == Ordering::Greater;
        let start_pos = DocPos {
            offset: shift_after_insert(start_off, &inserts, 4),
            ..ordered.0.clone()
        };
        let end_pos = DocPos {
            offset: shift_after_insert(end_off, &inserts, 4),
            ..ordered.1.clone()
        };
        let selection_after = if reversed {
            DocSelection::new(end_pos, start_pos)
        } else {
            DocSelection::new(start_pos, end_pos)
        };
        return finish_plan(doc, work, EditKind::Structure, selection_after);
    }
    let mut removals: Vec<(usize, usize)> = Vec::new();
    for span in &spans {
        if start_off < span.full_end && end_off > span.start {
            let content = &text[span.start..span.content_end];
            if content.starts_with('\t') {
                removals.push((span.start, 1));
            } else {
                let spaces = content.bytes().take_while(|&b| b == b' ').count().min(4);
                if spaces > 0 {
                    removals.push((span.start, spaces));
                }
            }
        }
    }
    if !removals.is_empty() {
        let mut next = text.clone();
        for &(pos, len) in removals.iter().rev() {
            next.replace_range(pos..pos + len, "");
        }
        *rich = if next.is_empty() {
            RichText::default()
        } else {
            RichText::plain(next)
        };
    }
    let reversed = work.cmp_pos(&selection.anchor, &selection.caret) == Ordering::Greater;
    let start_pos = DocPos {
        offset: shift_after_removals(start_off, &removals),
        ..ordered.0.clone()
    };
    let end_pos = DocPos {
        offset: shift_after_removals(end_off, &removals),
        ..ordered.1.clone()
    };
    let selection_after = if reversed {
        DocSelection::new(end_pos, start_pos)
    } else {
        DocSelection::new(start_pos, end_pos)
    };
    finish_plan(doc, work, EditKind::Structure, selection_after)
}

fn code_tab_caret(
    doc: &RichDoc,
    mut work: RichDoc,
    caret: &DocPos,
    shift: bool,
) -> Result<EditPlan, EditError> {
    let rich = work
        .text_at_mut(caret)
        .ok_or_else(|| EditError::InvalidPosition("code block missing".into()))?;
    let text = rich.text.clone();
    if !shift {
        let mut next = String::with_capacity(text.len() + 4);
        next.push_str(&text[..caret.offset]);
        next.push_str("    ");
        next.push_str(&text[caret.offset..]);
        *rich = RichText::plain(next);
        let new_caret = DocPos {
            offset: caret.offset + 4,
            ..caret.clone()
        };
        return finish_plan(
            doc,
            work,
            EditKind::Structure,
            DocSelection::caret(new_caret),
        );
    }
    let spans = line_spans(&text);
    let line_idx = line_index_of(&text, caret.offset).min(spans.len() - 1);
    let span = &spans[line_idx];
    let content = &text[span.start..span.content_end];
    let removal = if content.starts_with('\t') {
        1
    } else {
        content.bytes().take_while(|&b| b == b' ').count().min(4)
    };
    if removal == 0 {
        return finish_plan(doc, work, EditKind::Structure, selection_caret(caret));
    }
    let mut next = text.clone();
    next.replace_range(span.start..span.start + removal, "");
    *rich = if next.is_empty() {
        RichText::default()
    } else {
        RichText::plain(next)
    };
    let removals = vec![(span.start, removal)];
    let new_offset = shift_after_removals(caret.offset, &removals);
    let new_caret = DocPos {
        offset: new_offset,
        ..caret.clone()
    };
    finish_plan(
        doc,
        work,
        EditKind::Structure,
        DocSelection::caret(new_caret),
    )
}

fn selection_caret(caret: &DocPos) -> DocSelection {
    DocSelection::caret(caret.clone())
}

/// Tab / Shift+Tab 规划；未命中返回 `Unsupported`（UI 走既有分支）。
pub fn tab(doc: &RichDoc, selection: &DocSelection, shift: bool) -> Result<EditPlan, EditError> {
    if doc.blocks.is_empty() {
        return Err(EditError::Unsupported("empty document tab".into()));
    }
    validate_selection(doc, selection)?;
    let mut work = doc.clone();
    let caret = selection.caret.clone();
    validate_pos(&work, &caret)?;
    let loc = locate(&work, &caret)
        .ok_or_else(|| EditError::InvalidPosition("tab caret missing".into()))?;
    if loc.cell.is_some() {
        return Err(EditError::Unsupported(
            "table tab is handled by caller".into(),
        ));
    }
    if source_text_at(&work, &caret).is_some() {
        return Err(EditError::Unsupported(
            "source box tab is handled by caller".into(),
        ));
    }
    let leaf_kind = block_at_path(&work, loc.top, &loc.path)
        .map(|block| block.kind.clone())
        .ok_or_else(|| EditError::InvalidPosition("tab target missing".into()))?;
    if matches!(leaf_kind, BlockKind::CodeBlock { .. }) {
        if selection.is_empty() {
            return code_tab_caret(doc, work, &caret, shift);
        }
        return code_tab_selection(doc, work, selection, &caret, shift);
    }
    if !loc.path.is_empty()
        && loc.path.last() == Some(&0)
        && matches!(leaf_kind, BlockKind::Paragraph)
    {
        let item_path = &loc.path[..loc.path.len() - 1];
        let parent_kind = block_at_path(&work, loc.top, item_path).map(|block| block.kind.clone());
        if matches!(parent_kind, Some(BlockKind::ListItem { .. })) {
            let len = loc.path.len();
            let list_path = &loc.path[..len - 2];
            let item_index = loc.path[len - 2];
            let top_id = work.blocks[loc.top].id;
            let new_caret = if shift {
                outdent_item(
                    &mut work,
                    top_id,
                    loc.top,
                    list_path,
                    item_index,
                    caret.offset,
                    false,
                )?
            } else {
                indent_item(&mut work, loc.top, list_path, item_index, caret.offset)?
            };
            return finish_plan(
                doc,
                work,
                EditKind::Structure,
                DocSelection::caret(new_caret),
            );
        }
    }
    Err(EditError::Unsupported(
        "tab is not handled by structural rules".into(),
    ))
}
