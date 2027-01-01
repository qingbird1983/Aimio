//! 行内转换与 SourceMap 记录（自 import.rs 拆出守单文件上限）。

use std::rc::Rc;

use crate::parse::{Document, Node, NodeKind};

use crate::document::model::*;
use crate::document::source_map::SourceMapBuilder;

/// 源码基址换算：顶层/普通块为线性偏移；callout 正文按去引用前缀后的行表映射回原文。
#[derive(Clone, Debug)]
pub(super) enum SourceBase {
    Linear(usize),
    Lines(Rc<Vec<LineBase>>),
}

#[derive(Clone, Debug)]
pub(super) struct LineBase {
    pub body_start: usize,
    pub orig_start: usize,
    pub len: usize,
}

impl SourceBase {
    pub(super) fn linear(base: usize) -> Self {
        Self::Linear(base)
    }

    pub(super) fn lines(lines: Vec<LineBase>) -> Self {
        Self::Lines(Rc::new(lines))
    }

    pub(super) fn map(&self, offset: usize) -> usize {
        match self {
            Self::Linear(base) => base.saturating_add(offset),
            Self::Lines(lines) => {
                let Some(line) = lines.iter().rev().find(|line| line.body_start <= offset) else {
                    return lines.first().map_or(0, |line| line.orig_start);
                };
                line.orig_start + (offset.saturating_sub(line.body_start)).min(line.len)
            }
        }
    }
}

struct InlineRec<'a> {
    maps: &'a mut SourceMapBuilder,
    block: BlockId,
    cell: Option<u32>,
    base: SourceBase,
}

pub(super) fn inline_children(node: &Node, doc: &Document, marks: Marks) -> RichText {
    inline_children_mapped(node, doc, marks, None)
}

pub(super) type MapCtx<'a> = (&'a mut SourceMapBuilder, BlockId, Option<u32>, SourceBase);

pub(super) fn inline_children_mapped(
    node: &Node,
    doc: &Document,
    marks: Marks,
    mapped: Option<MapCtx<'_>>,
) -> RichText {
    let mut out = RichText::default();
    let mut rec = mapped.map(|(maps, block, cell, base)| InlineRec {
        maps,
        block,
        cell,
        base,
    });
    append_inline_nodes(node.children(), doc, &marks, &mut out, &mut rec);
    out
}

fn append_inline_nodes(
    nodes: &[Node],
    doc: &Document,
    marks: &Marks,
    out: &mut RichText,
    rec: &mut Option<InlineRec<'_>>,
) {
    let mut index = 0;
    while index < nodes.len() {
        let node = &nodes[index];
        if let NodeKind::Html { value } = node.kind()
            && let Some((tag, false)) = formatting_tag(value)
            && let Some(end) = find_formatting_close(nodes, index + 1, tag)
        {
            let mut next = marks.clone();
            match tag {
                "strong" => next.bold = true,
                "em" => next.italic = true,
                "del" => next.delete = true,
                "mark" => next.highlight = true,
                "sub" => next.sub = true,
                "sup" => next.sup = true,
                _ => {}
            }
            append_inline_nodes(&nodes[index + 1..end], doc, &next, out, rec);
            index = end + 1;
            continue;
        }
        append_inline(node, doc, marks, out, rec);
        index += 1;
    }
}

fn formatting_tag(raw: &str) -> Option<(&'static str, bool)> {
    let trimmed = raw.trim();
    if trimmed.len() < 3 || !trimmed.starts_with('<') || !trimmed.ends_with('>') {
        return None;
    }
    let body = &trimmed[1..trimmed.len() - 1];
    let (closing, name) = match body.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, body),
    };
    let name = name.trim().to_ascii_lowercase();
    let tag = match name.as_str() {
        "strong" | "b" => "strong",
        "em" | "i" => "em",
        "del" | "s" | "strike" => "del",
        "mark" => "mark",
        "sub" => "sub",
        "sup" => "sup",
        _ => return None,
    };
    Some((tag, closing))
}

fn find_formatting_close(nodes: &[Node], start: usize, tag: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, node) in nodes.get(start..)?.iter().enumerate() {
        if let NodeKind::Html { value } = node.kind()
            && let Some((found, closing)) = formatting_tag(value)
            && found == tag
        {
            if closing {
                if depth == 0 {
                    return Some(start + offset);
                }
                depth -= 1;
            } else {
                depth += 1;
            }
        }
    }
    None
}

pub(super) fn object(rich: &mut RichText, mut marks: Marks, object: InlineObject) {
    // 行内对象不携带文本样式位：包住原子对象的粗体/斜体等样式留给定界符内的可见文本；
    // 换行对象不携带链接（链接不跨硬换行序列化）。
    marks.bold = false;
    marks.italic = false;
    marks.delete = false;
    marks.highlight = false;
    marks.code = false;
    marks.sub = false;
    marks.sup = false;
    if !object.allows_link() {
        marks.link = None;
    }
    marks.inline = Some(object);
    rich.push(&OBJECT_CHAR.to_string(), marks);
}

pub(super) fn is_br_tag(raw: &str) -> bool {
    let Some(body) = raw
        .trim()
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
    else {
        return false;
    };
    let body = body.trim().trim_end_matches('/').trim();
    body.eq_ignore_ascii_case("br")
}

fn record_object(node: &Node, out: &RichText, rec: &mut Option<InlineRec<'_>>) {
    if let Some(rec) = rec.as_mut() {
        let range = node.range();
        rec.maps.record_object(
            rec.block,
            rec.cell,
            out.text.len(),
            rec.base.map(range.start)..rec.base.map(range.end),
        );
    }
}

fn append_inline(
    node: &Node,
    doc: &Document,
    marks: &Marks,
    out: &mut RichText,
    rec: &mut Option<InlineRec<'_>>,
) {
    match node.kind() {
        NodeKind::Text { value } => {
            if let Some(r) = rec.as_mut() {
                let raw_start = node.range().start;
                let base = r.base.clone();
                r.maps.record_text(
                    r.block,
                    r.cell,
                    out.text.len(),
                    doc.slice(node),
                    value,
                    &|offset| base.map(raw_start + offset),
                );
            }
            out.push(value, marks.clone());
        }
        NodeKind::Strong => {
            let mut next = marks.clone();
            next.bold = true;
            append_inline_nodes(node.children(), doc, &next, out, rec);
        }
        NodeKind::Emphasis => {
            let mut next = marks.clone();
            next.italic = true;
            append_inline_nodes(node.children(), doc, &next, out, rec);
        }
        NodeKind::Delete => {
            let mut next = marks.clone();
            next.delete = true;
            append_inline_nodes(node.children(), doc, &next, out, rec);
        }
        NodeKind::Highlight => {
            let mut next = marks.clone();
            next.highlight = true;
            append_inline_nodes(node.children(), doc, &next, out, rec);
        }
        NodeKind::Subscript => {
            let mut next = marks.clone();
            next.sub = true;
            append_inline_nodes(node.children(), doc, &next, out, rec);
        }
        NodeKind::Superscript => {
            let mut next = marks.clone();
            next.sup = true;
            append_inline_nodes(node.children(), doc, &next, out, rec);
        }
        NodeKind::InlineCode { value } => {
            if let Some(r) = rec.as_mut() {
                let raw_start = node.range().start;
                let base = r.base.clone();
                r.maps.record_embedded(
                    r.block,
                    r.cell,
                    out.text.len(),
                    0,
                    doc.slice(node),
                    value,
                    &|offset| base.map(raw_start + offset),
                );
            }
            let mut next = marks.clone();
            next.code = true;
            out.push(value, next);
        }
        NodeKind::InlineMath { value } => {
            record_object(node, out, rec);
            object(out, marks.clone(), InlineObject::Math(value.clone()));
        }
        NodeKind::Break => {
            record_object(node, out, rec);
            object(out, marks.clone(), InlineObject::Break { hard: true });
        }
        NodeKind::Link { url, title } => {
            let mut next = marks.clone();
            next.link = Some(LinkTarget::Inline {
                url: url.clone(),
                title: title.clone(),
            });
            append_inline_nodes(node.children(), doc, &next, out, rec);
        }
        NodeKind::Image { alt, url, title } => {
            record_object(node, out, rec);
            object(
                out,
                marks.clone(),
                InlineObject::Image {
                    url: url.clone(),
                    alt: alt.clone(),
                    title: title.clone(),
                },
            );
        }
        NodeKind::LinkReference { identifier, label } => {
            let mut next = marks.clone();
            next.link = Some(LinkTarget::Ref {
                identifier: identifier.clone(),
                label: label.clone(),
            });
            append_inline_nodes(node.children(), doc, &next, out, rec);
        }
        NodeKind::ImageReference {
            identifier,
            label,
            alt,
        } => {
            record_object(node, out, rec);
            object(
                out,
                marks.clone(),
                InlineObject::ImageRef {
                    identifier: identifier.clone(),
                    label: label.clone(),
                    alt: alt.clone(),
                },
            );
        }
        NodeKind::FootnoteReference { identifier, label } => {
            record_object(node, out, rec);
            object(
                out,
                marks.clone(),
                InlineObject::FootnoteRef {
                    identifier: identifier.clone(),
                    label: label.clone(),
                },
            );
        }
        NodeKind::Html { value } => {
            record_object(node, out, rec);
            if is_br_tag(value) {
                object(out, marks.clone(), InlineObject::Break { hard: true });
            } else {
                object(
                    out,
                    marks.clone(),
                    InlineObject::RawHtml { raw: value.clone() },
                );
            }
        }
        // 未知行内节点：原文切片按原始 HTML 对象保留。
        _ => {
            record_object(node, out, rec);
            let raw = doc
                .source()
                .get(node.range())
                .unwrap_or_default()
                .to_owned();
            object(out, marks.clone(), InlineObject::RawHtml { raw });
        }
    }
}
