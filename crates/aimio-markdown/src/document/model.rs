//! 块/文档模型、位置与选区、导入导出公共哈希（Phase-10 设计稿 §4.1）。

use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;

use crate::document::hash::hash_block;
pub use crate::document::hash::semantic_hash;
pub use crate::document::text::*;

mod rich_doc;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PlacePath {
    /// 块自身文本（Paragraph / Heading / CodeBlock）。
    Text,
    /// 表格单元格（行主序：`row * cols + col`，row 0 为表头）。
    Cell(u32),
    /// 进入第 `index` 个子块后的位置。
    Child(u32, Box<PlacePath>),
}

impl PlacePath {
    pub fn child(index: u32, rest: PlacePath) -> Self {
        Self::Child(index, Box::new(rest))
    }
}

/// 指向文档内某个位置的模型偏移。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DocPos {
    /// 顶层块 ID（单个顶层块内的任意叶位置共享同一顶层 BlockId）。
    pub block: BlockId,
    pub path: PlacePath,
    /// 目标文本内的字节偏移（字符边界）。
    pub offset: usize,
}

impl DocPos {
    /// 空文档/无效位置占位（block 0 不分配）。
    pub fn start() -> Self {
        Self {
            block: 0,
            path: PlacePath::Text,
            offset: 0,
        }
    }
}

/// 文档内选区：anchor 与 caret 按文档序归一化为有序区间。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DocSelection {
    pub anchor: DocPos,
    pub caret: DocPos,
}

impl DocSelection {
    pub fn caret(pos: DocPos) -> Self {
        Self {
            anchor: pos.clone(),
            caret: pos,
        }
    }

    pub fn new(anchor: DocPos, caret: DocPos) -> Self {
        Self { anchor, caret }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.caret
    }
}

/// Callout 头信息（原样保留，首期不修改类型/标题）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CalloutHead {
    /// 首行原文（已去引用前缀），如 `[!NOTE] 标题`。
    pub raw: String,
}

/// 表格列对齐（模型自有，与 `parse` 对齐语义一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    None,
    Left,
    Right,
    Center,
}

/// 块种类。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum BlockKind {
    Paragraph,
    Heading {
        level: u8,
    },
    Blockquote {
        callout: Option<CalloutHead>,
    },
    List {
        ordered: bool,
        start: Option<u32>,
    },
    ListItem {
        checked: Option<bool>,
    },
    CodeBlock {
        lang: Option<String>,
    },
    Table {
        align: Vec<Align>,
        header: Vec<RichText>,
        rows: Vec<Vec<RichText>>,
    },
    MathBlock {
        tex: String,
    },
    /// 独占图片段落的可编辑 Markdown 源码（`![alt](url)` 等；解析预览在 UI 层）。
    Image {
        source: String,
    },
    HtmlBlock {
        raw: String,
    },
    ThematicBreak,
    FootnoteDefinition {
        identifier: String,
        label: Option<String>,
    },
    Frontmatter {
        raw: String,
    },
    Definition {
        raw: String,
    },
    Raw {
        raw: String,
    },
}

impl BlockKind {
    pub fn is_table(&self) -> bool {
        matches!(self, Self::Table { .. })
    }

    /// 块自身文本可编辑的叶块种类。
    pub fn is_text_leaf(&self) -> bool {
        matches!(
            self,
            Self::Paragraph | Self::Heading { .. } | Self::CodeBlock { .. }
        )
    }

    pub fn is_paragraph(&self) -> bool {
        matches!(self, Self::Paragraph)
    }
}

/// 顶层/嵌套块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub id: BlockId,
    pub kind: BlockKind,
    /// 块自身文本（段落/标题/代码文本/表格单元格由 kind 携带；容器可空）。
    pub text: RichText,
    /// 嵌套子块（列表项/引用/脚注正文）。
    pub children: Vec<Block>,
    /// 顶层块在原文 `source` 中的字节范围（嵌套/重解析块为相对范围或空）。
    pub source: Range<usize>,
    /// 导入时/编辑提交后的语义哈希（核对未改块）。
    pub origin_hash: u64,
}

impl Block {
    /// 构造一个块（id 与 source 由导入/文档分配；origin_hash 自动计算）。
    pub fn new(kind: BlockKind, text: RichText, children: Vec<Block>) -> Self {
        let mut block = Self {
            id: 0,
            kind,
            text,
            children,
            source: 0..0,
            origin_hash: 0,
        };
        block.origin_hash = semantic_hash(&block);
        block
    }

    /// 空段落：Markdown 投影中没有字节表示，编辑期只作光标占位（见 `sync`）。
    pub(crate) fn is_blank_paragraph(&self) -> bool {
        matches!(self.kind, BlockKind::Paragraph)
            && self.text.text.is_empty()
            && self.children.is_empty()
    }
}

/// 块的可读纯文本近似（窗口化排版占位块的选区回退；不依赖 L1/L3）。
///
/// 回退文本用于离屏估算占位块（`LaidBlock.text` 为空）：段落/标题取行内文字，
/// 容器递归子块、表格按单元格换行衔接，供全选/跨屏复制保留文档内容。
pub fn block_plain_text(block: &Block) -> String {
    fn inline_plain(rich: &RichText) -> String {
        let mut out = String::new();
        for run in &rich.runs {
            match &run.marks.inline {
                Some(InlineObject::Math(tex)) => out.push_str(tex),
                Some(InlineObject::Image { alt, .. })
                | Some(InlineObject::ImageRef { alt, .. }) => out.push_str(alt),
                Some(InlineObject::FootnoteRef { identifier, .. }) => out.push_str(identifier),
                Some(InlineObject::RawHtml { raw }) => out.push_str(raw),
                Some(InlineObject::Break { hard }) => {
                    out.push(if *hard { '\n' } else { ' ' });
                }
                None => out.push_str(rich.text.get(run.range.clone()).unwrap_or("")),
            }
        }
        out
    }
    fn strip_html_text(raw: &str) -> String {
        let mut out = String::new();
        let mut rest = raw;
        while let Some(start) = rest.find('<') {
            out.push_str(&rest[..start]);
            let Some(end) = rest[start..].find('>') else {
                break;
            };
            rest = &rest[start + end + 1..];
        }
        out.push_str(rest);
        out
    }
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } => inline_plain(&block.text),
        BlockKind::CodeBlock { .. } => block.text.text.clone(),
        BlockKind::Table { header, rows, .. } => {
            let mut cells: Vec<String> = header.iter().map(inline_plain).collect();
            for row in rows {
                cells.extend(row.iter().map(inline_plain));
            }
            cells.join("\n")
        }
        BlockKind::MathBlock { tex } => tex.clone(),
        BlockKind::Image { source } => source.clone(),
        BlockKind::HtmlBlock { raw } => strip_html_text(raw),
        BlockKind::Frontmatter { .. } | BlockKind::Definition { .. } => String::new(),
        BlockKind::Raw { raw } => raw.clone(),
        BlockKind::ThematicBreak => String::new(),
        BlockKind::Blockquote { callout } => {
            let mut parts = Vec::new();
            if let Some(head) = callout {
                let title = crate::document::callout::parse_head(&head.raw)
                    .map(|(kind, _, title)| title.unwrap_or_else(|| kind.as_str().to_owned()))
                    .unwrap_or_else(|| head.raw.clone());
                if !title.is_empty() {
                    parts.push(title);
                }
            }
            for child in &block.children {
                let text = block_plain_text(child);
                if !text.is_empty() {
                    parts.push(text);
                }
            }
            parts.join("\n")
        }
        BlockKind::List { .. }
        | BlockKind::ListItem { .. }
        | BlockKind::FootnoteDefinition { .. } => {
            let mut parts = Vec::new();
            if !block.text.text.is_empty() {
                parts.push(inline_plain(&block.text));
            }
            for child in &block.children {
                let text = block_plain_text(child);
                if !text.is_empty() {
                    parts.push(text);
                }
            }
            parts.join("\n")
        }
    }
}

/// 源码框块的文本字段（公式/HTML/frontmatter/定义/raw）；其余块返回 `None`。
pub(crate) fn source_text(block: &Block) -> Option<&str> {
    match &block.kind {
        BlockKind::MathBlock { tex } => Some(tex),
        BlockKind::Image { source } => Some(source),
        BlockKind::HtmlBlock { raw }
        | BlockKind::Frontmatter { raw }
        | BlockKind::Definition { raw }
        | BlockKind::Raw { raw } => Some(raw),
        _ => None,
    }
}

pub(crate) fn source_text_mut(block: &mut Block) -> Option<&mut String> {
    match &mut block.kind {
        BlockKind::MathBlock { tex } => Some(tex),
        BlockKind::Image { source } => Some(source),
        BlockKind::HtmlBlock { raw }
        | BlockKind::Frontmatter { raw }
        | BlockKind::Definition { raw }
        | BlockKind::Raw { raw } => Some(raw),
        _ => None,
    }
}

/// 富文档：顶层块 + 换行风格 + 文件投影快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RichDoc {
    pub blocks: Vec<Block>,
    pub eol: Eol,
    /// 与 `App.editor` 同步的文件投影（源区间补丁的基准与导出结果）。
    pub source: String,
    next_id: BlockId,
    source_map: super::source_map::SourceMap,
}

fn collect_leaves(
    block: &Block,
    top: BlockId,
    indices: &mut Vec<u32>,
    out: &mut Vec<(DocPos, DocPos)>,
) {
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } | BlockKind::CodeBlock { .. } => {
            let path = path_from_indices(indices, PlacePath::Text);
            out.push((
                DocPos {
                    block: top,
                    path: path.clone(),
                    offset: 0,
                },
                DocPos {
                    block: top,
                    path,
                    offset: block.text.text.len(),
                },
            ));
        }
        BlockKind::Table { header, rows, .. } => {
            let cols = header.len();
            let count = cols * (1 + rows.len());
            for cell in 0..count {
                let Some(text) = table_cell_ref(block, cell) else {
                    continue;
                };
                let path = path_from_indices(indices, PlacePath::Cell(cell as u32));
                out.push((
                    DocPos {
                        block: top,
                        path: path.clone(),
                        offset: 0,
                    },
                    DocPos {
                        block: top,
                        path,
                        offset: text.text.len(),
                    },
                ));
            }
        }
        _ => {
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                collect_leaves(child, top, indices, out);
                indices.pop();
            }
        }
    }
}

fn path_order(path: &PlacePath) -> u8 {
    match path {
        PlacePath::Text => 0,
        PlacePath::Cell(_) => 1,
        PlacePath::Child(..) => 2,
    }
}

fn path_cmp(a: &PlacePath, b: &PlacePath) -> Ordering {
    match (a, b) {
        (PlacePath::Text, PlacePath::Text) => Ordering::Equal,
        (PlacePath::Cell(x), PlacePath::Cell(y)) => x.cmp(y),
        (PlacePath::Child(i, ra), PlacePath::Child(j, rb)) => {
            i.cmp(j).then_with(|| path_cmp(ra, rb))
        }
        _ => path_order(a).cmp(&path_order(b)),
    }
}

pub(crate) fn path_from_indices(indices: &[u32], leaf: PlacePath) -> PlacePath {
    let mut path = leaf;
    for &index in indices.iter().rev() {
        path = PlacePath::Child(index, Box::new(path));
    }
    path
}

pub(crate) fn first_pos_in_block(
    block: &Block,
    top: BlockId,
    indices: &mut Vec<u32>,
) -> Option<DocPos> {
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } | BlockKind::CodeBlock { .. } => {
            Some(DocPos {
                block: top,
                path: path_from_indices(indices, PlacePath::Text),
                offset: 0,
            })
        }
        BlockKind::Table { header, .. } if !header.is_empty() => Some(DocPos {
            block: top,
            path: path_from_indices(indices, PlacePath::Cell(0)),
            offset: 0,
        }),
        _ => {
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                if let Some(pos) = first_pos_in_block(child, top, indices) {
                    return Some(pos);
                }
                indices.pop();
            }
            None
        }
    }
}

pub(crate) fn last_pos_in_block(
    block: &Block,
    top: BlockId,
    indices: &mut Vec<u32>,
) -> Option<DocPos> {
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } | BlockKind::CodeBlock { .. } => {
            Some(DocPos {
                block: top,
                path: path_from_indices(indices, PlacePath::Text),
                offset: block.text.text.len(),
            })
        }
        BlockKind::Table { header, rows, .. } => {
            let cols = header.len();
            let count = cols * (1 + rows.len());
            if count == 0 {
                None
            } else {
                let cell = count - 1;
                let text = table_cell_ref(block, cell)?;
                Some(DocPos {
                    block: top,
                    path: path_from_indices(indices, PlacePath::Cell(cell as u32)),
                    offset: text.text.len(),
                })
            }
        }
        _ => {
            for (index, child) in block.children.iter().enumerate().rev() {
                indices.push(index as u32);
                if let Some(pos) = last_pos_in_block(child, top, indices) {
                    return Some(pos);
                }
                indices.pop();
            }
            None
        }
    }
}

fn resolve_text_in_block<'a>(block: &'a Block, path: &PlacePath) -> Option<&'a RichText> {
    match path {
        PlacePath::Text => block.kind.is_text_leaf().then_some(&block.text),
        PlacePath::Cell(cell) => table_cell_ref(block, *cell as usize),
        PlacePath::Child(index, rest) => {
            resolve_text_in_block(block.children.get(*index as usize)?, rest)
        }
    }
}

fn resolve_text_in_block_mut<'a>(
    block: &'a mut Block,
    path: &PlacePath,
) -> Option<&'a mut RichText> {
    match path {
        PlacePath::Text => block.kind.is_text_leaf().then_some(&mut block.text),
        PlacePath::Cell(cell) => table_cell_mut(block, *cell as usize),
        PlacePath::Child(index, rest) => {
            resolve_text_in_block_mut(block.children.get_mut(*index as usize)?, rest)
        }
    }
}

pub(crate) fn table_cell_ref(block: &Block, cell: usize) -> Option<&RichText> {
    let BlockKind::Table { header, rows, .. } = &block.kind else {
        return None;
    };
    let cols = header.len();
    if cols == 0 {
        return None;
    }
    let row = cell / cols;
    let col = cell % cols;
    if row == 0 {
        header.get(col)
    } else {
        rows.get(row - 1).and_then(|row| row.get(col))
    }
}

pub(crate) fn table_cell_mut(block: &mut Block, cell: usize) -> Option<&mut RichText> {
    let BlockKind::Table { header, rows, .. } = &mut block.kind else {
        return None;
    };
    let cols = header.len();
    if cols == 0 {
        return None;
    }
    let row = cell / cols;
    let col = cell % cols;
    if row == 0 {
        header.get_mut(col)
    } else {
        rows.get_mut(row - 1).and_then(|row| row.get_mut(col))
    }
}
