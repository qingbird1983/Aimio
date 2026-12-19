//! 富文档 → 展示项：块树摊平成可编辑叶/特殊展示块/标记/分隔线。
//!
//! 展示顺序即文档序；可编辑叶的 `(id, path)` 与 `aimio_richtext::DocPos` 一一对应
//! （顶层块 id + 嵌套 Child 索引 + 叶 PlacePath）。同时携带与预览对齐所需的顶层/嵌套
//! 元信息（顶层首项、引用层 ids、callout 组、任务完成态、callout/脚注额外缩进）。

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use aimio_richtext::{
    Align, Block, BlockId, BlockKind, InlineObject, OBJECT_CHAR, PlacePath, RichDoc, RichText, Run,
};

use crate::preview::document_theme::CalloutKind;

use super::display_meta::DocMeta;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum DisplayKind {
    Paragraph,
    Heading(u8),
    Code,
    TableCell,
    /// 可编辑源码框（公式/HTML）：块内源码文本 + 预览区。
    Source(SourceKind),
    /// callout 头（不可编辑；text = 标题，类型在 `callout_kind`）。
    CalloutHead,
    /// 脚注定义头（不可编辑；text = 编号，`footnote_backlinks` 个 ↩）。
    FootnoteHead,
    /// frontmatter 折叠摘要行（不可编辑）。
    Frontmatter,
    Raw,
    ThematicBreak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SourceKind {
    Math,
    Html,
}

/// 独占段落图片（与预览块级图片同口径：整段仅一个 Image/可解析的 ImageRef 对象）。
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
    // ===== 与预览对齐的元信息 =====
    /// 该展示项是其顶层块的第一个展示项（块外间距只在顶层首项之间计算）。
    pub(crate) top_first: bool,
    /// 顶层块是文档第 0 个块（首块 H1 用页面标题规格）。
    pub(crate) first_doc: bool,
    /// 属于已勾选任务项（文字 `task_done` 色 + 删除线，与预览 `ReadingStyle.strike` 同口径）。
    pub(crate) task_done: bool,
    /// callout 组 id（头与正文子块；对齐预览 callout 卡片）。
    pub(crate) callout: Option<BlockId>,
    /// callout 组最后一个展示项。
    pub(crate) callout_last: bool,
    /// callout 类型（仅 `CalloutHead`）。
    pub(crate) callout_kind: Option<CalloutKind>,
    /// 额外左/右缩进（z 倍数）：callout 48/16、脚注定义正文 36/0。
    pub(crate) extra_left: f32,
    pub(crate) extra_right: f32,
    /// 外层普通引用块 id（外层→内层；竖线按容器画，含引用内子块）。
    pub(crate) quotes: Vec<BlockId>,
    /// 脚注定义 `↩` 回链数量（仅 `FootnoteHead`）。
    pub(crate) footnote_backlinks: usize,
    /// 文档脚注编号表（含脚注引用对象的块才持有；用于显示上标编号）。
    pub(crate) footnote_refs: HashMap<String, u32>,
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

/// 遍历上下文：嵌套块继承的引用/列表/任务/callout 状态。
#[derive(Clone, Default)]
struct WalkCtx {
    list_depth: usize,
    marker: Option<Marker>,
    task_done: bool,
    callout: Option<BlockId>,
    extra_left: f32,
    extra_right: f32,
    quotes: Vec<BlockId>,
}

pub(crate) fn collect_display(doc: &RichDoc) -> Vec<DisplayBlock> {
    let mut out = Vec::new();
    if doc.blocks.is_empty() {
        let mut blank = empty_block(DisplayKind::Paragraph, 0, PlacePath::Text, true);
        blank.top_first = true;
        blank.first_doc = true;
        stamp(&mut blank);
        out.push(blank);
        return out;
    }
    let meta = super::display_meta::doc_meta(doc);
    for (top_index, block) in doc.blocks.iter().enumerate() {
        if matches!(block.kind, BlockKind::Definition { .. }) {
            continue;
        }
        let before = out.len();
        let ctx = WalkCtx::default();
        walk(block, block.id, &mut Vec::new(), ctx, &meta, &mut out);
        if out.len() > before {
            out[before].top_first = true;
            out[before].first_doc = top_index == 0;
        }
    }
    out
}

fn fill(item: &mut DisplayBlock, ctx: &WalkCtx, marker: Option<Marker>, meta: &DocMeta) {
    item.quote_depth = ctx.quotes.len();
    item.list_depth = ctx.list_depth;
    item.marker = marker;
    item.task_done = ctx.task_done;
    item.callout = ctx.callout;
    item.extra_left = ctx.extra_left;
    item.extra_right = ctx.extra_right;
    item.quotes = ctx.quotes.clone();
    if item.text.contains(OBJECT_CHAR) {
        item.footnote_refs = meta.footnote_numbers.clone();
    }
}

fn walk(
    block: &Block,
    top: BlockId,
    indices: &mut Vec<u32>,
    ctx: WalkCtx,
    meta: &DocMeta,
    out: &mut Vec<DisplayBlock>,
) {
    let leaf = |indices: &[u32], path: PlacePath| path_for(indices, path);
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } => {
            let kind = match &block.kind {
                BlockKind::Paragraph => DisplayKind::Paragraph,
                BlockKind::Heading { level } => DisplayKind::Heading(*level),
                _ => unreachable!(),
            };
            let mut item = empty_block(kind, top, leaf(indices, PlacePath::Text), true);
            item.text = block.text.text.clone();
            item.runs = block.text.runs.clone();
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
            item.image = image_meta(&block.text, &meta.definitions);
            stamp(&mut item);
            out.push(item);
        }
        BlockKind::CodeBlock { lang } => {
            let mut item =
                empty_block(DisplayKind::Code, top, leaf(indices, PlacePath::Text), true);
            item.text = block.text.text.clone();
            item.runs = block.text.runs.clone();
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
            item.code_lang = lang.clone();
            stamp(&mut item);
            out.push(item);
        }
        BlockKind::MathBlock { tex } => {
            let mut item = empty_block(
                DisplayKind::Source(SourceKind::Math),
                top,
                leaf(indices, PlacePath::Text),
                true,
            );
            item.text = tex.clone();
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
            stamp(&mut item);
            out.push(item);
        }
        BlockKind::HtmlBlock { raw } => {
            let mut item = empty_block(
                DisplayKind::Source(SourceKind::Html),
                top,
                leaf(indices, PlacePath::Text),
                true,
            );
            item.text = raw.clone();
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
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
                let mut raw =
                    empty_block(DisplayKind::Raw, top, leaf(indices, PlacePath::Text), false);
                fill(&mut raw, &ctx, ctx.marker.clone(), meta);
                stamp(&mut raw);
                out.push(raw);
            } else {
                let mut marker = ctx.marker.clone();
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
                            leaf(indices, PlacePath::Cell(cell as u32)),
                            true,
                        );
                        item.text = rich.text.clone();
                        item.runs = rich.runs.clone();
                        fill(&mut item, &ctx, marker.take(), meta);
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
                let checked = match &item_block.kind {
                    BlockKind::ListItem { checked } => *checked,
                    _ => None,
                };
                let depth = ctx.list_depth + 1;
                let marker = match checked {
                    Some(checked) => Marker::Task {
                        checked,
                        depth,
                        item: item_block.id,
                    },
                    None if *ordered => Marker::Number {
                        label: crate::preview::md_list::ordered_label(
                            start.unwrap_or(1) + index as u32,
                            ctx.list_depth,
                        ),
                        depth,
                    },
                    None => Marker::Bullet { depth },
                };
                indices.push(index as u32);
                let mut item_ctx = ctx.clone();
                item_ctx.list_depth = depth;
                item_ctx.marker = None;
                if checked == Some(true) {
                    item_ctx.task_done = true;
                }
                if matches!(item_block.kind, BlockKind::ListItem { .. }) {
                    if item_block.children.is_empty() {
                        let mut raw = empty_block(
                            DisplayKind::Raw,
                            top,
                            leaf(indices, PlacePath::Text),
                            false,
                        );
                        fill(&mut raw, &item_ctx, Some(marker), meta);
                        stamp(&mut raw);
                        out.push(raw);
                    } else {
                        let mut marker = Some(marker);
                        for (child_index, child) in item_block.children.iter().enumerate() {
                            indices.push(child_index as u32);
                            let mut child_ctx = item_ctx.clone();
                            child_ctx.marker = marker.take();
                            walk(child, top, indices, child_ctx, meta, out);
                            indices.pop();
                        }
                    }
                } else {
                    let mut child_ctx = item_ctx;
                    child_ctx.marker = Some(marker);
                    walk(item_block, top, indices, child_ctx, meta, out);
                }
                indices.pop();
            }
        }
        BlockKind::ListItem { checked } => {
            let mut item_ctx = ctx.clone();
            if *checked == Some(true) {
                item_ctx.task_done = true;
            }
            let mut marker = item_ctx.marker.take();
            for (child_index, child) in block.children.iter().enumerate() {
                indices.push(child_index as u32);
                let mut child_ctx = item_ctx.clone();
                child_ctx.marker = marker.take();
                walk(child, top, indices, child_ctx, meta, out);
                indices.pop();
            }
        }
        BlockKind::Blockquote {
            callout: Some(head),
        } => {
            let (kind, title) = super::display_meta::callout_meta(&head.raw);
            let callout_id = block.id;
            let mut item_ctx = ctx.clone();
            item_ctx.callout = Some(callout_id);
            item_ctx.extra_left = ctx.extra_left + 48.0;
            item_ctx.extra_right = ctx.extra_right + 16.0;
            let mut head_item = empty_block(
                DisplayKind::CalloutHead,
                top,
                leaf(indices, PlacePath::Text),
                false,
            );
            head_item.text = title;
            fill(&mut head_item, &item_ctx, ctx.marker.clone(), meta);
            head_item.callout_kind = Some(kind);
            stamp(&mut head_item);
            out.push(head_item);
            let head_pos = out.len() - 1;
            let mut marker: Option<Marker> = None;
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                let mut child_ctx = item_ctx.clone();
                child_ctx.marker = marker.take();
                walk(child, top, indices, child_ctx, meta, out);
                indices.pop();
            }
            if out.len() > head_pos
                && let Some(last) = out.last_mut()
            {
                last.callout_last = true;
            }
        }
        BlockKind::Blockquote { callout: None } => {
            let mut quote_ctx = ctx.clone();
            quote_ctx.quotes.push(block.id);
            let mut marker = ctx.marker.clone();
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                let mut child_ctx = quote_ctx.clone();
                child_ctx.marker = marker.take();
                walk(child, top, indices, child_ctx, meta, out);
                indices.pop();
            }
        }
        BlockKind::FootnoteDefinition { identifier, .. } => {
            let number = meta.footnote_numbers.get(identifier).copied();
            let mut head = empty_block(
                DisplayKind::FootnoteHead,
                top,
                leaf(indices, PlacePath::Text),
                false,
            );
            let backlinks = number
                .and_then(|number| meta.footnote_backlinks.get(&number).copied())
                .unwrap_or(0);
            head.text = number.map_or_else(String::new, |number| {
                format!("{number}{}", "↩".repeat(backlinks))
            });
            head.footnote_backlinks = backlinks;
            fill(&mut head, &ctx, ctx.marker.clone(), meta);
            stamp(&mut head);
            out.push(head);
            let mut body_ctx = ctx.clone();
            body_ctx.extra_left = ctx.extra_left + 36.0;
            body_ctx.marker = None;
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                walk(child, top, indices, body_ctx.clone(), meta, out);
                indices.pop();
            }
        }
        BlockKind::Frontmatter { raw } => {
            let mut item = empty_block(
                DisplayKind::Frontmatter,
                top,
                leaf(indices, PlacePath::Text),
                false,
            );
            item.text = super::display_meta::frontmatter_summary(raw);
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
            stamp(&mut item);
            out.push(item);
        }
        BlockKind::Definition { .. } => {}
        BlockKind::ThematicBreak => {
            let mut item = empty_block(
                DisplayKind::ThematicBreak,
                top,
                leaf(indices, PlacePath::Text),
                false,
            );
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
            stamp(&mut item);
            out.push(item);
        }
        BlockKind::Raw { raw } => {
            let mut item =
                empty_block(DisplayKind::Raw, top, leaf(indices, PlacePath::Text), false);
            item.text = raw.clone();
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
            stamp(&mut item);
            out.push(item);
        }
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
        top_first: false,
        first_doc: false,
        task_done: false,
        callout: None,
        callout_last: false,
        callout_kind: None,
        extra_left: 0.0,
        extra_right: 0.0,
        quotes: Vec::new(),
        footnote_backlinks: 0,
        footnote_refs: HashMap::new(),
        key: 0,
        rev: 0,
    }
}

/// 整段仅一个行内图片对象（或可解析定义的引用图）时返回图片元信息。
fn image_meta(text: &RichText, defs: &HashMap<String, String>) -> Option<ImageMeta> {
    if !text.text.starts_with(OBJECT_CHAR) || text.text.chars().count() != 1 {
        return None;
    }
    let run = text.runs.iter().find(|run| {
        matches!(
            run.marks.inline,
            Some(InlineObject::Image { .. } | InlineObject::ImageRef { .. })
        )
    })?;
    match &run.marks.inline {
        Some(InlineObject::Image { url, alt, .. }) => Some(ImageMeta {
            url: url.clone(),
            alt: alt.clone(),
        }),
        Some(InlineObject::ImageRef {
            identifier, alt, ..
        }) => {
            let url = defs
                .get(&super::display_meta::normalize_label(identifier))?
                .clone();
            Some(ImageMeta {
                url,
                alt: alt.clone(),
            })
        }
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

fn callout_kind_code(kind: CalloutKind) -> u8 {
    match kind {
        CalloutKind::Note => 1,
        CalloutKind::Tip => 2,
        CalloutKind::Important => 3,
        CalloutKind::Warning => 4,
        CalloutKind::Caution => 5,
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
    item.task_done.hash(&mut revision);
    item.extra_left.to_bits().hash(&mut revision);
    item.extra_right.to_bits().hash(&mut revision);
    item.callout_kind.map(callout_kind_code).hash(&mut revision);
    item.first_doc.hash(&mut revision);
    if !item.footnote_refs.is_empty() {
        let mut refs: Vec<(&String, &u32)> = item.footnote_refs.iter().collect();
        refs.sort_by(|a, b| a.0.cmp(b.0));
        refs.hash(&mut revision);
    }
    item.rev = revision.finish();
}
