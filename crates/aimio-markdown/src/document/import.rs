//! 富模型导入：复用 `parse` 的 AST（markdown-rs）与原文字节范围，不自建解析器。
//!
//! 每个顶层块记录原文范围；嵌套子块也按 AST 递归转换。callout 引用按现有预览同一口径
//! 拆出首行头与正文（正文重新解析为子块），callout 头原样保存在 `CalloutHead::raw`。

use crate::parse::{Align as MdAlign, Document, Node, NodeKind, ParseError};

use crate::document::callout::parse_head;
use crate::document::model::*;
use crate::document::source_map::SourceMapBuilder;

use super::import_inline::{
    LineBase, SourceBase, inline_children, inline_children_mapped, is_br_tag, object,
};
/// 解析 Markdown 原文并导入富文档。
pub fn import(source: &str) -> Result<RichDoc, ParseError> {
    let doc = Document::parse(source)?;
    import_document(&doc, source)
}

/// 复用已解析的 AST 导入富文档（宿主已持有 `Document` 时避免重复解析）。
pub fn import_document(doc: &Document, source: &str) -> Result<RichDoc, ParseError> {
    let mut next_id = 1u64;
    let mut maps = SourceMapBuilder::default();
    let mut blocks = Vec::with_capacity(doc.blocks().len());
    for node in doc.blocks() {
        blocks.push(convert_block(
            node,
            doc,
            &mut next_id,
            &mut maps,
            SourceBase::linear(0),
            true,
        )?);
    }
    let mut rich = RichDoc::new(blocks, source.to_owned());
    let map = maps.finish(&rich.blocks);
    rich.set_source_map(map);
    Ok(rich)
}

fn convert_block(
    node: &Node,
    doc: &Document,
    next_id: &mut u64,
    maps: &mut SourceMapBuilder,
    base: SourceBase,
    record: bool,
) -> Result<Block, ParseError> {
    let id = *next_id;
    *next_id += 1;
    let (kind, text, children) = match node.kind() {
        NodeKind::Paragraph => match single_image_child(node) {
            true => {
                if record {
                    maps.record_source_block(
                        id,
                        base.map(node.range().start)..base.map(node.range().end),
                    );
                }
                (
                    BlockKind::Image {
                        source: raw_slice(doc, node),
                    },
                    RichText::default(),
                    Vec::new(),
                )
            }
            false => (
                BlockKind::Paragraph,
                inline_children_mapped(
                    node,
                    doc,
                    Marks::default(),
                    record.then_some((maps, id, None, base.clone())),
                ),
                Vec::new(),
            ),
        },
        NodeKind::Heading { depth } => (
            BlockKind::Heading { level: *depth },
            inline_children_mapped(
                node,
                doc,
                Marks::default(),
                record.then_some((maps, id, None, base.clone())),
            ),
            Vec::new(),
        ),
        NodeKind::Blockquote => match callout_head(doc.slice(node)) {
            Some((head, body, mut body_lines)) => {
                let node_base = base.map(node.range().start);
                for line in &mut body_lines {
                    line.orig_start += node_base;
                }
                let body_doc = Document::parse(&body)?;
                let body_base = SourceBase::lines(body_lines);
                let mut children = Vec::new();
                for child in body_doc.blocks() {
                    children.push(convert_block(
                        child,
                        &body_doc,
                        next_id,
                        maps,
                        body_base.clone(),
                        record,
                    )?);
                }
                (
                    BlockKind::Blockquote {
                        callout: Some(head),
                    },
                    RichText::default(),
                    children,
                )
            }
            None => (
                BlockKind::Blockquote { callout: None },
                RichText::default(),
                convert_children(node, doc, next_id, maps, base.clone(), record)?,
            ),
        },
        NodeKind::List { ordered, start, .. } => (
            BlockKind::List {
                ordered: *ordered,
                start: *start,
            },
            RichText::default(),
            convert_children(node, doc, next_id, maps, base.clone(), record)?,
        ),
        NodeKind::ListItem { checked, .. } => (
            BlockKind::ListItem { checked: *checked },
            RichText::default(),
            convert_children(node, doc, next_id, maps, base.clone(), record)?,
        ),
        NodeKind::Code { lang, value } => {
            if record {
                let raw_start = node.range().start;
                let base = base.clone();
                let raw = doc.slice(node);
                // 跳过首行围栏（语言名可能与内容相同；从内容区起找 value）。
                let search_from = raw.find('\n').map_or(0, |end| end + 1);
                maps.record_embedded(id, None, 0, search_from, raw, value, &|offset| {
                    base.map(raw_start + offset)
                });
            }
            (
                BlockKind::CodeBlock { lang: lang.clone() },
                RichText::plain(value.as_str()),
                Vec::new(),
            )
        }
        NodeKind::Math { value } => {
            if record {
                let raw_start = node.range().start;
                let base = base.clone();
                maps.record_embedded(id, None, 0, 0, doc.slice(node), value, &|offset| {
                    base.map(raw_start + offset)
                });
            }
            (
                BlockKind::MathBlock { tex: value.clone() },
                RichText::default(),
                Vec::new(),
            )
        }
        NodeKind::Yaml { .. } => {
            if record {
                maps.record_source_block(
                    id,
                    base.map(node.range().start)..base.map(node.range().end),
                );
            }
            (
                BlockKind::Frontmatter {
                    raw: raw_slice(doc, node),
                },
                RichText::default(),
                Vec::new(),
            )
        }
        NodeKind::ThematicBreak => (BlockKind::ThematicBreak, RichText::default(), Vec::new()),
        NodeKind::Html { .. } => {
            let raw = raw_slice(doc, node);
            // 独占一块的 `<br>` 是「仅含硬换行的段落」的规范序列化形式，还原为可编辑段落。
            if is_br_tag(&raw) {
                if record {
                    maps.record_object(
                        id,
                        None,
                        0,
                        base.map(node.range().start)..base.map(node.range().end),
                    );
                }
                let mut text = RichText::default();
                object(
                    &mut text,
                    Marks::default(),
                    InlineObject::Break { hard: true },
                );
                (BlockKind::Paragraph, text, Vec::new())
            } else {
                if record {
                    maps.record_source_block(
                        id,
                        base.map(node.range().start)..base.map(node.range().end),
                    );
                }
                (
                    BlockKind::HtmlBlock { raw },
                    RichText::default(),
                    Vec::new(),
                )
            }
        }
        NodeKind::Table { align } => (
            convert_table(align, node, doc, maps, id, base.clone(), record),
            RichText::default(),
            Vec::new(),
        ),
        NodeKind::FootnoteDefinition { identifier, label } => (
            BlockKind::FootnoteDefinition {
                identifier: identifier.clone(),
                label: label.clone(),
            },
            RichText::default(),
            convert_children(node, doc, next_id, maps, base.clone(), record)?,
        ),
        NodeKind::Definition { .. } => {
            if record {
                maps.record_source_block(
                    id,
                    base.map(node.range().start)..base.map(node.range().end),
                );
            }
            (
                BlockKind::Definition {
                    raw: raw_slice(doc, node),
                },
                RichText::default(),
                Vec::new(),
            )
        }
        // 未建模/未知块兜底保留原文，不丢内容。
        _ => {
            if record {
                maps.record_source_block(
                    id,
                    base.map(node.range().start)..base.map(node.range().end),
                );
            }
            (
                BlockKind::Raw {
                    raw: raw_slice(doc, node),
                },
                RichText::default(),
                Vec::new(),
            )
        }
    };
    let mut block = Block::new(kind, text, children);
    block.id = id;
    block.source = node.range();

    // 空任务标记 `- [ ]` / `- [x]` 在 GFM AST 里会退化成正文字面量；按勾选态归一为可编辑空任务项。
    if matches!(node.kind(), NodeKind::ListItem { checked: None, .. })
        && block.children.len() == 1
        && matches!(block.children[0].kind, BlockKind::Paragraph)
        && let Some(para_node) = node.children().first()
    {
        let raw = doc
            .source()
            .get(para_node.range())
            .unwrap_or_default()
            .trim();
        let flag = match raw {
            "[ ]" => Some(false),
            "[x]" | "[X]" => Some(true),
            _ => None,
        };
        if let Some(flag) = flag
            && block.children[0].text.text == raw
            && block.children[0]
                .text
                .runs
                .iter()
                .all(|run| run.marks.is_plain())
        {
            block.kind = BlockKind::ListItem {
                checked: Some(flag),
            };
            block.children[0].text = RichText::default();
        }
    }

    // 容器块（引用/列表项/脚注定义）统一带一个可编辑空段落子块：空块规范化表示，
    // 序列化忽略空段、重导入仍归一（编辑期光标有落点）。
    if matches!(
        block.kind,
        BlockKind::Blockquote { .. }
            | BlockKind::ListItem { .. }
            | BlockKind::FootnoteDefinition { .. }
    ) && block.children.is_empty()
    {
        let child_id = *next_id;
        *next_id += 1;
        let mut child = Block::new(BlockKind::Paragraph, RichText::default(), Vec::new());
        child.id = child_id;
        block.children.push(child);
    }
    // 归一修改了块/子块后刷新 origin_hash（不变量要求一致）。
    for child in &mut block.children {
        if child.origin_hash != semantic_hash(child) {
            child.origin_hash = semantic_hash(child);
        }
    }
    block.origin_hash = semantic_hash(&block);
    Ok(block)
}

fn convert_children(
    node: &Node,
    doc: &Document,
    next_id: &mut u64,
    maps: &mut SourceMapBuilder,
    base: SourceBase,
    record: bool,
) -> Result<Vec<Block>, ParseError> {
    let mut children = Vec::with_capacity(node.children().len());
    for child in node.children() {
        children.push(convert_block(
            child,
            doc,
            next_id,
            maps,
            base.clone(),
            record,
        )?);
    }
    Ok(children)
}

fn raw_slice(doc: &Document, node: &Node) -> String {
    doc.source()
        .get(node.range())
        .unwrap_or_default()
        .to_owned()
}

/// 段落仅含单个图片/图片引用节点 → 视为独占图片块（可编辑源码）。
fn single_image_child(node: &Node) -> bool {
    let mut children = node.children().iter();
    let Some(only) = children.next() else {
        return false;
    };
    if children.next().is_some() {
        return false;
    }
    matches!(
        only.kind(),
        NodeKind::Image { .. } | NodeKind::ImageReference { .. }
    )
}

/// 把一段 Markdown 行内文本（翻译片段/行内提示）解析为 `RichText`：按块顺序合并，
/// 块间插入硬换行对象；不改变宿主块结构。解析失败按纯文本保留。
pub fn import_inline(source: &str) -> RichText {
    match Document::parse(source) {
        Ok(doc) => {
            let mut out = RichText::default();
            for (index, node) in doc.blocks().iter().enumerate() {
                if index > 0 {
                    object(
                        &mut out,
                        Marks::default(),
                        InlineObject::Break { hard: true },
                    );
                }
                match node.kind() {
                    NodeKind::Paragraph | NodeKind::Heading { .. } => {
                        out.append(inline_children(node, &doc, Marks::default()));
                    }
                    _ => out.push(doc.slice(node), Marks::default()),
                }
            }
            out
        }
        Err(_) => RichText::plain(source),
    }
}

/// 把译文 Markdown 中的首张表格解析为 `(表头, 数据行)` 单元内容；无表格返回 `None`。
pub fn import_table_cells(source: &str) -> Option<(Vec<RichText>, Vec<Vec<RichText>>)> {
    let doc = import(source).ok()?;
    doc.blocks.into_iter().find_map(|block| match block.kind {
        BlockKind::Table { header, rows, .. } => Some((header, rows)),
        _ => None,
    })
}

fn convert_table(
    align: &[MdAlign],
    node: &Node,
    doc: &Document,
    maps: &mut SourceMapBuilder,
    id: BlockId,
    base: SourceBase,
    record: bool,
) -> BlockKind {
    let mut rows_nodes = node.children().iter();
    let mut header = Vec::new();
    let mut rows = Vec::new();
    if let Some(first) = rows_nodes.next() {
        header = first
            .children()
            .iter()
            .enumerate()
            .map(|(col, cell)| {
                let text = inline_children_mapped(
                    cell,
                    doc,
                    Marks::default(),
                    record.then_some((&mut *maps, id, Some(col as u32), base.clone())),
                );
                if record && text.text.is_empty() {
                    maps.record_empty_leaf(id, Some(col as u32), base.map(cell.range().start));
                }
                text
            })
            .collect();
        let cols = header.len();
        let mut normalized_align: Vec<Align> =
            align.iter().take(cols).map(|a| convert_align(*a)).collect();
        while normalized_align.len() < cols {
            normalized_align.push(Align::None);
        }
        for (row_index, row) in rows_nodes.enumerate() {
            let mut cells: Vec<RichText> = row
                .children()
                .iter()
                .take(cols)
                .enumerate()
                .map(|(col, cell)| {
                    let cell_index = ((row_index + 1) * cols + col) as u32;
                    let text = inline_children_mapped(
                        cell,
                        doc,
                        Marks::default(),
                        record.then_some((&mut *maps, id, Some(cell_index), base.clone())),
                    );
                    if record && text.text.is_empty() {
                        maps.record_empty_leaf(id, Some(cell_index), base.map(cell.range().start));
                    }
                    text
                })
                .collect();
            while cells.len() < cols {
                cells.push(RichText::default());
            }
            rows.push(cells);
        }
        return BlockKind::Table {
            align: normalized_align,
            header,
            rows,
        };
    }
    BlockKind::Table {
        align: Vec::new(),
        header,
        rows,
    }
}

fn convert_align(align: MdAlign) -> Align {
    match align {
        MdAlign::Left => Align::Left,
        MdAlign::Right => Align::Right,
        MdAlign::Center => Align::Center,
        MdAlign::None => Align::None,
    }
}

/// 把行内子树摊平成扁平文本 + 样式 runs。
/// 去引用前缀：最多 3 个前导空格 + `>` + 可选一个空格。
fn strip_quote(line: &str) -> &str {
    let trimmed = line.trim_start_matches(' ');
    match trimmed.strip_prefix('>') {
        Some(rest) => rest.strip_prefix(' ').unwrap_or(rest),
        None => line,
    }
}

/// 按预览 callout 同一口径识别引用首行与正文（正文保留行间空行，去掉首尾空行）；
/// 同时返回正文行到原文行偏移的映射（`SourceMap` 用）。
fn callout_head(raw: &str) -> Option<(CalloutHead, String, Vec<LineBase>)> {
    let lines = raw_lines_with_offsets(raw);
    let mut index = 0usize;
    let first = loop {
        let (_, line) = *lines.get(index)?;
        let stripped = strip_quote(line);
        if !stripped.trim().is_empty() {
            break stripped;
        }
        index += 1;
    };
    let trimmed = first.trim_start();
    // 头行类型识别与 document/callout.rs parse_head 同口径（此处只判合法性，标题不用）。
    parse_head(trimmed)?;
    let body_candidates: Vec<(usize, usize, &str)> = lines[index + 1..]
        .iter()
        .map(|&(offset, line)| {
            let stripped = strip_quote(line);
            (offset, line.len() - stripped.len(), stripped)
        })
        .collect();
    let start = body_candidates
        .iter()
        .position(|(_, _, line)| !line.trim().is_empty())
        .unwrap_or(body_candidates.len());
    let end = body_candidates
        .iter()
        .rposition(|(_, _, line)| !line.trim().is_empty())
        .map_or(start, |last| last + 1);
    let mut body = String::new();
    let mut bases = Vec::with_capacity(end.saturating_sub(start));
    for (i, &(offset, prefix, line)) in body_candidates[start..end].iter().enumerate() {
        if i > 0 {
            body.push('\n');
        }
        bases.push(LineBase {
            body_start: body.len(),
            orig_start: offset + prefix,
            len: line.len(),
        });
        body.push_str(line);
    }
    Some((
        CalloutHead {
            raw: trimmed.to_owned(),
        },
        body,
        bases,
    ))
}

/// 原文按行切分并带行起始偏移（与 `str::lines` 同口径，不含行尾换行）。
fn raw_lines_with_offsets(raw: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for part in raw.split_inclusive('\n') {
        let line = part.strip_suffix('\n').unwrap_or(part);
        let line = line.strip_suffix('\r').unwrap_or(line);
        out.push((start, line));
        start += part.len();
    }
    out
}
