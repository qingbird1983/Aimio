//! 源码编辑器查找状态与替换计划（纯逻辑，不碰 UI）。

use std::ops::Range;

use aimio_markdown::document::search::find_ranges;

use crate::model::TextPatch;

/// 查找替换的状态(编辑器打开期间保持;切文档不重置,原版同口径)。
#[derive(Default)]
pub struct FindState {
    pub open: bool,
    pub replace_open: bool,
    pub query: String,
    pub replacement: String,
    /// 与 `searched` 对应的命中列表(字节范围)。
    pub matches: Vec<Range<usize>>,
    /// 最近一次计算 matches 用的 query(变化才重算)。
    pub searched: String,
    /// 最近一次计算 matches 时的编辑器内容(替换 / 切换文档后偏移会失效)。
    pub snapshot: String,
    pub current: usize,
    /// 打开查找条时自动聚焦查询框（打开/切换时置位，渲染一帧后由界面层取走）。
    pub focus_query: bool,
}

impl FindState {
    /// 丢弃命中列表(切换 / 清空文档时调用；下一帧按新内容重算)。
    pub fn reset_matches(&mut self) {
        self.matches.clear();
        self.searched.clear();
        self.snapshot.clear();
        self.current = 0;
    }
}

/// 搜索词或编辑器内容变了才重算命中：替换与切换文档都会改动内容，
/// 旧字节范围不能继续用于下一次替换。
pub fn sync_matches(state: &mut FindState, value: &str) {
    if state.query == state.searched && state.snapshot == value {
        return;
    }
    state.searched = state.query.clone();
    state.snapshot = value.to_owned();
    state.matches = find_ranges(value, &state.query);
    state.current = 0;
}

/// 下一个 / 上一个命中的循环索引；无命中返回 0。
pub fn step(current: usize, count: usize, next: bool) -> usize {
    if count == 0 {
        return 0;
    }
    if next {
        (current + 1) % count
    } else {
        (current + count - 1) % count
    }
}

/// 全部替换的编辑组：每条命中产出一次等长/变长替换（应用顺序与撤销由模型决定）。
pub fn replacement_edits(
    text: &str,
    matches: &[Range<usize>],
    replacement: &str,
) -> Vec<TextPatch> {
    matches
        .iter()
        .filter_map(|range| {
            let before = text.get(range.clone())?.to_owned();
            Some(TextPatch {
                start: range.start,
                before,
                after: replacement.to_owned(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_markdown::document::search::find_ranges;

    #[test]
    fn ascii_case_insensitive_matches() {
        let hits = find_ranges("Hello hello HELLO", "hello");
        assert_eq!(hits, vec![0..5, 6..11, 12..17]);
    }

    #[test]
    fn multibyte_text_is_safe() {
        let hits = find_ranges("中文abc中文", "abc");
        assert_eq!(hits, vec![6..9]);
    }

    #[test]
    fn overlapping_hits_are_not_reported() {
        assert_eq!(find_ranges("aaaa", "aa"), vec![0..2, 2..4]);
        assert_eq!(find_ranges("ababa", "aba"), vec![0..3]);
        assert_eq!(find_ranges("aaa", "aa"), vec![0..2]);
    }

    #[test]
    fn empty_needle_has_no_matches() {
        assert!(find_ranges("abc", "").is_empty());
    }

    #[test]
    fn matches_recompute_after_replace_changes_content() {
        let mut state = FindState {
            query: "foo".to_owned(),
            ..FindState::default()
        };
        sync_matches(&mut state, "foo foo");
        assert_eq!(state.matches, vec![0..3, 4..7]);

        sync_matches(&mut state, "foo bar");
        assert_eq!(state.matches, vec![0..3]);
    }

    #[test]
    fn step_cycles_and_replacement_edits_skip_invalid_ranges() {
        assert_eq!(step(0, 3, true), 1);
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(0, 0, true), 0);
        let edits = replacement_edits("foo foo", &[0..3, 4..7], "bar");
        assert_eq!(edits.len(), 2);
        assert_eq!(edits[0].after, "bar");
        assert_eq!(edits[1].start, 4);
        let bad = vec![Range { start: 10, end: 12 }];
        assert!(replacement_edits("foo", &bad, "x").is_empty());
    }
}
