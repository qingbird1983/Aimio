//! 块切分：把文档切成翻译单元（可翻译叶子块 + 原样保留块）。

use std::ops::Range;

use aimio_markdown::document::parse_head;
use aimio_markdown::parse::{Document, Node, NodeKind};

use crate::key::content_key;

/// 翻译单元种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    Paragraph,
    Heading,
    /// 整张表格：按单元格切分会让对照视图与导出无法拼回合法表格（管道符与对齐行会断）。
    Table,
    /// 原样保留、不送译（代码块 / 数学 / HTML / 分隔线 / 链接定义）。
    Verbatim,
}

impl UnitKind {
    /// 是否需要翻译。
    pub fn is_translatable(self) -> bool {
        !matches!(self, UnitKind::Verbatim)
    }
}

/// 一个翻译单元：原文切片 + 内容哈希键 + 原文范围。
///
/// 单元按原文顺序排列，覆盖文档里除块间空行外的全部内容——渲染对照视图与导出译文时
/// 按顺序拼接即可重建文档。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationUnit {
    kind: UnitKind,
    range: Range<usize>,
    source: String,
    key: String,
}

impl TranslationUnit {
    /// 单元种类。
    pub fn kind(&self) -> UnitKind {
        self.kind
    }

    /// 单元在原文中的字节范围（左闭右开）。
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// 原文切片（块级源码，含 Markdown 标记）。
    pub fn source(&self) -> &str {
        &self.source
    }

    /// 内容哈希键——译文缓存的键。
    pub fn key(&self) -> &str {
        &self.key
    }

    /// 是否需要翻译。
    pub fn is_translatable(&self) -> bool {
        self.kind.is_translatable()
    }
}

/// 把文档切成翻译单元，按原文顺序。
pub fn split_units(doc: &Document) -> Vec<TranslationUnit> {
    let mut units = Vec::new();
    for block in doc.blocks() {
        collect(block, doc, &mut units);
    }
    units
}

fn collect(node: &Node, doc: &Document, out: &mut Vec<TranslationUnit>) {
    let kind = match node.kind() {
        NodeKind::Paragraph => Some(UnitKind::Paragraph),
        NodeKind::Heading { .. } => Some(UnitKind::Heading),
        NodeKind::Table { .. } => Some(UnitKind::Table),
        // 容器：递归到叶子块。Callout 首行按 importer 同口径剥离（不送译），
        // 否则头行会成为多出的 Paragraph 单元，导致后续译文整段错位（审计 45·4）。
        NodeKind::Blockquote => {
            if let Some(head) = callout_head_info(doc.slice(node), node.range().start) {
                collect_callout_children(node, doc, &head, out);
            } else {
                for child in node.children() {
                    collect(child, doc, out);
                }
            }
            None
        }
        NodeKind::Root
        | NodeKind::List { .. }
        | NodeKind::ListItem { .. }
        | NodeKind::FootnoteDefinition { .. } => {
            for child in node.children() {
                collect(child, doc, out);
            }
            None
        }
        // 原样保留：代码、公式、HTML、分隔线、链接定义、文首元数据都不能被翻译改写。
        NodeKind::Code { .. }
        | NodeKind::Yaml { .. }
        | NodeKind::Math { .. }
        | NodeKind::Html { .. }
        | NodeKind::ThematicBreak
        | NodeKind::Definition { .. }
        | NodeKind::Other => Some(UnitKind::Verbatim),
        // 行内节点与表格内部节点（行 / 单元格）不单独成单元：表格整体是一个单元。
        _ => None,
    };
    if let Some(kind) = kind {
        push_unit(kind, node.range(), doc.source(), out);
    }
}

fn push_unit(kind: UnitKind, range: Range<usize>, source: &str, out: &mut Vec<TranslationUnit>) {
    let Some(source) = source.get(range.clone()) else {
        return;
    };
    let source = source.to_owned();
    let key = content_key(&source);
    out.push(TranslationUnit {
        kind,
        range,
        source,
        key,
    });
}

/// `callout_head` 同口径的头行/正文边界（绝对源偏移）。
struct CalloutHeadInfo {
    /// 头行（去掉引用前缀）内容区间。
    line_start: usize,
    line_end: usize,
    /// 正文第一行非空内容起点（无正文为 `None`）。
    body_start: Option<usize>,
    /// 正文最后一行非空内容终点。
    body_end: usize,
}

fn strip_quote(line: &str) -> &str {
    let trimmed = line.trim_start_matches(' ');
    match trimmed.strip_prefix('>') {
        Some(rest) => rest.strip_prefix(' ').unwrap_or(rest),
        None => line,
    }
}

/// 识别引用首行的 callout 头（与 `document::import` 同口径：跳过前置空行、去引用前缀、
/// `parse_head` 校验）；非 callout 返回 `None`。
fn callout_head_info(raw: &str, base: usize) -> Option<CalloutHeadInfo> {
    let mut head: Option<(usize, usize)> = None;
    let mut body_lines: Vec<(usize, usize, bool)> = Vec::new();
    let mut seg_start = 0usize;
    for segment in raw.split('\n') {
        let line = segment.strip_suffix('\r').unwrap_or(segment);
        let stripped = strip_quote(line);
        let content_start = base + seg_start + (line.len() - stripped.len());
        let content_end = base + seg_start + line.len();
        seg_start += segment.len() + 1;
        if head.is_none() {
            if stripped.trim().is_empty() {
                continue;
            }
            parse_head(stripped.trim_start())?;
            head = Some((content_start, content_end));
            continue;
        }
        body_lines.push((content_start, content_end, stripped.trim().is_empty()));
    }
    let (line_start, line_end) = head?;
    let first = body_lines.iter().position(|(_, _, empty)| !*empty);
    let last = body_lines.iter().rposition(|(_, _, empty)| !*empty);
    let (body_start, body_end) = match (first, last) {
        (Some(first), Some(last)) => (Some(body_lines[first].0), body_lines[last].1),
        _ => (None, line_end),
    };
    Some(CalloutHeadInfo {
        line_start,
        line_end,
        body_start,
        body_end,
    })
}

fn collect_callout_children(
    node: &Node,
    doc: &Document,
    head: &CalloutHeadInfo,
    out: &mut Vec<TranslationUnit>,
) {
    for child in node.children() {
        let range = child.range();
        // 与头行重叠的子块：独占头行→跳过（保留为原文间隙）；头行+正文同段→
        // 截掉头行只把正文部分作为单元（importer 会把正文重新解析为独立子块）。
        if range.start < head.line_end && range.end > head.line_start {
            if matches!(child.kind(), NodeKind::Paragraph)
                && let Some(body_start) = head.body_start
            {
                let start = body_start.max(range.start);
                let end = range.end.min(head.body_end);
                if start < end {
                    push_unit(UnitKind::Paragraph, start..end, doc.source(), out);
                }
            }
            continue;
        }
        collect(child, doc, out);
    }
}
