//! 富模型导入：复用 `parse` 的 AST（markdown-rs）与原文字节范围，不自建解析器。
//!
//! 每个顶层块记录原文范围；嵌套子块也按 AST 递归转换。callout 引用按现有预览同一口径
//! 拆出首行头与正文（正文重新解析为子块），callout 头原样保存在 `CalloutHead::raw`。

use crate::parse::{Align as MdAlign, Document, Node, NodeKind, ParseError};

use crate::document::callout::parse_head;
use crate::document::model::*;
use crate::document::source_map::SourceMapBuilder;

use super::import_inline::{inline_children, inline_children_mapped, is_br_tag, object};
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
        blocks.push(convert_block(node, doc, &mut next_id, &mut maps, 0, true)?);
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
    base: usize,
    record: bool,
) -> Result<Block, ParseError> {
    let id = *next_id;
    *next_id += 1;
    let (kind, text, children) = match node.kind() {
        NodeKind::Paragraph => match single_image_child(node) {
            true => (
                BlockKind::Image {
                    source: raw_slice(doc, node),
                },
                RichText::default(),
                Vec::new(),
            ),
            false => (
                BlockKind::Paragraph,
                inline_children_mapped(
                    node,
                    doc,
                    Marks::default(),
                    record.then_some((maps, id, None, base)),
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
                record.then_some((maps, id, None, base)),
            ),
            Vec::new(),
        ),
        NodeKind::Blockquote => match callout_head(doc.slice(node)) {
            Some((head, body)) => {
                let body_doc = Document::parse(&body)?;
                let mut children = Vec::new();
                for child in body_doc.blocks() {
                    children.push(convert_block(child, &body_doc, next_id, maps, 0, false)?);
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
                convert_children(node, doc, next_id, maps, base, record)?,
            ),
        },
        NodeKind::List { ordered, start, .. } => (
            BlockKind::List {
                ordered: *ordered,
                start: *start,
            },
            RichText::default(),
            convert_children(node, doc, next_id, maps, base, record)?,
        ),
        NodeKind::ListItem { checked, .. } => (
            BlockKind::ListItem { checked: *checked },
            RichText::default(),
            convert_children(node, doc, next_id, maps, base, record)?,
        ),
        NodeKind::Code { lang, value } => {
            if record {
                maps.record_embedded(
                    id,
                    None,
                    0,
                    base + node.range().start,
                    doc.slice(node),
                    value,
                );
            }
            (
                BlockKind::CodeBlock { lang: lang.clone() },
                RichText::plain(value.as_str()),
                Vec::new(),
            )
        }
        NodeKind::Math { value } => (
            BlockKind::MathBlock { tex: value.clone() },
            RichText::default(),
            Vec::new(),
        ),
        NodeKind::Yaml { .. } => (
            BlockKind::Frontmatter {
                raw: raw_slice(doc, node),
            },
            RichText::default(),
            Vec::new(),
        ),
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
                        base + node.range().start..base + node.range().end,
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
                (
                    BlockKind::HtmlBlock { raw },
                    RichText::default(),
                    Vec::new(),
                )
            }
        }
        NodeKind::Table { align } => (
            convert_table(align, node, doc, maps, id, base, record),
            RichText::default(),
            Vec::new(),
        ),
        NodeKind::FootnoteDefinition { identifier, label } => (
            BlockKind::FootnoteDefinition {
                identifier: identifier.clone(),
                label: label.clone(),
            },
            RichText::default(),
            convert_children(node, doc, next_id, maps, base, record)?,
        ),
        NodeKind::Definition { .. } => (
            BlockKind::Definition {
                raw: raw_slice(doc, node),
            },
            RichText::default(),
            Vec::new(),
        ),
        // 未建模/未知块兜底保留原文，不丢内容。
        _ => (
            BlockKind::Raw {
                raw: raw_slice(doc, node),
            },
            RichText::default(),
            Vec::new(),
        ),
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
    base: usize,
    record: bool,
) -> Result<Vec<Block>, ParseError> {
    let mut children = Vec::with_capacity(node.children().len());
    for child in node.children() {
        children.push(convert_block(child, doc, next_id, maps, base, record)?);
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
    base: usize,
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
                inline_children_mapped(
                    cell,
                    doc,
                    Marks::default(),
                    record.then_some((&mut *maps, id, Some(col as u32), base)),
                )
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
                    inline_children_mapped(
                        cell,
                        doc,
                        Marks::default(),
                        record.then_some((&mut *maps, id, Some(cell_index), base)),
                    )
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

/// 按预览 callout 同一口径识别引用首行与正文（正文保留行间空行，去掉首尾空行）。
fn callout_head(raw: &str) -> Option<(CalloutHead, String)> {
    let mut lines = raw.lines().map(strip_quote).peekable();
    let first = loop {
        match lines.next() {
            Some(line) if line.trim().is_empty() => continue,
            Some(line) => break line,
            None => return None,
        }
    };
    let trimmed = first.trim_start();
    // 头行类型识别与 document/callout.rs parse_head 同口径（此处只判合法性，标题不用）。
    parse_head(trimmed)?;
    let body_lines: Vec<&str> = lines.collect();
    let start = body_lines
        .iter()
        .position(|line| !line.trim().is_empty())
        .unwrap_or(body_lines.len());
    let end = body_lines
        .iter()
        .rposition(|line| !line.trim().is_empty())
        .map_or(start, |last| last + 1);
    let body = body_lines[start..end].join("\n");
    Some((
        CalloutHead {
            raw: trimmed.to_owned(),
        },
        body,
    ))
}
