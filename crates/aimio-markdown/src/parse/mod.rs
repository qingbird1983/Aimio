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

mod cjk_emphasis;
mod dialect;
mod node;
mod outline;
mod references;

use std::any::Any;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};

use markdown::{ParseOptions, mdast};

pub use node::{Align, Node, NodeKind};
pub use outline::{Heading, TocEntry, heading_slugs, outline, toc_entries};
pub use references::LinkDefinition;

/// 文首 frontmatter 是否闭合（与 markdown-rs 同口径预扫）：首行精确 `---`，且存在
/// 后续 `---` 闭合行（`...` 不算闭合；未闭合时首行只是普通主题分隔线，审计 45 附录）。
fn frontmatter_closed(source: &str) -> bool {
    let mut lines = source.lines();
    let Some(first) = lines.next() else {
        return false;
    };
    first == "---" && lines.any(|line| line == "---")
}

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
    let has_frontmatter = frontmatter_closed(source);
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
        // frontmatter：仅文首有闭合 `---` 块时进入，直到闭合行（`...` 不算闭合）。
        if offset == 0 && has_frontmatter && trimmed == "---" {
            in_frontmatter = true;
        } else if in_frontmatter && trimmed == "---" {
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
                // 闭合与开启同口径（审计 35 Nice）：行首（≤3 缩进）的 `$$` 行才算闭合；
                // 此前行文/行内代码里含 `$$` 就误判闭合，切点可能落进真实公式内部。
                if indent <= 3 && body.starts_with("$$") && body[2..].trim().is_empty() {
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

/// 缩略图首页截取长度：按行/块边界累计预计视觉行数（空行不计行数，保留块余量），
/// 达到 `target_rows` 后停在**完整块边界**（空行或受保护块闭合行）。
///
/// 不会切开 frontmatter、围栏代码或块级公式（进入这些受保护结构后等到闭合行再停）；
/// 达到目标时若落在段落/图片组/列表/表格中间，会继续读完该块到空行再停，避免
/// 切在块/图片一半导致解析丢块或缩略图下半段空白。返回的下标一定落在完整行尾。
pub fn preview_prefix_len(source: &str, target_rows: usize) -> usize {
    if target_rows == 0 || source.is_empty() {
        return 0;
    }
    let mut rows = 0usize;
    let mut offset = 0usize;
    let has_frontmatter = frontmatter_closed(source);
    let mut in_frontmatter = false;
    let mut fence: Option<(u8, usize)> = None;
    let mut in_math = false;
    for line in source.split_inclusive('\n') {
        let end = offset + line.len();
        let trimmed = line.trim_end_matches(['\r', '\n']);
        let body = trimmed.trim_start_matches(' ');
        let indent = trimmed.len() - body.len();
        let mut cost = 1usize;
        let mut block_closed = false;
        if offset == 0 && has_frontmatter && trimmed == "---" {
            in_frontmatter = true;
        } else if in_frontmatter {
            if trimmed == "---" {
                in_frontmatter = false;
                block_closed = true;
            }
        } else if let Some((ch, count)) = fence {
            let is_close = indent <= 3
                && body.starts_with(&(ch as char).to_string().repeat(count))
                && body.trim_start_matches(ch as char).trim().is_empty();
            if is_close {
                fence = None;
                block_closed = true;
            }
        } else if in_math {
            // 与 safe_prefix_len 同口径：行首 `$$` 行才闭合（审计 35 Nice）。
            if indent <= 3 && body.starts_with("$$") && body[2..].trim().is_empty() {
                in_math = false;
                block_closed = true;
            }
        } else if indent <= 3
            && let Some((ch, count)) = fence_open(body)
        {
            fence = Some((ch, count));
        } else if indent <= 3 && body.starts_with("$$") {
            let rest = &body[2..];
            if rest.contains("$$") {
                block_closed = true;
            } else {
                in_math = true;
            }
        } else if trimmed.trim().is_empty() {
            // 空行只作块边界，不占视觉行数（否则 48 行估算实际内容不够填满缩略视口）。
            cost = 0;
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
        let free = !in_frontmatter && fence.is_none() && !in_math;
        if free && rows >= target_rows {
            // 空行停止前向后探一行（审计 35 Nice）：松散列表项之间的空行不是块边界
            // （列表在空行后继续），切进去会让缩略图编号跳变（全量解析才纠正）。
            let stops_here = block_closed
                || (trimmed.trim().is_empty() && !continues_loose_list(&source[end..]));
            if stops_here {
                return end;
            }
        }
    }
    source.len()
}

/// 空行后的第一行是否仍是列表延续（缩进内容或列表标记）：是则该空行不算块边界。
fn continues_loose_list(rest: &str) -> bool {
    let Some(line) = rest.split(['\n', '\r']).next() else {
        return false;
    };
    let trimmed = line.trim_end_matches(['\r', '\n']);
    if trimmed.trim().is_empty() {
        return false;
    }
    let body = trimmed.trim_start_matches(' ');
    let indent = trimmed.len() - body.len();
    indent >= 1 || is_list_item(body)
}

/// 列表项标记开头（`- `/`* `/`+ `/`1. `/`1) `；CommonMark 口径的常用子集）。
fn is_list_item(body: &str) -> bool {
    body.starts_with("- ")
        || body.starts_with("* ")
        || body.starts_with("+ ")
        || body.starts_with("-\t")
        || {
            let digits = body.chars().take_while(|c| c.is_ascii_digit()).count();
            digits > 0
                && matches!(body[digits..].chars().next(), Some('.') | Some(')'))
                && body[digits + 1..].starts_with([' ', '\t'])
        }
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
        // 单波浪 `~x~` 留给笔记方言下标（Q-241·T6，Obsidian 口径）；双波浪 `~~…~~`
        // 仍是标准删除线。解析层关掉单波浪，方言层在 `split_dialect` 补判下标。
        options.gfm_strikethrough_single_tilde = false;
        let parsed = catch_unwind(AssertUnwindSafe(|| markdown::to_mdast(source, &options)));
        let mut root = match parsed {
            Ok(Ok(root)) => root,
            Ok(Err(message)) => return Err(ParseError::Syntax(message.to_string())),
            Err(payload) => return Err(ParseError::Panic(panic_message(payload.as_ref()))),
        };
        // 行内公式边界校验（research 44·A1）：解析库 math(text) 无边界规则，
        // 价格类文本 `$10 ,晚饭花了 $20` 会被吞进公式——落地前先收紧。
        demote_loose_math_text(&mut root, source);
        let whole = 0..source.len();
        let mut root = Node::from_mdast(root, &whole, source, 0);
        root.split_highlights(source);
        root.split_dialect(source);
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

/// 行内公式 `$…$` 的边界校验（research 44·A1）：开 `$` 右侧与闭 `$` 左侧
/// 有一侧紧贴空白即降级回普通文本（字面保留原切片，`Document::slice` 仍可回原文）。
///
/// 解析库 math(text) 照搬 code(text) 状态机，无任何边界规则；本仓库按 GitHub
/// 数学语法（`$` 与内容之间不得有空白）收紧。双美元行内公式 `$$…$$` 定界显式，
/// 不做校验。遍历用显式栈而非递归（审计 20·1 同款坑）：mdast 树可达上万层深，
/// 递归在 2MiB 后台线程栈上先于 from_mdast 的深度折叠溢出。
fn demote_loose_math_text(root: &mut mdast::Node, source: &str) {
    let mut stack: Vec<&mut mdast::Node> = vec![root];
    while let Some(node) = stack.pop() {
        demote_loose_math_text_single(node, source);
        if let Some(children) = node.children_mut() {
            for child in children.iter_mut() {
                stack.push(child);
            }
        }
    }
}

/// 对单个节点做行内公式边界校验（`demote_loose_math_text` 的逐节点步骤）。
fn demote_loose_math_text_single(node: &mut mdast::Node, source: &str) {
    let mdast::Node::InlineMath(math) = node else {
        return;
    };
    let position = match math.position.as_ref() {
        Some(position) => position.clone(),
        None => return,
    };
    let slice = match source.get(position.start.offset..position.end.offset) {
        Some(slice) => slice,
        None => return,
    };
    // 内容 = 去掉首尾定界符（均须存在且为 `$`；双美元开头为显式定界，放行）。
    if !slice.starts_with('$') || !slice.ends_with('$') || slice.starts_with("$$") {
        return;
    }
    let inner = &slice[1..slice.len() - 1];
    let loose = inner.chars().next().is_some_and(char::is_whitespace)
        || inner.chars().next_back().is_some_and(char::is_whitespace);
    if loose {
        *node = mdast::Node::Text(mdast::Text {
            value: slice.to_owned(),
            position: Some(position),
        });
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
    fn preview_prefix_len_extends_to_block_boundary_without_splitting_image_paragraph() {
        // 连续图片行属于同一段落（块）：达到行数目标时落在中间，必须读完整个段落。
        let source = "# T\n\n![a](a.svg)\n![b](b.svg)\n![c](c.svg)\n![d](d.svg)\n\n![e](e.svg)\n\n";
        let cut = super::preview_prefix_len(source, 3);
        let kept = &source[..cut];
        assert!(
            kept.contains("![d](d.svg)"),
            "whole image paragraph stays in the preview: {kept:?}"
        );
        assert!(
            kept.ends_with("\n\n"),
            "stops at the block blank line: {kept:?}"
        );
        assert!(
            !kept.contains("![e]"),
            "next block is not pulled in past the boundary"
        );
    }

    #[test]
    fn preview_prefix_len_does_not_count_blank_lines_toward_the_margin() {
        let source = "para one\n\npara two\n\npara three\n\n";
        // 目标 2 行：前两段正文即达到，停在第二段后的空行（不因空行提前在首段停）。
        let cut = super::preview_prefix_len(source, 2);
        assert_eq!(&source[..cut], "para one\n\npara two\n\n");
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

    #[test]
    fn unclosed_leading_thematic_break_is_not_frontmatter() {
        // 审计 45 附录：文首 `---` 无闭合 `---` 时是主题分隔线（与 markdown-rs 同口径），
        // 前缀扫描不得当 frontmatter 卡死首屏切分/缩略截取。
        let theme = "---\n\n# 标题\n\n正文\n";
        let cut = super::safe_prefix_len(theme, 8);
        assert!(
            cut > 0 && cut <= 8 && theme.is_char_boundary(cut),
            "cut={cut}"
        );
        let dots = "---\ntitle: x\n...\n\nbody\n";
        assert!(
            super::safe_prefix_len(dots, dots.len() - 1) > 0,
            "closed only by ... is not frontmatter"
        );
        let mut long = String::from("---\n\n");
        for index in 0..200 {
            long.push_str(&format!("paragraph {index} text\n\n"));
        }
        let cut = super::preview_prefix_len(&long, 12);
        assert!(
            cut > 0 && cut < 600,
            "unclosed thematic break does not block preview cut: {cut}"
        );
    }
}
