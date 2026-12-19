//! 富文档 → 展示项：块树摊平成可编辑叶/只读复杂块/标记/分隔线。
//!
//! 展示顺序即文档序；可编辑叶的 `(id, path)` 与 `aimio_richtext::DocPos` 一一对应
//! （顶层块 id + 嵌套 Child 索引 + 叶 PlacePath）。W2 基础块：段落/标题/列表项/引用/
//! callout/代码/分隔线；表格/公式/HTML/frontmatter/定义/脚注定义等复杂块只读显示。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use aimio_richtext::{
    Align, Block, BlockId, BlockKind, InlineObject, OBJECT_CHAR, PlacePath, RichDoc, Run,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum DisplayKind {
    Paragraph,
    Heading(u8),
    Code,
    TableCell,
    /// 可编辑源码框（公式/HTML）：块内源码文本 + 预览区。
    Source(SourceKind),
    Raw,
    ThematicBreak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SourceKind {
    Math,
    Html,
}

/// 独占段落图片（与预览块级图片同口径：整段仅一个 Image 对象）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ImageMeta {
    pub(crate) url: String,
    pub(crate) alt: String,
}

/// 表格单元格元信息（展示项与表格块 id 对应；用于网格布局/绘制与行列表项）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TableCellMeta {
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) cols: usize,
    pub(crate) align: Align,
    pub(crate) header: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Marker {
    Bullet {
        depth: usize,
    },
    Number {
        label: String,
        depth: usize,
    },
    Task {
        checked: bool,
        depth: usize,
        /// 任务列表项自身块 id（点击任务框切换用）。
        item: BlockId,
    },
}

#[derive(Clone)]
pub(crate) struct DisplayBlock {
    /// 顶层块 id（与 `DocPos.block` 对齐；空文档虚拟段为 0）。
    pub(crate) id: BlockId,
    pub(crate) path: PlacePath,
    pub(crate) kind: DisplayKind,
    pub(crate) text: String,
    pub(crate) runs: Vec<Run>,
    pub(crate) editable: bool,
    pub(crate) quote_depth: usize,
    pub(crate) list_depth: usize,
    pub(crate) marker: Option<Marker>,
    /// 表格单元格元信息（仅 `DisplayKind::TableCell`）。
    pub(crate) table: Option<TableCellMeta>,
    /// 独占段落图片（仅 `DisplayKind::Paragraph`；以真实位图/矢量块显示）。
    pub(crate) image: Option<ImageMeta>,
    /// 代码块围栏语言（仅 `DisplayKind::Code`；含 `mermaid`）。
    pub(crate) code_lang: Option<String>,
    /// 布局缓存键（叶身份：id + path）。
    pub(crate) key: u64,
    /// 内容修订哈希（内容/marks/标记变化才重排）。
    pub(crate) rev: u64,
}

impl DisplayKind {
    pub(crate) fn is_source(self) -> bool {
        matches!(self, Self::Source(_))
    }
}

pub(crate) fn collect_display(doc: &RichDoc) -> Vec<DisplayBlock> {
    let mut out = Vec::new();
    if doc.blocks.is_empty() {
        let mut blank = empty_block(DisplayKind::Paragraph, 0, PlacePath::Text, true);
        stamp(&mut blank);
        out.push(blank);
        return out;
    }
    for block in &doc.blocks {
        let top = block.id;
        let mut indices = Vec::new();
        walk(block, top, &mut indices, 0, 0, None, &mut out);
    }
    out
}

fn walk(
    block: &Block,
    top: BlockId,
    indices: &mut Vec<u32>,
    list_depth: usize,
    quote_depth: usize,
    marker: Option<Marker>,
    out: &mut Vec<DisplayBlock>,
) {
    let mut marker = marker;
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } => {
            let kind = match &block.kind {
                BlockKind::Paragraph => DisplayKind::Paragraph,
                BlockKind::Heading { level } => DisplayKind::Heading(*level),
                _ => unreachable!(),
            };
            let mut item = empty_block(kind, top, path_for(indices, PlacePath::Text), true);
            item.text = block.text.text.clone();
            item.runs = block.text.runs.clone();
            item.quote_depth = quote_depth;
            item.list_depth = list_depth;
            item.marker = marker.take();
            item.image = image_meta(&block.text);
            stamp(&mut item);
            out.push(item);
        }
        BlockKind::CodeBlock { lang } => {
            let mut item = empty_block(
                DisplayKind::Code,
                top,
                path_for(indices, PlacePath::Text),
                true,
            );
            item.text = block.text.text.clone();
            item.runs = block.text.runs.clone();
            item.quote_depth = quote_depth;
            item.list_depth = list_depth;
            item.marker = marker.take();
            item.code_lang = lang.clone();
            stamp(&mut item);
            out.push(item);
        }
        BlockKind::MathBlock { tex } => {
            let mut item = empty_block(
                DisplayKind::Source(SourceKind::Math),
                top,
                path_for(indices, PlacePath::Text),
                true,
            );
            item.text = tex.clone();
            item.quote_depth = quote_depth;
            item.list_depth = list_depth;
            item.marker = marker.take();
            stamp(&mut item);
            out.push(item);
        }
        BlockKind::HtmlBlock { raw } => {
            let mut item = empty_block(
                DisplayKind::Source(SourceKind::Html),
                top,
                path_for(indices, PlacePath::Text),
                true,
            );
            item.text = raw.clone();
            item.quote_depth = quote_depth;
            item.list_depth = list_depth;
            item.marker = marker.take();
            stamp(&mut item);
            out.push(item);
        }
        BlockKind::Table {
            align,
            header,
            rows,
        } => {
            let cols = header.len();
            if cols == 0 {
                let mut raw = empty_block(
                    DisplayKind::Raw,
                    top,
                    path_for(indices, PlacePath::Text),
                    false,
                );
                raw.quote_depth = quote_depth;
                raw.list_depth = list_depth;
                stamp(&mut raw);
                out.push(raw);
            } else {
                for row in 0..=rows.len() {
                    for col in 0..cols {
                        let cell = row * cols + col;
                        let rich = if row == 0 {
                            &header[col]
                        } else {
                            &rows[row - 1][col]
                        };
                        let mut item = empty_block(
                            DisplayKind::TableCell,
                            top,
                            path_for(indices, PlacePath::Cell(cell as u32)),
                            true,
                        );
                        item.text = rich.text.clone();
                        item.runs = rich.runs.clone();
                        item.quote_depth = quote_depth;
                        item.list_depth = list_depth;
                        item.table = Some(TableCellMeta {
                            row,
                            col,
                            cols,
                            align: align.get(col).copied().unwrap_or(Align::None),
                            header: row == 0,
                        });
                        stamp(&mut item);
                        out.push(item);
                    }
                }
            }
        }
        BlockKind::List { ordered, start } => {
            for (index, item_block) in block.children.iter().enumerate() {
                let item_marker = list_marker(item_block, *ordered, *start, index, list_depth);
                indices.push(index as u32);
                if matches!(item_block.kind, BlockKind::ListItem { .. }) {
                    if item_block.children.is_empty() {
                        let mut raw = empty_block(
                            DisplayKind::Raw,
                            top,
                            path_for(indices, PlacePath::Text),
                            false,
                        );
                        raw.quote_depth = quote_depth;
                        raw.list_depth = list_depth + 1;
                        raw.marker = item_marker;
                        stamp(&mut raw);
                        out.push(raw);
                    } else {
                        let mut item_marker = item_marker;
                        for (child_index, child) in item_block.children.iter().enumerate() {
                            indices.push(child_index as u32);
                            walk(
                                child,
                                top,
                                indices,
                                list_depth + 1,
                                quote_depth,
                                item_marker.take(),
                                out,
                            );
                            indices.pop();
                        }
                    }
                } else {
                    walk(
                        item_block,
                        top,
                        indices,
                        list_depth + 1,
                        quote_depth,
                        item_marker,
                        out,
                    );
                }
                indices.pop();
            }
        }
        BlockKind::ListItem { .. } => {
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                walk(
                    child,
                    top,
                    indices,
                    list_depth,
                    quote_depth,
                    marker.take(),
                    out,
                );
                indices.pop();
            }
        }
        BlockKind::Blockquote { callout } => {
            if let Some(head) = callout {
                let mut raw = empty_block(
                    DisplayKind::Raw,
                    top,
                    path_for(indices, PlacePath::Text),
                    false,
                );
                raw.quote_depth = quote_depth + 1;
                raw.list_depth = list_depth;
                raw.text = head.raw.clone();
                stamp(&mut raw);
                out.push(raw);
            }
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                walk(child, top, indices, list_depth, quote_depth + 1, None, out);
                indices.pop();
            }
        }
        BlockKind::FootnoteDefinition { identifier, .. } => {
            let mut raw = empty_block(
                DisplayKind::Raw,
                top,
                path_for(indices, PlacePath::Text),
                false,
            );
            raw.quote_depth = quote_depth;
            raw.list_depth = list_depth;
            raw.text = format!("[^{identifier}]:");
            stamp(&mut raw);
            out.push(raw);
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                walk(child, top, indices, list_depth, quote_depth + 1, None, out);
                indices.pop();
            }
        }
        BlockKind::ThematicBreak => {
            let mut item = empty_block(
                DisplayKind::ThematicBreak,
                top,
                path_for(indices, PlacePath::Text),
                false,
            );
            item.quote_depth = quote_depth;
            item.list_depth = list_depth;
            stamp(&mut item);
            out.push(item);
        }
        other => {
            let mut raw = empty_block(
                DisplayKind::Raw,
                top,
                path_for(indices, PlacePath::Text),
                false,
            );
            raw.quote_depth = quote_depth;
            raw.list_depth = list_depth;
            raw.text = raw_text(other);
            stamp(&mut raw);
            out.push(raw);
        }
    }
}

fn list_marker(
    block: &Block,
    ordered: bool,
    start: Option<u32>,
    index: usize,
    list_depth: usize,
) -> Option<Marker> {
    let depth = list_depth + 1;
    if let BlockKind::ListItem {
        checked: Some(checked),
    } = block.kind
    {
        return Some(Marker::Task {
            checked,
            depth,
            item: block.id,
        });
    }
    if ordered {
        Some(Marker::Number {
            label: format!("{}.", start.unwrap_or(1) + index as u32),
            depth,
        })
    } else {
        Some(Marker::Bullet { depth })
    }
}

fn raw_text(kind: &BlockKind) -> String {
    match kind {
        BlockKind::HtmlBlock { raw }
        | BlockKind::Frontmatter { raw }
        | BlockKind::Definition { raw }
        | BlockKind::Raw { raw } => raw.clone(),
        BlockKind::MathBlock { tex } => format!("$$\n{tex}\n$$"),
        _ => String::new(),
    }
}

fn empty_block(kind: DisplayKind, id: BlockId, path: PlacePath, editable: bool) -> DisplayBlock {
    DisplayBlock {
        id,
        path,
        kind,
        text: String::new(),
        runs: Vec::new(),
        editable,
        quote_depth: 0,
        list_depth: 0,
        marker: None,
        table: None,
        image: None,
        code_lang: None,
        key: 0,
        rev: 0,
    }
}

/// 整段仅一个行内图片对象时返回图片元信息（`![alt](url)` 独占段落）。
fn image_meta(text: &aimio_richtext::RichText) -> Option<ImageMeta> {
    if !text.text.starts_with(OBJECT_CHAR) || text.text.chars().count() != 1 {
        return None;
    }
    let run = text
        .runs
        .iter()
        .find(|run| matches!(run.marks.inline, Some(InlineObject::Image { .. })))?;
    match &run.marks.inline {
        Some(InlineObject::Image { url, alt, .. }) => Some(ImageMeta {
            url: url.clone(),
            alt: alt.clone(),
        }),
        _ => None,
    }
}

fn wrap_indices(indices: &[u32], leaf: PlacePath) -> PlacePath {
    let mut path = leaf;
    for &index in indices.iter().rev() {
        path = PlacePath::Child(index, Box::new(path));
    }
    path
}

fn path_for(indices: &[u32], leaf: PlacePath) -> PlacePath {
    wrap_indices(indices, leaf)
}

fn hash_path(path: &PlacePath, hasher: &mut DefaultHasher) {
    match path {
        PlacePath::Text => 0u8.hash(hasher),
        PlacePath::Cell(cell) => {
            1u8.hash(hasher);
            cell.hash(hasher);
        }
        PlacePath::Child(index, rest) => {
            2u8.hash(hasher);
            index.hash(hasher);
            hash_path(rest, hasher);
        }
    }
}

fn stamp(item: &mut DisplayBlock) {
    let mut identity = DefaultHasher::new();
    item.id.hash(&mut identity);
    hash_path(&item.path, &mut identity);
    item.key = identity.finish();
    let mut revision = DefaultHasher::new();
    item.kind.hash(&mut revision);
    item.text.hash(&mut revision);
    for run in &item.runs {
        run.range.hash(&mut revision);
        run.marks.hash(&mut revision);
    }
    item.editable.hash(&mut revision);
    item.quote_depth.hash(&mut revision);
    item.list_depth.hash(&mut revision);
    item.marker.hash(&mut revision);
    item.table.hash(&mut revision);
    item.image.hash(&mut revision);
    item.code_lang.hash(&mut revision);
    item.rev = revision.finish();
}
