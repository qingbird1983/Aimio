//! 富文档 → 展示项遍历（Phase-12 M4b）：块树摊平为核心展示项。

use std::collections::{HashMap, HashSet};

use crate::document::Align;
use crate::document::meta::{DocMeta, frontmatter_summary, image_meta, image_source_meta};
use crate::document::{Block, BlockId, BlockKind, OBJECT_CHAR, PlacePath};
use crate::ports::Localizer;
use crate::typeset::list::ordered_label;

use super::display::{DisplayBlock, DisplayKind, Marker, SourceKind, TableCellMeta, callout_meta};
use super::stamp::stamp as stamp_item;

#[derive(Clone, Default)]
pub(super) struct WalkCtx {
    own_id: BlockId,
    list_depth: usize,
    marker: Option<Marker>,
    task_done: bool,
    callout: Option<BlockId>,
    extra_left: f32,
    extra_right: f32,
    quotes: Vec<BlockId>,
}

fn fill(item: &mut DisplayBlock, ctx: &WalkCtx, marker: Option<Marker>, meta: &DocMeta) {
    item.own_id = ctx.own_id;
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

#[allow(clippy::too_many_arguments)]
pub(super) fn walk(
    block: &Block,
    top: BlockId,
    indices: &mut Vec<u32>,
    ctx: WalkCtx,
    meta: &DocMeta,
    out: &mut Vec<DisplayBlock>,
    expanded_frontmatter: &HashSet<BlockId>,
    localizer: &dyn Localizer,
) {
    let mut ctx = ctx;
    ctx.own_id = block.id;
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
            stamp_item(&mut item);
            out.push(item);
        }
        BlockKind::CodeBlock { lang } => {
            let mut item =
                empty_block(DisplayKind::Code, top, leaf(indices, PlacePath::Text), true);
            item.text = block.text.text.clone();
            item.runs = block.text.runs.clone();
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
            item.code_lang = lang.clone();
            stamp_item(&mut item);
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
            stamp_item(&mut item);
            out.push(item);
        }
        BlockKind::Image { source } => {
            let mut item = empty_block(
                DisplayKind::Source(SourceKind::Image),
                top,
                leaf(indices, PlacePath::Text),
                true,
            );
            item.text = source.clone();
            item.image = image_source_meta(source, &meta.definitions);
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
            stamp_item(&mut item);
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
            stamp_item(&mut item);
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
                stamp_item(&mut raw);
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
                        stamp_item(&mut item);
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
                        label: ordered_label(start.unwrap_or(1) + index as u32, ctx.list_depth),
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
                        stamp_item(&mut raw);
                        out.push(raw);
                    } else {
                        let mut marker = Some(marker);
                        for (child_index, child) in item_block.children.iter().enumerate() {
                            indices.push(child_index as u32);
                            let mut child_ctx = item_ctx.clone();
                            child_ctx.marker = marker.take();
                            walk(
                                child,
                                top,
                                indices,
                                child_ctx,
                                meta,
                                out,
                                expanded_frontmatter,
                                localizer,
                            );
                            indices.pop();
                        }
                    }
                } else {
                    let mut child_ctx = item_ctx;
                    child_ctx.marker = Some(marker);
                    walk(
                        item_block,
                        top,
                        indices,
                        child_ctx,
                        meta,
                        out,
                        expanded_frontmatter,
                        localizer,
                    );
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
                walk(
                    child,
                    top,
                    indices,
                    child_ctx,
                    meta,
                    out,
                    expanded_frontmatter,
                    localizer,
                );
                indices.pop();
            }
        }
        BlockKind::Blockquote {
            callout: Some(head),
        } => {
            let (kind, title) = callout_meta(&head.raw, localizer);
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
            stamp_item(&mut head_item);
            out.push(head_item);
            let head_pos = out.len() - 1;
            let mut marker: Option<Marker> = None;
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                let mut child_ctx = item_ctx.clone();
                child_ctx.marker = marker.take();
                walk(
                    child,
                    top,
                    indices,
                    child_ctx,
                    meta,
                    out,
                    expanded_frontmatter,
                    localizer,
                );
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
                walk(
                    child,
                    top,
                    indices,
                    child_ctx,
                    meta,
                    out,
                    expanded_frontmatter,
                    localizer,
                );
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
            stamp_item(&mut head);
            out.push(head);
            let mut body_ctx = ctx.clone();
            body_ctx.extra_left = ctx.extra_left + 36.0;
            body_ctx.marker = None;
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                walk(
                    child,
                    top,
                    indices,
                    body_ctx.clone(),
                    meta,
                    out,
                    expanded_frontmatter,
                    localizer,
                );
                indices.pop();
            }
        }
        BlockKind::Frontmatter { raw } => {
            let expanded = expanded_frontmatter.contains(&block.id);
            let kind = if expanded {
                DisplayKind::Source(SourceKind::Frontmatter)
            } else {
                DisplayKind::Frontmatter
            };
            let mut item = empty_block(kind, top, leaf(indices, PlacePath::Text), expanded);
            item.text = if expanded {
                raw.clone()
            } else {
                frontmatter_summary(raw)
            };
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
            stamp_item(&mut item);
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
            stamp_item(&mut item);
            out.push(item);
        }
        BlockKind::Raw { raw } => {
            let mut item =
                empty_block(DisplayKind::Raw, top, leaf(indices, PlacePath::Text), false);
            item.text = raw.clone();
            fill(&mut item, &ctx, ctx.marker.clone(), meta);
            stamp_item(&mut item);
            out.push(item);
        }
    }
}

pub(super) fn empty_block(
    kind: DisplayKind,
    id: BlockId,
    path: PlacePath,
    editable: bool,
) -> DisplayBlock {
    DisplayBlock {
        id,
        own_id: 0,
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
        markup: Vec::new(),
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
