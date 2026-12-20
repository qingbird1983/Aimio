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
