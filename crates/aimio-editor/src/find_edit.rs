//! 富文本编辑页查找状态与纯逻辑（文档真源在 `aimio-markdown::document`）。

use std::cmp::Ordering;

use aimio_markdown::document::search::{FindMatch, FindResults, find};
use aimio_markdown::document::{DocPos, RichDoc};

/// 编辑页查找/替换状态（独立于源码编辑器 `FindState`；关闭/重导入时清）。
#[derive(Default)]
pub struct FindEdit {
    pub open: bool,
    pub replace_open: bool,
    pub query: String,
    pub replacement: String,
    pub results: FindResults,
    pub current: usize,
    pub searched_query: String,
    pub searched_revision: u64,
    pub focus_query: bool,
    pub bar_focused: bool,
    pub scroll_pending: Option<usize>,
}

impl FindEdit {
    pub fn close(&mut self) {
        self.open = false;
        self.replace_open = false;
        self.focus_query = false;
        self.bar_focused = false;
        self.scroll_pending = None;
    }

    /// 仅当 query 或文档 revision 变化时重算；`current` 重算后 clamp。
    pub fn sync(&mut self, doc: &RichDoc, revision: u64) {
        if !self.open {
            return;
        }
        if self.searched_query == self.query && self.searched_revision == revision {
            return;
        }
        let query_changed = self.searched_query != self.query;
        let had_matches = !self.results.matches.is_empty();
        let previous_current = self.current;
        self.searched_query.clone_from(&self.query);
        self.searched_revision = revision;
        self.results = find(doc, &self.query);
        let count = self.results.matches.len();
        if query_changed || count == 0 {
            self.current = 0;
        } else if self.current >= count {
            self.current = count - 1;
        }
        if count > 0 && (query_changed || !had_matches || self.current != previous_current) {
            self.scroll_pending = Some(self.current);
        } else if count == 0 {
            self.scroll_pending = None;
        }
    }

    /// 下一个 / 上一个命中（循环）并登记滚动到当前命中。
    pub fn step(&mut self, next: bool) {
        let count = self.results.matches.len();
        if count == 0 {
            return;
        }
        self.current = crate::find::step(self.current, count, next);
        self.scroll_pending = Some(self.current);
    }
}

/// 替换当前命中后：在剩余命中里找第一个不早于光标位置的索引；无命中返回 None。
pub fn next_match_after(doc: &RichDoc, matches: &[FindMatch], caret: &DocPos) -> Option<usize> {
    if matches.is_empty() {
        return None;
    }
    let index = matches
        .iter()
        .position(|matched| {
            let pos = DocPos {
                block: matched.block,
                path: matched.path.clone(),
                offset: matched.range.start,
            };
            doc.cmp_pos(&pos, caret) != Ordering::Less
        })
        .unwrap_or(0);
    Some(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_markdown::document::import_document;
    use aimio_markdown::parse::Document;

    fn doc(source: &str) -> RichDoc {
        let parsed = Document::parse(source).expect("parse");
        import_document(&parsed, source).expect("import")
    }

    #[test]
    fn sync_recomputes_on_query_or_revision_and_clamps_current() {
        let doc = doc("foo bar foo");
        let mut find = FindEdit {
            open: true,
            query: "foo".into(),
            ..FindEdit::default()
        };
        find.sync(&doc, 1);
        assert_eq!(find.results.matches.len(), 2);
        assert_eq!(find.current, 0);
        find.step(true);
        assert_eq!(find.current, 1);
        assert_eq!(find.scroll_pending, Some(1));

        find.query = "bar".into();
        find.sync(&doc, 2);
        assert_eq!(find.results.matches.len(), 1);
        assert_eq!(find.current, 0);
        find.close();
        assert!(!find.open);
    }

    #[test]
    fn next_match_after_picks_first_match_not_before_caret() {
        let doc = doc("foo bar foo");
        let results = find(&doc, "foo");
        assert_eq!(results.matches.len(), 2);
        let caret = DocPos {
            block: results.matches[0].block,
            path: results.matches[0].path.clone(),
            offset: results.matches[0].range.end,
        };
        assert_eq!(next_match_after(&doc, &results.matches, &caret), Some(1));
        assert_eq!(next_match_after(&doc, &[], &caret), None);
    }
}
