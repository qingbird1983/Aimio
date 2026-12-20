//! 模型层查找/替换（Phase-11 §4.5）：ASCII 大小写不敏感非重叠子串；
//! 作用于模型可见文本（跳过源码框/行内对象占位，不跨叶/块/单元格）。

use std::ops::Range;

use crate::document::edit::{EditError, EditKind, EditPlan, finish_plan, validate_selection};
use crate::document::model::*;

pub const FIND_MATCH_LIMIT: usize = 10_000;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FindMatch {
    pub block: BlockId,
    pub path: PlacePath,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindResults {
    pub matches: Vec<FindMatch>,
    pub truncated: bool,
}

/// ASCII 大小写不敏感的子串搜索；非重叠语义，窗口起点落在字符边界（多字节安全）。
/// 源码编辑器查找与模型编辑页查找共用的单一算法真源。
pub fn find_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    if query.is_empty() {
        return ranges;
    }
    let hay = text.as_bytes();
    let needle_bytes = query.as_bytes();
    if needle_bytes.len() > hay.len() {
        return ranges;
    }
    let mut start = 0;
    while start <= hay.len() - needle_bytes.len() {
        if text.is_char_boundary(start) {
            let end = start + needle_bytes.len();
            let window = &hay[start..end];
            if window
                .iter()
                .zip(needle_bytes)
                .all(|(byte, wanted)| byte.eq_ignore_ascii_case(wanted))
            {
                ranges.push(start..end);
                start = end;
                continue;
            }
        }
        start += 1;
    }
    ranges
}

/// 在模型可见文本中查找全部命中（文档序；跳过行内对象占位，不跨叶/块/单元格）。
pub fn find(doc: &RichDoc, query: &str) -> FindResults {
    let mut out = FindResults::default();
    if query.is_empty() {
        return out;
    }
    let scan = |segment: &str, base: usize, leaf: &DocPos, out: &mut FindResults| -> bool {
        for range in find_ranges(segment, query) {
            if out.matches.len() >= FIND_MATCH_LIMIT {
                out.truncated = true;
                return false;
            }
            out.matches.push(FindMatch {
                block: leaf.block,
                path: leaf.path.clone(),
                range: base + range.start..base + range.end,
            });
        }
        true
    };
    for (leaf_start, _) in doc.editable_leaves() {
        let Some(text) = doc.text_at(&leaf_start) else {
            continue;
        };
        let bytes = &text.text;
        let mut seg_start = 0usize;
        let mut stopped = false;
        for (index, ch) in bytes.char_indices() {
            if ch != OBJECT_CHAR {
                continue;
            }
            if index > seg_start
                && !scan(&bytes[seg_start..index], seg_start, &leaf_start, &mut out)
            {
                stopped = true;
                break;
            }
            seg_start = index + OBJECT_CHAR.len_utf8();
        }
        if stopped {
            break;
        }
        if seg_start < bytes.len() && !scan(&bytes[seg_start..], seg_start, &leaf_start, &mut out) {
            break;
        }
        if out.truncated {
            break;
        }
    }
    out
}

fn validate_replacement(replacement: &str) -> Result<(), EditError> {
    if replacement.contains(['\n', '\r']) || replacement.contains(OBJECT_CHAR) {
        return Err(EditError::InvalidText(
            "replacement contains invalid characters".into(),
        ));
    }
    Ok(())
}

fn checked_leaf_start(matched: &FindMatch) -> DocPos {
    DocPos {
        block: matched.block,
        path: matched.path.clone(),
        offset: 0,
    }
}

/// 替换单个命中（独立撤销步 `EditKind::Other`）。
pub fn replace_match(
    doc: &RichDoc,
    selection: &DocSelection,
    matched: &FindMatch,
    replacement: &str,
) -> Result<EditPlan, EditError> {
    validate_replacement(replacement)?;
    if doc.blocks.is_empty() {
        return Err(EditError::InvalidPosition("document is empty".into()));
    }
    validate_selection(doc, selection)?;
    let leaf_start = checked_leaf_start(matched);
    let text = doc
        .text_at(&leaf_start)
        .ok_or_else(|| EditError::Unsupported("find match leaf missing".into()))?;
    let len = text.text.len();
    if matched.range.start > matched.range.end
        || matched.range.end > len
        || !text.text.is_char_boundary(matched.range.start)
        || !text.text.is_char_boundary(matched.range.end)
        || text.text[matched.range.clone()].contains(OBJECT_CHAR)
    {
        return Err(EditError::InvalidRange("find match range invalid".into()));
    }
    let mut marks = text.marks_at(matched.range.start);
    marks.inline = None;
    let mut work = doc.clone();
    let rich = work
        .text_at_mut(&leaf_start)
        .ok_or_else(|| EditError::InvalidPosition("find match leaf missing".into()))?;
    rich.replace_range(matched.range.clone(), replacement, marks);
    let caret = DocPos {
        offset: matched.range.start + replacement.len(),
        ..leaf_start
    };
    finish_plan(doc, work, EditKind::Other, DocSelection::caret(caret))
}

/// 全部替换（内部重新查找；一次补丁，一步撤销 `EditKind::ReplaceAll`）。
/// 命中超过 `FIND_MATCH_LIMIT` 时仅替换已收集的命中。
pub fn replace_all(doc: &RichDoc, query: &str, replacement: &str) -> Result<EditPlan, EditError> {
    if query.is_empty() {
        return Err(EditError::Unsupported("find query is empty".into()));
    }
    validate_replacement(replacement)?;
    let results = find(doc, query);
    if results.matches.is_empty() {
        return Err(EditError::Unsupported("no matches".into()));
    }
    let mut work = doc.clone();
    for matched in results.matches.iter().rev() {
        let leaf_start = checked_leaf_start(matched);
        let mut marks = work
            .text_at(&leaf_start)
            .ok_or_else(|| EditError::Unsupported("find match leaf missing".into()))?
            .marks_at(matched.range.start);
        marks.inline = None;
        let rich = work
            .text_at_mut(&leaf_start)
            .ok_or_else(|| EditError::InvalidPosition("find match leaf missing".into()))?;
        rich.replace_range(matched.range.clone(), replacement, marks);
    }
    let selection_after = DocSelection::caret(work.start_pos());
    finish_plan(doc, work, EditKind::ReplaceAll, selection_after)
}
