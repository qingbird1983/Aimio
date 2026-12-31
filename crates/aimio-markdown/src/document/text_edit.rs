//! 对整篇源文本的一次纯文本编辑（Phase-29 统一编辑内核）：规划器输出、`TextDoc::apply` 消费。

use std::ops::Range;

use crate::document::{EditKind, SourceSelection};

/// 一次源文本提交：替换 `range` 为 `insert`，并指向提交后的规范选区。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEdit {
    pub range: Range<usize>,
    pub insert: String,
    pub selection_after: SourceSelection,
    pub kind: EditKind,
}

impl TextEdit {
    pub fn new(
        range: Range<usize>,
        insert: impl Into<String>,
        selection_after: SourceSelection,
        kind: EditKind,
    ) -> Self {
        Self {
            range,
            insert: insert.into(),
            selection_after,
            kind,
        }
    }
}

/// 求新旧源文本的最小替换区间：公共 UTF-8 边界前缀/后缀，返回 `(start, old_end, new_end)`。
pub fn diff_bounds(old: &str, new: &str) -> (usize, usize, usize) {
    let old_bytes = old.as_bytes();
    let new_bytes = new.as_bytes();
    let mut prefix = 0usize;
    let max_prefix = old_bytes.len().min(new_bytes.len());
    while prefix < max_prefix && old_bytes[prefix] == new_bytes[prefix] {
        prefix += 1;
    }
    while prefix > 0 && (!old.is_char_boundary(prefix) || !new.is_char_boundary(prefix)) {
        prefix -= 1;
    }
    let mut suffix = 0usize;
    let max_suffix = (old_bytes.len() - prefix).min(new_bytes.len() - prefix);
    while suffix < max_suffix
        && old_bytes[old_bytes.len() - 1 - suffix] == new_bytes[new_bytes.len() - 1 - suffix]
    {
        suffix += 1;
    }
    while suffix > 0
        && (!old.is_char_boundary(old_bytes.len() - suffix)
            || !new.is_char_boundary(new_bytes.len() - suffix))
    {
        suffix -= 1;
    }
    (prefix, old_bytes.len() - suffix, new_bytes.len() - suffix)
}
