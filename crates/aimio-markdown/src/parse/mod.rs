//! Markdown → AST（块 / 行内 / 样式段）+ 原文偏移对照。
//!
//! 依赖边界（standards/01 §2）：只依赖 Markdown 解析库；零 UI、零网络、零框架依赖。
//!
//! 解析范围：CommonMark + GFM（表格 / 任务列表 / 删除线 / 脚注 / 字面自动链接）
//! 加 YAML frontmatter（文首元数据块），与 gpui-kit 的 `TextView` 渲染同源
//! （同一解析库、同一 `ParseOptions::gfm()`）。
//!
//! ```
//! use aimio_markdown::parse::{Document, NodeKind};
//!
//! let doc = Document::parse("# 标题\n\n正文").unwrap();
//! assert_eq!(doc.blocks().len(), 2);
//! assert!(matches!(doc.blocks()[0].kind(), NodeKind::Heading { depth: 1 }));
//! // 节点 → 原文偏移
//! assert_eq!(doc.slice(&doc.blocks()[0]), "# 标题");
//! ```

mod node;
mod outline;
mod references;

use std::any::Any;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};

use markdown::ParseOptions;

pub use node::{Align, Node, NodeKind};
pub use outline::{Heading, outline};
pub use references::LinkDefinition;

/// 首屏分块解析的安全前缀长度（≤ `max_bytes`，落在完整行尾）。
///
/// 优先取受保护结构（frontmatter / 围栏代码 / 块级公式）之外的最后一个**空行结束处**；
/// 没有空行时退回最后一个安全行尾。不会切开多字节字符、frontmatter、围栏代码或块级公式。
/// 返回 `0` 表示在预算内找不到安全切分点（调用方应退回整篇解析）。
pub fn safe_prefix_len(source: &str, max_bytes: usize) -> usize {
    if max_bytes == 0 {
        return 0;
    }
    if source.len() <= max_bytes {
        return source.len();
    }
    let mut offset = 0usize;
    let mut last_safe = 0usize;
    let mut last_blank = 0usize;
    let mut in_frontmatter = false;
    let mut fence: Option<(u8, usize)> = None;
    let mut in_math = false;
    for line in source.split_inclusive('\n') {
        let end = offset + line.len();
        if end > max_bytes {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        let body = trimmed.trim_start_matches(' ');
        let indent = trimmed.len() - body.len();
        // frontmatter：仅文首第一行为 `---` 时进入，直到闭合行。
        if offset == 0 && trimmed.trim() == "---" {
            in_frontmatter = true;
        } else if in_frontmatter && (trimmed.trim() == "---" || trimmed.trim() == "...") {
            in_frontmatter = false;
            last_safe = end;
        }
        if !in_frontmatter {
            if let Some((ch, count)) = fence {
                // 闭合围栏：同字符、数量不少于开启、其余为空白。
                let is_close = indent <= 3
                    && body.starts_with(&(ch as char).to_string().repeat(count))
                    && body.trim_start_matches(ch as char).trim().is_empty();
                if is_close {
                    fence = None;
                    last_safe = end;
                }
            } else if in_math {
                if trimmed.contains("$$") {
                    in_math = false;
                    last_safe = end;
                }
            } else if indent <= 3
                && let Some((ch, count)) = fence_open(body)
            {
                // 开启围栏：` ``` ` / `~~~`（至少 3 个），行尾信息串允许；闭合交给后续行。
                fence = Some((ch, count));
            } else if indent <= 3 && body.starts_with("$$") {
                let rest = &body[2..];
                if rest.contains("$$") {
                    last_safe = end;
                } else {
                    in_math = true;
                }
            } else {
                last_safe = end;
                if trimmed.trim().is_empty() {
                    last_blank = end;
                }
            }
        }
        offset = end;
    }
    if last_blank > 0 {
        last_blank
    } else {
        last_safe
    }
}

/// 缩略图首页截取长度：按行/块边界累计预计排版行数，达到 `target_rows` 即停。
///
/// 不会切开 frontmatter、围栏代码或块级公式（进入这些受保护结构后等到闭合行再停）；
/// 返回的字节下标一定落在完整行尾。用于缩略缓存只保留填满缩略视口所需的首页内容。
pub fn preview_prefix_len(source: &str, target_rows: usize) -> usize {
    if target_rows == 0 || source.is_empty() {
        return 0;
    }
    let mut rows = 0usize;
    let mut offset = 0usize;
    let mut in_frontmatter = false;
    let mut fence: Option<(u8, usize)> = None;
    let mut in_math = false;
    for line in source.split_inclusive('\n') {
        let end = offset + line.len();
        let trimmed = line.trim_end_matches(['\r', '\n']);
        let body = trimmed.trim_start_matches(' ');
        let indent = trimmed.len() - body.len();
        let mut cost = 1usize;
        if offset == 0 && trimmed.trim() == "---" {
            in_frontmatter = true;
        } else if in_frontmatter {
            if trimmed.trim() == "---" || trimmed.trim() == "..." {
                in_frontmatter = false;
            }
        } else if let Some((ch, count)) = fence {
            let is_close = indent <= 3
                && body.starts_with(&(ch as char).to_string().repeat(count))
                && body.trim_start_matches(ch as char).trim().is_empty();
            if is_close {
                fence = None;
            }
        } else if in_math {
            if trimmed.contains("$$") {
                in_math = false;
            }
        } else if indent <= 3
            && let Some((ch, count)) = fence_open(body)
        {
            fence = Some((ch, count));
        } else if indent <= 3 && body.starts_with("$$") {
            let rest = &body[2..];
            if rest.contains("$$") {
                cost = 1;
            } else {
                in_math = true;
            }
        } else if trimmed.trim().is_empty() {
            cost = 1;
        } else {
            // 估算视觉行数：宽字符按两列计，80 列折一行（缩略显示比例与正文行宽同比缩放，
            // 行宽大致保持同口径；仅用于决定读到哪里停，不参与排版）。
            let chars = trimmed.chars().count();
            let wide = trimmed.chars().filter(|c| !c.is_ascii()).count();
            let width = chars.saturating_add(wide).max(1);
            cost = width.div_ceil(80).max(1);
            if body.starts_with('#') {
                cost = cost.max(2);
            }
        }
        rows = rows.saturating_add(cost);
        offset = end;
        if rows >= target_rows && !in_frontmatter && fence.is_none() && !in_math {
            return end;
        }
    }
    source.len()
}

fn fence_open(body: &str) -> Option<(u8, usize)> {
    let ch = body.as_bytes().first().copied()?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let count = body.bytes().take_while(|&b| b == ch).count();
    (count >= 3).then_some((ch, count))
}

/// 解析失败。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// 解析库报告的错误。
    Syntax(String),
    /// 解析库在输入上 panic（markdown 1.0.0 已知问题 wooorm/markdown-rs#275）。
    Panic(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Syntax(message) => write!(f, "markdown syntax error: {message}"),
            ParseError::Panic(message) => write!(f, "markdown parser panicked: {message}"),
        }
    }
}

impl std::error::Error for ParseError {}

/// 解析后的文档：原文 + AST。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    source: String,
    root: Node,
    /// 引用式链接/图片定义索引（解析落地时一次构建）：渲染每个引用式链接/图片
    /// 都要查定义，全树递归搜索会把每次查找变成 O(文档节点数)——索引化后 O(1)
    /// （审计 13·21）。
    definitions: std::collections::HashMap<String, crate::parse::references::LinkDefinition>,
}

impl Document {
    /// 解析 Markdown 原文。
    ///
    /// 解析库的 panic 被拦在此处并转成 [`ParseError::Panic`]——文档来自外部，不该让进程崩掉。
    pub fn parse(source: &str) -> Result<Self, ParseError> {
        let mut options = ParseOptions::gfm();
        // 文首 `---` 元数据块：翻译单元据此原样保留（见 aimio-translate 的 unit.rs）。
        options.constructs.frontmatter = true;
        // 公式：块级 `$$...$$` 与行内 `$...$`（解析进 Math / InlineMath，排版在 preview::math）。
        options.constructs.math_flow = true;
        options.constructs.math_text = true;
        let parsed = catch_unwind(AssertUnwindSafe(|| markdown::to_mdast(source, &options)));
        let root = match parsed {
            Ok(Ok(root)) => root,
            Ok(Err(message)) => return Err(ParseError::Syntax(message.to_string())),
            Err(payload) => return Err(ParseError::Panic(panic_message(payload.as_ref()))),
        };
        let whole = 0..source.len();
        let mut root = Node::from_mdast(root, &whole, source, 0);
        root.split_highlights(source);
        let definitions = crate::parse::references::collect_definitions(&root);
        Ok(Document {
            source: source.to_owned(),
            root,
            definitions,
        })
    }

    /// 原文。
    pub fn source(&self) -> &str {
        &self.source
    }

    /// AST 根节点。
    pub fn root(&self) -> &Node {
        &self.root
    }

    /// 顶层块（根节点的直接子节点）——译文映射的切分单位。
    pub fn blocks(&self) -> &[Node] {
        self.root.children()
    }

    /// 节点对应的原文切片。
    pub fn slice(&self, node: &Node) -> &str {
        self.source.get(node.range()).unwrap_or_default()
    }
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|message| (*message).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_panic_becomes_error() {
        // markdown 1.0.0 在此输入上 panic（wooorm/markdown-rs#275）。
        let error = Document::parse("a\n===\n---\nb\n===").unwrap_err();
        assert!(matches!(error, ParseError::Panic(_)), "{error}");
    }

    #[test]
    fn ranges_stay_inside_source() {
        let source = "# 标题\n\n段落 **粗体** 与 `代码`\n";
        let doc = Document::parse(source).unwrap();
        for block in doc.blocks() {
            assert!(block.range().end <= source.len());
            assert_eq!(doc.slice(block), &source[block.range()]);
        }
    }

    #[test]
    fn safe_prefix_len_stops_on_blank_boundaries_and_skips_protected_constructs() {
        let source = "# Title\n\npara one\n\n```rust\nfn x() {}\n\nfn y() {}\n```\n\npara two\n\npara three\n";
        let limit = source.find("```rust").expect("fence") + 18;
        let cut = super::safe_prefix_len(source, limit);
        assert!(cut <= limit);
        assert_eq!(
            &source[cut..],
            "```rust\nfn x() {}\n\nfn y() {}\n```\n\npara two\n\npara three\n",
            "cut lands before the unclosed fence",
        );
        let cut_after_code = super::safe_prefix_len(source, source.len() - 6);
        assert!(
            cut_after_code <= source.len() - 6 && source[..cut_after_code].ends_with('\n'),
            "cut stays at a line boundary"
        );
        // 文首 frontmatter 未在预算内闭合 → 不切在 frontmatter 内部。
        let fm = "---\ntitle: x\n\nnote: y\n---\n\nbody\n";
        assert_eq!(super::safe_prefix_len(fm, 12), 0);
        assert_eq!(
            super::safe_prefix_len(fm, fm.len() - 3),
            fm.find("body").expect("body")
        );
        // 块级公式内部不切。
        let math = "$$\na = b\n\nc = d\n$$\n\npara\n";
        let cut = super::safe_prefix_len(math, 14);
        assert_eq!(cut, 0, "no safe cut inside an unclosed math block");
        // 多字节字符按整行切分。
        let zh = "第一段中文内容\n\n第二段中文内容\n\n第三段\n";
        let cut = super::safe_prefix_len(zh, 50);
        assert!(zh.is_char_boundary(cut));
        assert!(cut <= 50 && cut > 0);
        assert_eq!(&zh[cut..], "第三段\n");
    }

    #[test]
    fn preview_prefix_len_keeps_first_screen_and_waits_for_fence_close() {
        let mut long = String::from("# Title\n\n");
        for index in 0..200 {
            long.push_str(&format!("paragraph {index} text\n\n"));
        }
        let cut = super::preview_prefix_len(&long, 12);
        assert!(cut > 0 && cut < 300, "long doc cut to first screen: {cut}");
        assert!(long[..cut].starts_with("# Title"));
        assert!(long.is_char_boundary(cut));
        let fenced = "```rust\nfn a() {}\n\nfn b() {}\n\nfn c() {}\n```\n\nafter\n";
        let cut = super::preview_prefix_len(fenced, 2);
        assert!(fenced[..cut].ends_with("```\n"), "closed fence: {cut}");
        assert_eq!(&fenced[cut..], "\nafter\n");
        assert_eq!(super::preview_prefix_len("short\n", 40), 6);
    }

    #[test]
    fn multibyte_offsets_are_byte_based() {
        let source = "标题\n\n中文段落与 emoji 🚀 混排\n";
        let doc = Document::parse(source).unwrap();
        let paragraph = &doc.blocks()[1];
        let text = "中文段落与 emoji 🚀 混排";

        assert_eq!(doc.slice(paragraph), text);
        let range = paragraph.range();
        assert_eq!(&source[range.start..range.end], text);
        assert_eq!(range.end - range.start, text.len());
    }
}
