//! L1 语义归一（Phase-12 01 §3.1 / 02 §2）：`RichDoc + DocMeta` → `SemanticDoc`。
//!
//! 所有 Markdown/HTML 写法在此收敛为有限块族 + 行内语义节点 + 正交属性轴；
//! `RawHtml`/`OBJECT_CHAR`/`HtmlBlock.raw` 等源形态不越过本层。不取颜色字号、不算坐标折行、
//! 不解码/IO；源范围仍留在 `RichDoc`（M1 语义模型不含范围/ID，方便等价断言）。

pub mod footnote;
pub mod gallery;
pub mod html;
pub mod image;
pub mod source;

mod block;
mod html_bridge;
mod inline;
mod inline_atoms;
mod inline_build;
pub(crate) mod inline_dialect;

use crate::document::RichDoc;
use crate::document::callout::CalloutFold;
use crate::document::callout::CalloutKind;
use crate::document::meta::DocMeta;

pub use block::{
    html_block_has_image, is_single_image_paragraph, normalize_group, normalize_layout, step_align,
};
pub use gallery::{ImageGalleryItem, gallery_index, image_gallery};
pub use image::{
    AssetId, ImageFormat, ImageNode, ImageOrigin, ImagePresentation, ImageSizing, MediaAsset,
    MediaFailure, MediaRequest, MediaState,
};
pub use source::{
    InlineSource, LayoutBlock, LayoutCell, LayoutFamily, LayoutGroup, LayoutRow, LayoutTable,
    SourcePiece, SourcedInline,
};

/// 块级/表格列对齐；块上 `None` 表示未显式指定（默认/继承）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// 归一后的整篇语义文档。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SemanticDoc {
    pub blocks: Vec<SemanticBlock>,
}

/// 入口：`RichDoc` + 文档元信息 → `SemanticDoc`。
pub fn normalize(doc: &RichDoc, meta: &DocMeta) -> SemanticDoc {
    block::normalize(doc, meta)
}

/// 语义块：有限块族 + 对齐属性 + 行内内容 + 递归子块。
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticBlock {
    pub family: BlockFamily,
    pub align: Option<Align>,
    pub inlines: Vec<InlineNode>,
    pub children: Vec<SemanticBlock>,
}

impl SemanticBlock {
    pub fn new(family: BlockFamily) -> Self {
        Self {
            family,
            align: None,
            inlines: Vec::new(),
            children: Vec::new(),
        }
    }
}

/// 块族（02 §2.1）：`HtmlBlock` 经 L1 拆为内部子块/行内，不直接进入本枚举。
#[derive(Clone, Debug, PartialEq)]
pub enum BlockFamily {
    Paragraph,
    /// `[TOC]` 独占段落（笔记方言，Phase-30；M1 语义占位，M3 渲染为大纲列表块）。
    TableOfContents,
    Heading {
        level: u8,
    },
    List {
        ordered: bool,
        start: Option<u32>,
    },
    ListItem {
        checked: Option<bool>,
    },
    Blockquote,
    Callout {
        kind: CalloutKind,
        title: Option<String>,
        /// 折叠标记（Obsidian 方言；阅读态标题栏点击切换，research 44·B1）。
        fold: CalloutFold,
    },
    CodeBlock {
        lang: Option<String>,
        source: String,
    },
    MathBlock {
        tex: String,
    },
    Diagram {
        kind: DiagramKind,
        source: String,
    },
    Table(TableData),
    Frontmatter {
        raw: String,
    },
    FootnoteDef {
        identifier: String,
        label: Option<String>,
        number: Option<u32>,
    },
    /// 引用/图片定义：保留原文但不显示。
    Definition {
        raw: String,
    },
    ThematicBreak,
    ImageBlock(ImageNode),
    EmptyParagraph,
    RawFallback {
        raw: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiagramKind {
    Mermaid,
}

/// 统一表格节点：GFM 表格与 HTML `<table>` 同一语义。
#[derive(Clone, Debug, PartialEq)]
pub struct TableData {
    pub rows: Vec<TableRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableRow {
    pub header: bool,
    pub cells: Vec<TableCell>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableCell {
    /// 单元格内文字与图片（图片节点 `presentation = TableCell`）。
    pub inlines: Vec<InlineNode>,
    pub width: Option<ImageSizing>,
    pub align: Option<Align>,
}

/// 行内语义节点（02 §2.2）：所有 Markdown/HTML 写法先归一到这些节点。
#[derive(Clone, Debug, PartialEq)]
pub enum InlineNode {
    Text {
        text: String,
        style: TextStyle,
    },
    Link {
        target: LinkTarget,
        children: Vec<InlineNode>,
        /// HTML 块 raw 中第几个有 href 的 `<a>`（编辑定位；非 HtmlBlock 为 `None`）。
        anchor: Option<u32>,
        /// 行内 RawHtml `<a href>` 包裹 Markdown 文本（仅布局编辑定位用，语义归一剥离）。
        raw_html: bool,
    },
    /// 笔记方言 WikiLink（Phase-30）：`[[target]]` / `[[target|alias]]` / `[[target#anchor]]`。
    /// 目标解析归 `aimio-workspace`（L1 只记录语法三要素）；显示文字由 [`wiki_link_label`] 派生。
    WikiLink {
        target: String,
        alias: Option<String>,
        anchor: Option<String>,
    },
    Image(ImageNode),
    InlineCode {
        text: String,
    },
    Math {
        tex: String,
    },
    FootnoteRef {
        identifier: String,
        label: Option<String>,
        number: Option<u32>,
    },
    Kbd {
        children: Vec<InlineNode>,
    },
    Sub {
        children: Vec<InlineNode>,
    },
    Sup {
        children: Vec<InlineNode>,
    },
    Break {
        hard: bool,
    },
    InlineUnknown {
        raw: String,
        fallback_text: String,
    },
}

/// 文本样式令牌（粗/斜/删/高亮；代码走对应节点；上下标：文档行内 HTML `<sub>/<sup>`
/// 在导入期归一为样式位、与方言 `~x~/^x^` 同路，HTML 块内解析仍走容器节点，
/// 两路在 L2 合流；下划线仅 HTML `<u>/<ins>`；颜色为 HTML `style="color:…"` 的字面色，
/// `0xRRGGBB`——research 44·C2 / Q-241·T4/T6）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextStyle {
    pub bold: bool,
    pub italic: bool,
    pub delete: bool,
    pub highlight: bool,
    /// 下标样式位（方言 `~x~` 与导入期归一的行内 `<sub>` 产出；HTML 块内 `<sub>` 走容器节点，两路在 L2 合流）。
    pub sub: bool,
    /// 上标样式位（方言 `^x^` 与导入期归一的行内 `<sup>` 产出；HTML 块内 `<sup>` 走容器节点，两路在 L2 合流）。
    pub sup: bool,
    /// 下划线样式位（HTML `<u>/<ins>` 产出；Markdown 无原生对应）。
    pub underline: bool,
    /// 行内标签样式位（笔记方言 `#tag`，Phase-30；仅样式，不交互）。
    pub tag: bool,
    /// 字面色覆盖（无 = 跟随正文色）；Markdown 侧不产出，仅 HTML style 入口。
    pub color: Option<u32>,
}

/// WikiLink 显示文字：别名优先；`[[#锚点]]` 显示锚点；否则显示目标原文。
pub fn wiki_link_label(target: &str, alias: Option<&str>, anchor: Option<&str>) -> String {
    if let Some(alias) = alias {
        return alias.to_owned();
    }
    if target.is_empty() {
        return anchor.unwrap_or_default().to_owned();
    }
    target.to_owned()
}

/// 链接目标：引用在 L1 解析；定义缺失保留未解析标识。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LinkTarget {
    Url { url: String, title: Option<String> },
    Unresolved { identifier: String },
}
