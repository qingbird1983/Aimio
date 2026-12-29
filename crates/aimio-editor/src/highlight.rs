//! 编辑器语法着色缓存：复用 `preview::highlight` 的 Markdown 词法（含围栏嵌套语言），
//! 按逻辑行缓存 token 与行首状态；文本变更后只重算头尾之间受影响的行，状态收敛才复用尾部。

use crate::model::LineIndex;
use aimio_markdown::render::highlight::{self, LineState, Token};

/// 超过该字节数文档关闭语法着色（仍可编辑/滚动）；W4 基准校准。
pub const HIGHLIGHT_LIMIT: usize = 512 * 1024;

fn line_hash(line: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &byte in line.as_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[derive(Default)]
pub struct Highlights {
    rev: u64,
    synced: bool,
    disabled: bool,
    /// 当前词法语言（`resolve_fence` 接受的名称/扩展名；空 = markdown）。
    language: String,
    tokens: Vec<Vec<Token>>,
    /// 每逻辑行行首词法状态（长度 = 行数）。
    states: Vec<LineState>,
    hashes: Vec<u64>,
    end_state: LineState,
}

impl Highlights {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    #[cfg(test)]
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn line_tokens(&self, line: usize) -> &[Token] {
        if self.disabled {
            return &[];
        }
        self.tokens.get(line).map(Vec::as_slice).unwrap_or(&[])
    }

    /// 按 `language`（语言名或扩展名；未知语言按纯文本）同步词法缓存。
    pub fn sync_for(&mut self, text: &str, index: &LineIndex, rev: u64, language: &str) {
        if self.synced && self.rev == rev && self.language == language {
            return;
        }
        let mut old = std::mem::take(self);
        if old.language != language {
            // 语言变了：不同词法下的逐行 token 不可复用，整份重算。
            old = Highlights::default();
        }
        old.language = language.to_owned();
        let n = index.count();
        let mut next = Highlights {
            rev,
            synced: true,
            language: language.to_owned(),
            ..Self::default()
        };
        if text.len() > HIGHLIGHT_LIMIT {
            next.disabled = true;
            *self = next;
            return;
        }
        let new_hashes: Vec<u64> = (0..n)
            .map(|line| line_hash(&text[index.line_range(line)]))
            .collect();
        let old_n = if old.disabled { 0 } else { old.tokens.len() };
        let shared = n.min(old_n);
        let mut head = 0;
        while head < shared && new_hashes[head] == old.hashes[head] {
            head += 1;
        }
        let mut tail = 0;
        while tail + head < shared && new_hashes[n - 1 - tail] == old.hashes[old_n - 1 - tail] {
            tail += 1;
        }
        let lang = highlight::resolve_fence(&old.language);
        let mut tokens = Vec::with_capacity(n);
        let mut states = Vec::with_capacity(n);
        let mut old_tokens = old.tokens;
        let mut old_states = old.states;
        tokens.extend(old_tokens.drain(..head.min(old_tokens.len())));
        states.extend(old_states.drain(..head.min(old_states.len())));
        let mut state = if head < old_n {
            old_states.first().copied().unwrap_or_default()
        } else {
            old.end_state
        };
        let middle_end = n - tail;
        for line_no in head..middle_end {
            states.push(state);
            let line = &text[index.line_range(line_no)];
            let (next_state, line_tokens) = highlight::highlight_line(lang, line, state);
            tokens.push(line_tokens);
            state = next_state;
        }
        let end_state;
        if tail > 0 {
            let offset = old_states.len() - tail;
            if old_states.get(offset) == Some(&state) {
                tokens.extend(old_tokens.drain(offset..));
                states.extend(old_states.drain(offset..));
                end_state = old.end_state;
            } else {
                for line_no in middle_end..n {
                    states.push(state);
                    let line = &text[index.line_range(line_no)];
                    let (next_state, line_tokens) = highlight::highlight_line(lang, line, state);
                    tokens.push(line_tokens);
                    state = next_state;
                }
                end_state = state;
            }
        } else {
            end_state = state;
        }
        next.tokens = tokens;
        next.states = states;
        next.hashes = new_hashes;
        next.end_state = end_state;
        *self = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_markdown::render::highlight::highlight_source;

    fn full(text: &str) -> Vec<Vec<Token>> {
        highlight_source(highlight::resolve_fence("markdown"), text)
    }

    fn assert_matches(text: &str, cache: &Highlights) {
        let expected = full(text);
        let index = LineIndex::new(text);
        assert_eq!(index.count(), expected.len());
        for (line, want) in expected.iter().enumerate() {
            let got = cache.line_tokens(line);
            assert_eq!(got, want.as_slice(), "line {line} of {text:?}");
        }
    }

    #[test]
    fn sync_matches_batch_highlight_and_cache_hits() {
        let text =
            "# Title\n\nSome **bold** and `code`.\n\n```rust\nfn main() { let x = 1; }\n```\n";
        let index = LineIndex::new(text);
        let mut cache = Highlights::default();
        cache.sync_for(text, &index, 1, "markdown");
        assert_matches(text, &cache);
        // 同 rev 不再算（结果一致）
        cache.sync_for(text, &index, 1, "markdown");
        assert_matches(text, &cache);
    }

    #[test]
    fn editing_middle_line_recomputes_and_keeps_other_lines() {
        let mut text = "# A\nintro\n\n```rust\nfn a() {}\n```\n\nend\n".to_owned();
        let mut cache = Highlights::default();
        cache.sync_for(&text, &LineIndex::new(&text), 1, "markdown");
        text = text.replace("intro", "intro **changed**");
        cache.sync_for(&text, &LineIndex::new(&text), 2, "markdown");
        assert_matches(&text, &cache);
    }

    #[test]
    fn opening_a_fence_rehighlights_following_lines() {
        let mut text = "para one\npara two\npara three\n".to_owned();
        let mut cache = Highlights::default();
        cache.sync_for(&text, &LineIndex::new(&text), 1, "markdown");
        text = text.replace("para one", "```rust\nfn x() {}\n```");
        // 行数变了：原 3 行 → 5 行
        cache.sync_for(&text, &LineIndex::new(&text), 2, "markdown");
        assert_matches(&text, &cache);

        let text = "para one\npara two\n".to_owned();
        cache.sync_for(&text, &LineIndex::new(&text), 3, "markdown");
        assert_matches(&text, &cache);
    }

    #[test]
    fn deleting_a_line_and_appending_reuse_tail() {
        let mut text = "plain\n# head\nbody text\n".to_owned();
        let mut cache = Highlights::default();
        cache.sync_for(&text, &LineIndex::new(&text), 1, "markdown");
        text = text.replace("plain\n", "");
        cache.sync_for(&text, &LineIndex::new(&text), 2, "markdown");
        assert_matches(&text, &cache);

        text.push_str("more body\n");
        cache.sync_for(&text, &LineIndex::new(&text), 3, "markdown");
        assert_matches(&text, &cache);
    }

    #[test]
    fn oversized_document_disables_highlighting_until_it_shrinks() {
        let big = "a".repeat(HIGHLIGHT_LIMIT + 1);
        let index = LineIndex::new(&big);
        let mut cache = Highlights::default();
        cache.sync_for(&big, &index, 1, "markdown");
        assert!(cache.is_disabled());
        assert!(cache.line_tokens(0).is_empty());

        let small = "# ok";
        cache.sync_for(small, &LineIndex::new(small), 2, "markdown");
        assert!(!cache.is_disabled());
        assert_matches(small, &cache);
    }

    #[test]
    fn empty_text_has_one_empty_line() {
        let mut cache = Highlights::default();
        cache.sync_for("", &LineIndex::new(""), 1, "markdown");
        assert!(cache.line_tokens(0).is_empty());
        assert_matches("", &cache);
    }

    #[test]
    fn sync_for_switches_language_and_drops_previous_tokens() {
        let text = "fn main() { let x = 1; } // rust\n";
        let index = LineIndex::new(text);
        let mut cache = Highlights::default();
        cache.sync_for(text, &index, 1, "rs");
        let rust = highlight_source(highlight::resolve_fence("rust"), text);
        assert_eq!(cache.line_tokens(0), rust[0].as_slice());
        // 同一文本换成未知语言：旧 token 不能残留（整份按纯文本重算）。
        cache.sync_for(text, &index, 2, "unknown-ext");
        let plain = highlight_source(highlight::resolve_fence("unknown-ext"), text);
        assert_eq!(cache.line_tokens(0), plain[0].as_slice());
        assert_ne!(cache.line_tokens(0), rust[0].as_slice());
    }
}
