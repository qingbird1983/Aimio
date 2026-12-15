//! AST 节点与 mdast 转换。

use std::ops::Range;

use markdown::mdast;

/// 表格列的对齐方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Center,
    None,
}

/// 节点种类：块 / 行内 / 样式段，数据随变体携带。
///
/// 建模范围 = CommonMark + GFM（`ParseOptions::gfm()` 开启的构造），
/// 未建模的节点（MDX / frontmatter 等未开启构造）归入 [`NodeKind::Other`]。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    // 块级
    Root,
    Paragraph,
    Heading {
        depth: u8,
    },
    Blockquote,
    List {
        ordered: bool,
        start: Option<u32>,
        spread: bool,
    },
    ListItem {
        checked: Option<bool>,
        spread: bool,
    },
    Code {
        lang: Option<String>,
        value: String,
    },
    /// 文首 YAML frontmatter（`---` 之间的元数据）。
    Yaml {
        value: String,
    },
    /// 预留：`ParseOptions::gfm()` 不构造 math 节点，启用 math 支持时才有值。
    Math {
        value: String,
    },
    ThematicBreak,
    Html {
        value: String,
    },
    Table {
        align: Vec<Align>,
    },
    TableRow,
    TableCell,
    FootnoteDefinition {
        identifier: String,
        label: Option<String>,
    },
    Definition {
        identifier: String,
        label: Option<String>,
        url: String,
        title: Option<String>,
    },

    // 行内与样式段
    Text {
        value: String,
    },
    Strong,
    Emphasis,
    Delete,
    /// `==高亮==` 行内样式段:range 含两侧 `==`,子节点为内容文本。
    Highlight,
    InlineCode {
        value: String,
    },
    /// 预留：`ParseOptions::gfm()` 不构造 inline math 节点，启用 math 支持时才有值。
    InlineMath {
        value: String,
    },
    Break,
    Link {
        url: String,
        title: Option<String>,
    },
    Image {
        alt: String,
        url: String,
        title: Option<String>,
    },
    LinkReference {
        identifier: String,
        label: Option<String>,
    },
    ImageReference {
        identifier: String,
        label: Option<String>,
        alt: String,
    },
    FootnoteReference {
        identifier: String,
        label: Option<String>,
    },

    /// 解析库产出但本 crate 未建模的节点（正常输入不出现）。
    Other,
}

/// AST 节点：种类 + 原文字节范围 + 子节点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    kind: NodeKind,
    range: Range<usize>,
    children: Vec<Node>,
}

impl Node {
    /// 节点种类。
    pub fn kind(&self) -> &NodeKind {
        &self.kind
    }

    /// 节点在原文中的字节范围（左闭右开）。
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// 子节点（叶子节点为空）。
    pub fn children(&self) -> &[Node] {
        &self.children
    }

    /// 把与原文切片一致的 `Text` 里的 `==内容==` 拆成 [`NodeKind::Highlight`] 子节点。
    ///
    /// 只配对同一行内非空标记;未配对、含换行、或原文切片与解析值不一致(转义/实体等)
    /// 一律保持普通文本。所有拆出的节点仍能 `Document::slice` 回原文。
    pub(crate) fn split_highlights(&mut self, source: &str) {
        let mut children = Vec::with_capacity(self.children.len());
        for mut child in self.children.drain(..) {
            child.split_highlights(source);
            if matches!(child.kind, NodeKind::Text { .. }) {
                split_text_node(child, source, &mut children);
            } else {
                children.push(child);
            }
        }
        self.children = children;
    }

    /// 把 mdast 节点转成自有节点；`fallback` 用于解析库未给 position 的节点。
    pub(crate) fn from_mdast(node: mdast::Node, fallback: &Range<usize>, source: &str) -> Self {
        let range = node.position().map_or_else(
            || fallback.clone(),
            |position| clamp(position.start.offset..position.end.offset, source),
        );
        let (kind, children) = match node {
            mdast::Node::Root(x) => (NodeKind::Root, x.children),
            mdast::Node::Paragraph(x) => (NodeKind::Paragraph, x.children),
            mdast::Node::Heading(x) => (NodeKind::Heading { depth: x.depth }, x.children),
            mdast::Node::Blockquote(x) => (NodeKind::Blockquote, x.children),
            mdast::Node::List(x) => (
                NodeKind::List {
                    ordered: x.ordered,
                    start: x.start,
                    spread: x.spread,
                },
                x.children,
            ),
            mdast::Node::ListItem(x) => (
                NodeKind::ListItem {
                    checked: x.checked,
                    spread: x.spread,
                },
                x.children,
            ),
            mdast::Node::Code(x) => (
                NodeKind::Code {
                    lang: x.lang,
                    value: x.value,
                },
                Vec::new(),
            ),
            // 预留：gfm() 不构造 math 节点，此臂当前不可达；启用 math 支持时生效。
            mdast::Node::Math(x) => (NodeKind::Math { value: x.value }, Vec::new()),
            mdast::Node::Yaml(x) => (NodeKind::Yaml { value: x.value }, Vec::new()),
            mdast::Node::ThematicBreak(_) => (NodeKind::ThematicBreak, Vec::new()),
            mdast::Node::Html(x) => (NodeKind::Html { value: x.value }, Vec::new()),
            mdast::Node::Table(x) => (
                NodeKind::Table {
                    align: x.align.into_iter().map(Align::from).collect(),
                },
                x.children,
            ),
            mdast::Node::TableRow(x) => (NodeKind::TableRow, x.children),
            mdast::Node::TableCell(x) => (NodeKind::TableCell, x.children),
            mdast::Node::FootnoteDefinition(x) => (
                NodeKind::FootnoteDefinition {
                    identifier: x.identifier,
                    label: x.label,
                },
                x.children,
            ),
            mdast::Node::Definition(x) => (
                NodeKind::Definition {
                    identifier: x.identifier,
                    label: x.label,
                    url: x.url,
                    title: x.title,
                },
                Vec::new(),
            ),
            mdast::Node::Text(x) => (NodeKind::Text { value: x.value }, Vec::new()),
            mdast::Node::Strong(x) => (NodeKind::Strong, x.children),
            mdast::Node::Emphasis(x) => (NodeKind::Emphasis, x.children),
            mdast::Node::Delete(x) => (NodeKind::Delete, x.children),
            mdast::Node::InlineCode(x) => (NodeKind::InlineCode { value: x.value }, Vec::new()),
            // 预留：gfm() 不构造 inline math 节点，此臂当前不可达；启用 math 支持时生效。
            mdast::Node::InlineMath(x) => (NodeKind::InlineMath { value: x.value }, Vec::new()),
            mdast::Node::Break(_) => (NodeKind::Break, Vec::new()),
            mdast::Node::Link(x) => (
                NodeKind::Link {
                    url: x.url,
                    title: x.title,
                },
                x.children,
            ),
            mdast::Node::Image(x) => (
                NodeKind::Image {
                    alt: x.alt,
                    url: x.url,
                    title: x.title,
                },
                Vec::new(),
            ),
            mdast::Node::LinkReference(x) => (
                NodeKind::LinkReference {
                    identifier: x.identifier,
                    label: x.label,
                },
                x.children,
            ),
            mdast::Node::ImageReference(x) => (
                NodeKind::ImageReference {
                    identifier: x.identifier,
                    label: x.label,
                    alt: x.alt,
                },
                Vec::new(),
            ),
            mdast::Node::FootnoteReference(x) => (
                NodeKind::FootnoteReference {
                    identifier: x.identifier,
                    label: x.label,
                },
                Vec::new(),
            ),
            // MDX / frontmatter 构造未开启；保留范围与子节点，内容按原文切片取。
            other => (
                NodeKind::Other,
                other.children().cloned().unwrap_or_default(),
            ),
        };
        let children = children
            .into_iter()
            .map(|child| Node::from_mdast(child, &range, source))
            .collect();
        Node {
            kind,
            range,
            children,
        }
    }
}

enum Segment {
    Text(usize, usize),
    Highlight(usize, usize),
}

/// 把单个 `Text` 节点按 `==内容==` 拆成若干节点;没有可配对标记时原样保留。
fn split_text_node(node: Node, source: &str, out: &mut Vec<Node>) {
    let NodeKind::Text { value } = node.kind.clone() else {
        out.push(node);
        return;
    };
    let Some(raw) = source.get(node.range.clone()) else {
        out.push(node);
        return;
    };
    if raw != value {
        out.push(node);
        return;
    }
    let base = node.range.start;
    let segments = highlight_segments(&value, source, base);
    if segments.len() == 1 && matches!(segments[0], Segment::Text(0, len) if len == value.len()) {
        out.push(node);
        return;
    }
    for segment in segments {
        match segment {
            Segment::Text(start, end) => out.push(Node {
                kind: NodeKind::Text {
                    value: value[start..end].to_owned(),
                },
                range: base + start..base + end,
                children: Vec::new(),
            }),
            Segment::Highlight(start, end) => {
                let inner = Node {
                    kind: NodeKind::Text {
                        value: value[start + 2..end - 2].to_owned(),
                    },
                    range: base + start + 2..base + end - 2,
                    children: Vec::new(),
                };
                out.push(Node {
                    kind: NodeKind::Highlight,
                    range: base + start..base + end,
                    children: vec![inner],
                });
            }
        }
    }
}

/// 标记前有奇数个反斜杠时视为被转义(按原文绝对位置判断,转义符可能被解析库排除在
/// `Text` 节点范围之外)。
fn escaped(source: &str, pos: usize) -> bool {
    source[..pos.min(source.len())]
        .bytes()
        .rev()
        .take_while(|byte| *byte == b'\\')
        .count()
        % 2
        == 1
}

fn push_text(out: &mut Vec<Segment>, start: usize, end: usize) {
    if start >= end {
        return;
    }
    if let Some(Segment::Text(_, previous_end)) = out.last_mut()
        && *previous_end == start
    {
        *previous_end = end;
        return;
    }
    out.push(Segment::Text(start, end));
}

/// 只配对同一行内非空 `==...==`;返回的区间是 `value` 内的字节范围,
/// `Highlight` 覆盖含标记的完整范围。
fn highlight_segments(value: &str, source: &str, base: usize) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < value.len() {
        let Some(relative) = value[pos..].find("==") else {
            push_text(&mut out, pos, value.len());
            break;
        };
        let open = pos + relative;
        if escaped(source, base + open) {
            let end = (open + 2).min(value.len());
            push_text(&mut out, pos, end);
            pos = end;
            continue;
        }
        let mut close = None;
        let mut probe = open + 2;
        while probe <= value.len() {
            let Some(found) = value[probe..].find("==") else {
                break;
            };
            let candidate = probe + found;
            let content = &value[open + 2..candidate];
            if !escaped(source, base + candidate)
                && !content.is_empty()
                && !content.contains(['\n', '\r'])
            {
                close = Some(candidate);
                break;
            }
            probe = candidate + 2;
        }
        if let Some(close) = close {
            push_text(&mut out, pos, open);
            out.push(Segment::Highlight(open, close + 2));
            pos = close + 2;
        } else {
            let end = (open + 2).min(value.len());
            push_text(&mut out, pos, end);
            pos = end;
        }
    }
    out
}

impl From<mdast::AlignKind> for Align {
    fn from(value: mdast::AlignKind) -> Self {
        match value {
            mdast::AlignKind::Left => Align::Left,
            mdast::AlignKind::Right => Align::Right,
            mdast::AlignKind::Center => Align::Center,
            mdast::AlignKind::None => Align::None,
        }
    }
}

/// 把范围收进原文：越界截断、反序修正、落在 UTF-8 字符边界上。
fn clamp(range: Range<usize>, source: &str) -> Range<usize> {
    let mut start = range.start.min(source.len());
    let mut end = range.end.clamp(start, source.len());
    while !source.is_char_boundary(start) {
        start -= 1;
    }
    while !source.is_char_boundary(end) {
        end += 1;
    }
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_keeps_ranges_on_char_boundaries() {
        let source = "a中b";
        assert_eq!(clamp(0..source.len(), source), 0..5);
        // 2 落在「中」的中间：起点向左对齐到 1，终点向右对齐到 4。
        assert_eq!(clamp(2..2, source), 1..4);
        assert_eq!(clamp(4..9, source), 4..5);
        // 反序范围先修正为 3..3，再向两侧对齐到「中」的边界 1..4。
        let reversed = Range { start: 3, end: 1 };
        assert_eq!(clamp(reversed, source), 1..4);
    }

    #[test]
    fn missing_position_falls_back_to_parent_range() {
        let source = "text";
        let node = mdast::Node::Paragraph(mdast::Paragraph {
            children: vec![mdast::Node::Text(mdast::Text {
                value: "text".to_owned(),
                position: None,
            })],
            position: None,
        });
        let converted = Node::from_mdast(node, &(0..source.len()), source);
        assert_eq!(converted.range(), 0..source.len());
        assert_eq!(converted.children()[0].range(), 0..source.len());
    }
}
