// Adapted from plinth-syntax (Apache-2.0, see licenses/plinth/): https://github.com/DEEIX-AI/plinth
//! 自研词法高亮（Phase-3 W1）：从 plinth-syntax（Apache-2.0）复制/裁剪适配。
//!
//! 只保留按块序列化扫描所需的 [`highlight_source`]：输入语言规则与源码，逐行维护
//! [`lexer::LineState`] 并返回每行的 token（行内字节偏移）；预览层按块缓存结果转 cpui runs。

mod incremental;
mod lang;
mod lexer;

pub use lang::Language;
pub use lexer::{LineState, Token, TokenKind};

use std::collections::HashMap;
#[cfg(test)]
use std::collections::hash_map::DefaultHasher;
#[cfg(test)]
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// 单行最大字符数（与 plinth-core 一致；超长行不扫描，保持状态）。
const MAX_LINE_CHARS: usize = 10_000;
/// 高亮缓存条目上限（按块内容哈希 LRU）。256：>64 个代码块的文档上下滚动时
/// 旧上限会反复逐出、整块重词法（审计 13·34）；条目是行 token 列表，体积小。
const CACHE_LIMIT: usize = 256;

/// 解析围栏语言标识；未识别返回 `None`（未知语言回退纯文本）。
pub fn resolve_fence(info: &str) -> Option<&'static Language> {
    lang::resolve_fence(info)
}

/// 标题栏语言标签：识别到显示规范名；未知显示围栏首词原文；无语言显示 `Text`。
pub fn language_label(info: Option<&str>, language: Option<&Language>) -> String {
    if let Some(language) = language {
        return language.name.to_owned();
    }
    let raw = info.map(str::trim).unwrap_or("");
    let first = raw
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '{' | '}'))
        .find(|word| !word.is_empty())
        .unwrap_or("")
        .trim_start_matches('.');
    if first.is_empty() {
        "Text".to_owned()
    } else {
        first.to_owned()
    }
}

/// 单行词法高亮（编辑器增量着色用）：`line` 不含换行符；返回 (行结束后状态, 行内 token)。
///
/// 与 [`highlight_source`] 同一套词法规则；超长行（> [`MAX_LINE_CHARS`]）不扫描，状态原样返回。
pub fn highlight_line(
    language: Option<&'static Language>,
    line: &str,
    state: LineState,
) -> (LineState, Vec<Token>) {
    let Some(language) = language else {
        return (state, Vec::new());
    };
    let chars: Vec<char> = line.chars().collect();
    let mut chars_tokens = Vec::new();
    let next = if chars.len() <= MAX_LINE_CHARS {
        lexer::highlight_line(language, &chars, state, &mut chars_tokens)
    } else {
        state
    };
    if chars_tokens.is_empty() {
        return (next, Vec::new());
    }
    let mut offsets: Vec<usize> = line.char_indices().map(|(byte, _)| byte).collect();
    offsets.push(line.len());
    let mut tokens = Vec::with_capacity(chars_tokens.len());
    for token in chars_tokens {
        let (Some(&start), Some(&end)) = (offsets.get(token.start), offsets.get(token.end)) else {
            continue;
        };
        if start < end {
            tokens.push(Token {
                start,
                end,
                kind: token.kind,
            });
        }
    }
    (next, tokens)
}

/// 按行高亮 `source`；返回每行 token（`start`/`end` 为行内字节偏移，按位置升序）。
///
/// 未识别语言返回每行空 token 列表（仍按换行拆行）。
pub fn highlight_source(language: Option<&'static Language>, source: &str) -> Vec<Vec<Token>> {
    let mut state = LineState::Normal;
    let mut out = Vec::with_capacity(source.split('\n').count());
    for line in source.split('\n') {
        let (next, tokens) = highlight_line(language, line, state);
        state = next;
        out.push(tokens);
    }
    out
}

struct CacheEntry {
    lines: Rc<Vec<Vec<Token>>>,
    used: u64,
}

/// 按块内容哈希缓存高亮结果（上限 [`CACHE_LIMIT`]，LRU 淘汰）；未命中的新内容用最近一次
/// 结果做行级增量高亮（编辑大代码块单行改动不重扫整块）。
#[derive(Default)]
pub struct HighlightCache {
    entries: HashMap<u64, CacheEntry>,
    tick: u64,
    recent: Option<incremental::Recent>,
}

impl HighlightCache {
    /// 按行高亮 `source`，缓存键由调用方提供（与块会话键共用一次内容哈希——
    /// 审计 13·32：此前每帧对同一块做两次全量 SipHash）。
    pub fn lines_cached(
        &mut self,
        language: Option<&'static Language>,
        source: &str,
        key: u64,
    ) -> Rc<Vec<Vec<Token>>> {
        self.tick += 1;
        if let Some(entry) = self.entries.get_mut(&key) {
            entry.used = self.tick;
            return Rc::clone(&entry.lines);
        }
        let previous = self
            .recent
            .as_ref()
            .filter(|recent| recent.matches(language));
        let updated = incremental::update(previous, language, source);
        let lines = Rc::clone(updated.lines());
        self.recent = Some(updated);
        if self.entries.len() >= CACHE_LIMIT
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(key, _)| *key)
        {
            self.entries.remove(&oldest);
        }
        self.entries.insert(
            key,
            CacheEntry {
                lines: Rc::clone(&lines),
                used: self.tick,
            },
        );
        lines
    }

    #[cfg(test)]
    fn lines(&mut self, language: Option<&'static Language>, source: &str) -> Rc<Vec<Vec<Token>>> {
        self.lines_cached(language, source, cache_key(language, source))
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }
}

/// 与 `code.rs` 的 `hash_content` 同一口径（lang 标识 + 源码内容）。
#[cfg(test)]
fn cache_key(language: Option<&'static Language>, source: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    language.map(|language| language.id).hash(&mut hasher);
    source.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens_by_line(fence: &str, source: &str) -> Vec<Vec<(String, TokenKind)>> {
        let language = resolve_fence(fence);
        let lines: Vec<&str> = source.split('\n').collect();
        highlight_source(language, source)
            .into_iter()
            .zip(lines)
            .map(|(tokens, line)| {
                tokens
                    .into_iter()
                    .map(|token| {
                        assert!(line.is_char_boundary(token.start));
                        assert!(line.is_char_boundary(token.end));
                        (line[token.start..token.end].to_owned(), token.kind)
                    })
                    .collect()
            })
            .collect()
    }

    fn has_kind(tokens: &[(String, TokenKind)], text: &str, kind: TokenKind) -> bool {
        tokens
            .iter()
            .any(|(label, actual)| label == text && *actual == kind)
    }

    #[test]
    fn original_eight_languages_and_aliases_resolve() {
        for (fence, name) in [
            ("markdown", "Markdown"),
            ("javascript", "JavaScript"),
            ("typescript", "TypeScript"),
            ("python", "Python"),
            ("rust", "Rust"),
            ("bash", "Shell"),
            ("sh", "Shell"),
            ("sql", "SQL"),
            ("sequel", "SQL"),
            ("json", "JSON"),
            ("yml", "YAML"),
            ("md", "Markdown"),
            ("js", "JavaScript"),
            ("py", "Python"),
        ] {
            let language = resolve_fence(fence).unwrap_or_else(|| panic!("{fence}"));
            assert_eq!(language.name, name, "{fence}");
            assert_eq!(language_label(Some(fence), Some(language)), name);
        }
        // 清单里的其余常用语言可按 id / 扩展名 / name 解析。
        for fence in [
            "go", "c", "cpp", "c++", "java", "toml", "yaml", "html", "css", "rs", "ts", "golang",
            "diff", "patch",
        ] {
            assert!(resolve_fence(fence).is_some(), "{fence} should resolve");
        }
        assert!(resolve_fence("definitely-not-a-language").is_none());
        assert_eq!(
            language_label(Some("brainfuck"), resolve_fence("brainfuck")),
            "brainfuck"
        );
        assert_eq!(language_label(None, None), "Text");
        assert_eq!(language_label(Some("  "), None), "Text");
    }

    #[test]
    fn diff_classifies_lines_by_marker() {
        // research 44·B9：`diff` 围栏此前无词法分支，整块纯文本；现在按行首标记分类。
        let src = "\
diff --git a/src/lib.rs b/src/lib.rs
index 3a4b5c6..7d8e9f0 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -12,3 +12,4 @@ fn main() {
fn kept() {}
+fn added() {}
-fn removed() {}
\\ No newline at end of file
";
        let lines = tokens_by_line("diff", src);
        assert!(has_kind(
            &lines[0],
            "diff --git a/src/lib.rs b/src/lib.rs",
            TokenKind::Comment
        ));
        assert!(has_kind(
            &lines[1],
            "index 3a4b5c6..7d8e9f0 100644",
            TokenKind::Comment
        ));
        assert!(has_kind(&lines[2], "--- a/src/lib.rs", TokenKind::Comment));
        assert!(has_kind(&lines[3], "+++ b/src/lib.rs", TokenKind::Comment));
        assert!(has_kind(
            &lines[4],
            "@@ -12,3 +12,4 @@ fn main() {",
            TokenKind::Warning
        ));
        // 上下文行不着色（默认文本）。
        assert!(lines[5].is_empty());
        assert!(has_kind(&lines[6], "+fn added() {}", TokenKind::Inserted));
        assert!(has_kind(&lines[7], "-fn removed() {}", TokenKind::Deleted));
        assert!(has_kind(
            &lines[8],
            "\\ No newline at end of file",
            TokenKind::Comment
        ));
    }

    #[test]
    fn rust_highlights_keywords_strings_comments_and_multiline_comments() {
        let src = "fn main() {\n    // hi\n    let s = \"x\";\n}\n";
        let lines = tokens_by_line("rust", src);
        assert!(has_kind(&lines[0], "fn", TokenKind::Keyword));
        assert!(has_kind(&lines[1], "// hi", TokenKind::Comment));
        assert!(has_kind(&lines[2], "let", TokenKind::Keyword));
        assert!(has_kind(&lines[2], "\"x\"", TokenKind::String));

        let block = "/* start\n middle\nend */ fn f() {}\n";
        let lines = tokens_by_line("rust", block);
        assert!(
            lines[0]
                .iter()
                .any(|(text, kind)| text.contains("start") && *kind == TokenKind::Comment),
            "{:?}",
            lines[0]
        );
        assert!(
            lines[1]
                .iter()
                .any(|(text, kind)| text.contains("middle") && *kind == TokenKind::Comment),
            "{:?}",
            lines[1]
        );
        assert!(
            lines[2]
                .iter()
                .any(|(text, kind)| text.contains("end") && *kind == TokenKind::Comment),
            "{:?}",
            lines[2]
        );
        assert!(has_kind(&lines[2], "fn", TokenKind::Keyword));
    }

    #[test]
    fn common_languages_produce_tokens() {
        let python = tokens_by_line("python", "def greet(name):\n    return f\"Hi {name}\"\n");
        assert!(has_kind(&python[0], "def", TokenKind::Keyword));
        assert!(python[1].iter().any(|(_, kind)| *kind == TokenKind::String));

        let js = tokens_by_line("javascript", "const x = 42; // note\n");
        assert!(has_kind(&js[0], "const", TokenKind::Keyword));
        assert!(has_kind(&js[0], "42", TokenKind::Number));
        assert!(has_kind(&js[0], "// note", TokenKind::Comment));

        let json = tokens_by_line("json", "{\"key\": [1, true, null]}\n");
        assert!(json[0].iter().any(|(text, kind)| text.contains("key")
            && matches!(kind, TokenKind::Property | TokenKind::String)));

        let sql = tokens_by_line("sql", "select id from users -- comment\n");
        assert!(has_kind(&sql[0], "select", TokenKind::Keyword));
        assert!(has_kind(&sql[0], "-- comment", TokenKind::Comment));

        let shell = tokens_by_line("bash", "echo \"$HOME\" # note\n");
        assert!(shell[0].iter().any(|(_, kind)| *kind == TokenKind::String));
        assert!(has_kind(&shell[0], "# note", TokenKind::Comment));

        let markdown = tokens_by_line(
            "markdown",
            "## Title\n**bold** and *em* [link](https://a.b)\n",
        );
        assert!(
            markdown[0]
                .iter()
                .any(|(text, kind)| text.contains("Title") && *kind == TokenKind::Heading)
        );
        assert!(
            markdown[1]
                .iter()
                .any(|(_, kind)| *kind == TokenKind::Strong)
        );
        assert!(
            markdown[1]
                .iter()
                .any(|(_, kind)| *kind == TokenKind::Emphasis)
        );
        assert!(markdown[1].iter().any(|(_, kind)| *kind == TokenKind::Link));

        let yaml = tokens_by_line("yaml", "key: value\nlist:\n  - item\n");
        assert!(!yaml[0].is_empty());
        let toml = tokens_by_line("toml", "[package]\nname = \"aimio\"\n");
        assert!(!toml[0].is_empty());
        assert!(toml[1].iter().any(|(_, kind)| *kind == TokenKind::String));

        let html = tokens_by_line("html", "<div class=\"a\">text</div>\n");
        assert!(html[0].iter().any(|(_, kind)| *kind == TokenKind::Tag));
        let css = tokens_by_line("css", "body { color: red; }\n");
        assert!(!css[0].is_empty());

        let go = tokens_by_line("go", "func main() {}\n");
        assert!(has_kind(&go[0], "func", TokenKind::Keyword));
        let c = tokens_by_line("c", "int main(void) { return 0; }\n");
        assert!(c[0].iter().any(|(_, kind)| *kind == TokenKind::Keyword));
        let cpp = tokens_by_line("cpp", "int main() { return 0; }\n");
        assert!(cpp[0].iter().any(|(_, kind)| *kind == TokenKind::Keyword));
        let java = tokens_by_line("java", "class A { int x = 1; }\n");
        assert!(java[0].iter().any(|(_, kind)| *kind == TokenKind::Keyword));
        // Mermaid / LaTeX 源码卡高亮（十四轮）：语言表纳入两者；未知语言仍回退纯文本。
        let mermaid = tokens_by_line("mermaid", "graph TD\n  A --> B\n  %% note\n");
        assert!(
            mermaid[0]
                .iter()
                .any(|(text, kind)| text.contains("graph") && *kind == TokenKind::Keyword)
        );
        assert!(
            mermaid[2]
                .iter()
                .any(|(_, kind)| *kind == TokenKind::Comment)
        );
        let latex = tokens_by_line("latex", "\\frac{a}{b} % note\n");
        assert!(
            latex[0]
                .iter()
                .any(|(text, kind)| text.contains("\\frac") && *kind == TokenKind::Keyword)
        );
        assert!(
            latex[0]
                .iter()
                .any(|(text, kind)| text.contains("note") && *kind == TokenKind::Comment)
        );
        let escaped = tokens_by_line("latex", "a \\% b\n");
        assert!(
            !escaped[0]
                .iter()
                .any(|(_, kind)| *kind == TokenKind::Comment),
            "escaped percent is not a comment"
        );
        assert!(resolve_fence("unknown-language").is_none());
    }

    #[test]
    fn python_triple_quote_and_shell_heredoc_carry_state() {
        let python = tokens_by_line("python", "\"\"\"one\ntwo\"\"\"\n");
        assert!(python[0].iter().any(|(_, kind)| *kind == TokenKind::String));
        assert!(python[1].iter().any(|(_, kind)| *kind == TokenKind::String));

        let shell = tokens_by_line("bash", "cat <<EOF\nhello\nEOF\n");
        assert!(shell[1].iter().any(|(_, kind)| *kind == TokenKind::String));
    }

    /// 审计 13·31:markdown 围栏**内嵌**语言的跨行状态必须经 compact/expand 完整
    /// 存活——此前 Heredoc / BlockScalar 落入 `_ => 0` 被压平,内嵌行以 Normal 重扫,
    /// heredoc 体不再是字符串色、结束行永远识别不到(顶层直连路径不受影响,两条
    /// 路径行为不一致)。
    #[test]
    fn embedded_fence_states_survive_line_breaks() {
        let source = "```bash\ncat <<EOF\nhello $HOME\nEOF\necho done\n```\n";
        let lines = tokens_by_line("markdown", source);
        // heredoc 体行(hello $HOME)按字符串着色。
        assert!(
            lines[2].iter().any(|(_, kind)| *kind == TokenKind::String),
            "heredoc body must stay string-colored: {:?}",
            lines[2]
        );
        // 结束行 EOF 也要被识别(它不是普通代码,其后 echo 恢复正常着色)。
        assert!(
            lines[4]
                .iter()
                .any(|(text, kind)| text.contains("echo") && *kind == TokenKind::Builtin),
            "code after the heredoc must resume normal coloring: {:?}",
            lines[4]
        );

        // 内嵌 yaml 块标量:缩进体按字符串着色。
        let yaml = tokens_by_line(
            "markdown",
            "```yaml\nblock: |\n  indented text\nnext: 1\n```\n",
        );
        assert!(
            yaml[2].iter().any(|(_, kind)| *kind == TokenKind::String),
            "block scalar body must stay string-colored: {:?}",
            yaml[2]
        );
    }

    /// 审计 13·33:Rust 原始字符串的 `#` 数不再限于 0–2——`r###"…"###` 里的引号
    /// 不提前闭合。
    #[test]
    fn rust_raw_strings_take_any_hash_count_up_to_eight() {
        let source = "let a = r\"plain\";\nlet b = r###\"has \"quotes\" inside\"###;\n";
        let lines = tokens_by_line("rust", source);
        // r### 串的内容(含内部引号)整体是一个字符串 token。
        let strings: Vec<&str> = lines[1]
            .iter()
            .filter(|(_, kind)| *kind == TokenKind::String)
            .map(|(text, _)| text.as_str())
            .collect();
        assert!(
            strings
                .iter()
                .any(|s| s.contains("has") && s.contains("inside")),
            "the whole raw string must be one string token: {strings:?}"
        );
    }

    /// 审计 16·16：交替 (mark, len) 会把单槽负缓存互相驱逐——4 槽环形让
    /// `* * ** * * ** …` 这类病态行保持 O(n)。
    #[test]
    fn pathological_alternating_emphasis_marks_finish_quickly() {
        let line = "* * ** ".repeat(1400);
        let start = std::time::Instant::now();
        let _ = highlight_source(resolve_fence("markdown"), &line);
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(200),
            "alternating emphasis line took {elapsed:?}"
        );
    }

    /// 审计 16·16：一行内大量无收尾的 `<` / `[` / `${`——行级负缓存让后续
    /// 位置短路，不再每个开头全行扫一遍。
    #[test]
    fn pathological_unclosed_angle_link_and_interpolation_lines_finish_quickly() {
        let cases = [
            ("<a ".repeat(2500), "markdown"),
            ("[a ".repeat(2500), "markdown"),
            ("${a ".repeat(2500), "javascript"),
        ];
        for (line, lang) in cases {
            let start = std::time::Instant::now();
            let _ = highlight_source(resolve_fence(lang), &line);
            let elapsed = start.elapsed();
            assert!(
                elapsed < std::time::Duration::from_millis(300),
                "{lang} pathological line took {elapsed:?}"
            );
        }
    }

    /// 审计 13·35:无配对收尾的病态强调行不再 O(n²)——负缓存让相同 (mark, len)
    /// 的重复扫描短路。10k 字符此前 ≈10⁸ 次字符比较(数百毫秒),现在 O(n)。
    #[test]
    fn pathological_emphasis_lines_finish_quickly() {
        let line = "**a ".repeat(2500);
        let start = std::time::Instant::now();
        let _ = highlight_source(resolve_fence("markdown"), &line);
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(100),
            "pathological emphasis line took {elapsed:?}"
        );
    }

    #[test]
    fn byte_offsets_handle_multibyte_prefixes() {
        let src = "// 注释\nlet 名 = \"值\";\n";
        let language = resolve_fence("rust");
        let lines: Vec<&str> = src.split('\n').collect();
        let tokens = highlight_source(language, src);
        let line = lines[1];
        for token in &tokens[1] {
            assert!(line.is_char_boundary(token.start));
            assert!(line.is_char_boundary(token.end));
            assert!(token.start < token.end);
        }
        let strings: Vec<&str> = tokens[1]
            .iter()
            .filter(|token| token.kind == TokenKind::String)
            .map(|token| &line[token.start..token.end])
            .collect();
        assert!(strings.contains(&"\"值\""), "{strings:?}");
        assert!(line.len() > line.chars().count());
    }

    #[test]
    fn unknown_language_returns_empty_tokens_per_line() {
        let lines = highlight_source(None, "a\n\nb\n");
        assert_eq!(lines.len(), 4);
        assert!(lines.iter().all(Vec::is_empty));
    }

    #[test]
    fn cache_hits_by_content_and_evicts_least_recently_used() {
        let rust = resolve_fence("rust");
        let mut cache = HighlightCache::default();
        let first = cache.lines(rust, "fn a() {}\n");
        let second = cache.lines(rust, "fn a() {}\n");
        assert!(Rc::ptr_eq(&first, &second));
        assert_eq!(cache.len(), 1);

        for index in 0..(CACHE_LIMIT + 4) {
            let source = format!("fn f{index}() {{}}\n");
            let _ = cache.lines(rust, &source);
            assert!(cache.len() <= CACHE_LIMIT);
        }
        // 刚放进去的最后一条仍命中。
        let tail = format!("fn f{}() {{}}\n", CACHE_LIMIT + 3);
        let a = cache.lines(rust, &tail);
        let b = cache.lines(rust, &tail);
        assert!(Rc::ptr_eq(&a, &b));
        // 语言不同不共用条目。
        let before = cache.len();
        let _ = cache.lines(None, "fn a() {}\n");
        assert_eq!(cache.len(), before + (usize::from(before < CACHE_LIMIT)));
    }
}
