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
/// 建模范围 = CommonMark + GFM（`ParseOptions::gfm()` 开启的构造）加 frontmatter
/// 与 math（`lib.rs` 显式开启），未建模的节点（MDX / Toml 等未开启构造）归入
/// [`NodeKind::Other`]。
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
    /// 块级公式 `$$…$$`（math_flow 特性）。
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
    /// `==高亮==` 行内样式段:range 含两侧 `==`,子节点为内容（可含加粗/斜体/代码等行内节点）。
    Highlight,
    /// `~下标~`（方言,Q-241·T6）:range 含两侧 `~`,子节点为内容。
    Subscript,
    /// `^上标^`（方言,Q-241·T6）:range 含两侧 `^`,子节点为内容。
    Superscript,
    InlineCode {
        value: String,
    },
    /// 行内公式 `$…$`（math_text 特性）。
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
    pub(super) kind: NodeKind,
    pub(super) range: Range<usize>,
    pub(super) children: Vec<Node>,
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

    /// 把 `==内容==` 拆成 [`NodeKind::Highlight`] 子节点；标记可跨兄弟行内节点
    /// （如 `==**加粗**==`），高亮内容保留加粗/斜体/代码等子节点。
    ///
    /// 只配对同一行内非空标记;未配对、含换行、或原文切片与解析值不一致(转义/实体等)
    /// 一律保持普通文本。所有拆出的节点仍能 `Document::slice` 回原文。
    pub(crate) fn split_highlights(&mut self, source: &str) {
        for child in &mut self.children {
            child.split_highlights(source);
        }
        let children = std::mem::take(&mut self.children);
        self.children = split_highlight_children(children, source);
    }

    /// 把 mdast 节点转成自有节点；`fallback` 用于解析库未给 position 的节点。
    ///
    /// 递归深度受 [`MAX_TREE_DEPTH`] 约束：超深子树折叠为保留原文范围的
    /// [`NodeKind::Other`] 叶子。栈溢出不是 panic（catch_unwind 拦不住，审计 18·1），
    /// 树深有界后本 crate 的全部递归（from_mdast / split_highlights / outline /
    /// 递归 drop）都在固定栈预算内。
    pub(crate) fn from_mdast(
        node: mdast::Node,
        fallback: &Range<usize>,
        source: &str,
        depth: usize,
    ) -> Self {
        let range = node.position().map_or_else(
            || fallback.clone(),
            |position| clamp(position.start.offset..position.end.offset, source),
        );
        if depth > MAX_TREE_DEPTH {
            // 折叠为叶子：渲染侧 md_view 有 `_ =>` 通配臂，翻译侧 unit.rs 把
            // Other 当原文保留，两侧都承接得住；原文内容不受影响（按 range 切片）。
            // 剩余 mdast 子树用显式栈拆掉再 drop——直接丢弃会递归释放数万层子节点，
            // 2MiB 后台线程栈照样溢出（审计 20·1）。
            drop_mdast_iteratively(node);
            return Node {
                kind: NodeKind::Other,
                range,
                children: Vec::new(),
            };
        }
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
            // 块级公式：math_flow 已开启（lib.rs），`$$…$$` 产出此节点。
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
            // 行内公式：math_text 已开启（lib.rs），`$…$` 产出此节点。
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
            // MDX / Toml 等未开启构造；保留范围与子节点，内容按原文切片取。
            other => (
                NodeKind::Other,
                other.children().cloned().unwrap_or_default(),
            ),
        };
        let children = children
            .into_iter()
            .map(|child| Node::from_mdast(child, &range, source, depth + 1))
            .collect();
        Node {
            kind,
            range,
            children,
        }
    }
}

/// AST 树深上限（审计 18·1）：正常文档远低于此值；超过的子树折叠为 `Other` 叶子。
/// 折叠阈值同时约束递归 drop 的栈开销。
const MAX_TREE_DEPTH: usize = 256;

/// 用显式工作栈逐层取走子节点并丢弃，避免深 mdast 子树递归 Drop 溢出（审计 20·1）。
fn drop_mdast_iteratively(root: mdast::Node) {
    let mut stack = vec![root];
    while let Some(mut node) = stack.pop() {
        if let Some(children) = node.children_mut() {
            stack.append(children);
        }
    }
}

/// 展平的行内片段：可切分的 `Text` 拆成文本区间与 `==` 标记；其余节点保持原样。
enum Atom {
    Text { start: usize, end: usize },
    Delim { start: usize },
    Node(Node),
}

pub(super) fn is_splittable_text(node: &Node, source: &str) -> bool {
    let NodeKind::Text { value } = node.kind() else {
        return false;
    };
    source.get(node.range.clone()) == Some(value.as_str())
}

fn flatten_atoms(nodes: Vec<Node>, source: &str) -> Vec<Atom> {
    let mut atoms = Vec::new();
    for node in nodes {
        if !is_splittable_text(&node, source) {
            atoms.push(Atom::Node(node));
            continue;
        }
        let base = node.range.start;
        let len = node.range.end - base;
        let raw = &source[node.range.clone()];
        let mut pos = 0;
        while pos < len {
            let Some(found) = raw[pos..].find("==") else {
                atoms.push(Atom::Text {
                    start: base + pos,
                    end: base + len,
                });
                break;
            };
            let at = pos + found;
            if at > pos {
                atoms.push(Atom::Text {
                    start: base + pos,
                    end: base + at,
                });
            }
            atoms.push(Atom::Delim { start: base + at });
            pos = at + 2;
        }
    }
    atoms
}

pub(super) fn flush_plain(out: &mut Vec<Node>, pending: &mut Option<(usize, usize)>, source: &str) {
    if let Some((start, end)) = pending.take()
        && start < end
    {
        out.push(Node {
            kind: NodeKind::Text {
                value: source[start..end].to_owned(),
            },
            range: start..end,
            children: Vec::new(),
        });
    }
}

pub(super) fn push_plain(
    out: &mut Vec<Node>,
    pending: &mut Option<(usize, usize)>,
    start: usize,
    end: usize,
    source: &str,
) {
    if start >= end {
        return;
    }
    if let Some((previous_start, previous_end)) = *pending {
        if previous_end == start {
            *pending = Some((previous_start, end));
            return;
        }
        flush_plain(out, pending, source);
    }
    *pending = Some((start, end));
}

fn plain_atoms(atoms: std::collections::VecDeque<Atom>, source: &str) -> Vec<Node> {
    let mut out = Vec::new();
    let mut pending = None;
    for atom in atoms {
        match atom {
            Atom::Text { start, end } => push_plain(&mut out, &mut pending, start, end, source),
            Atom::Delim { start } => push_plain(&mut out, &mut pending, start, start + 2, source),
            Atom::Node(node) => {
                flush_plain(&mut out, &mut pending, source);
                out.push(node);
            }
        }
    }
    flush_plain(&mut out, &mut pending, source);
    out
}

fn split_highlight_children(children: Vec<Node>, source: &str) -> Vec<Node> {
    let mut atoms: std::collections::VecDeque<Atom> =
        flatten_atoms(children, source).into_iter().collect();
    let mut out = Vec::new();
    let mut pending: Option<(usize, usize)> = None;
    while let Some(atom) = atoms.pop_front() {
        match atom {
            Atom::Text { start, end } => push_plain(&mut out, &mut pending, start, end, source),
            Atom::Node(node) => {
                flush_plain(&mut out, &mut pending, source);
                out.push(node);
            }
            Atom::Delim { start } if escaped(source, start) => {
                push_plain(&mut out, &mut pending, start, start + 2, source);
            }
            Atom::Delim { start: open } => {
                // 找同一行内、非空、未转义的闭合 `==`；标记可跨兄弟行内节点。
                let close = atoms.iter().enumerate().find_map(|(index, atom)| {
                    let Atom::Delim { start: close } = atom else {
                        return None;
                    };
                    let close = *close;
                    if escaped(source, close) {
                        return None;
                    }
                    let content = source.get(open + 2..close)?;
                    (!content.is_empty() && !content.contains(['\n', '\r']))
                        .then_some((index, close))
                });
                if let Some((index, close)) = close {
                    let mut inner: std::collections::VecDeque<Atom> =
                        atoms.drain(..=index).collect();
                    inner.pop_back();
                    let nodes = plain_atoms(inner, source);
                    flush_plain(&mut out, &mut pending, source);
                    out.push(Node {
                        kind: NodeKind::Highlight,
                        range: open..close + 2,
                        children: nodes,
                    });
                } else {
                    push_plain(&mut out, &mut pending, open, open + 2, source);
                }
            }
        }
    }
    flush_plain(&mut out, &mut pending, source);
    out
}

/// 标记前有奇数个反斜杠时视为被转义(按原文绝对位置判断,转义符可能被解析库排除在
/// `Text` 节点范围之外)。
pub(super) fn escaped(source: &str, pos: usize) -> bool {
    source[..pos.min(source.len())]
        .bytes()
        .rev()
        .take_while(|byte| *byte == b'\\')
        .count()
        % 2
        == 1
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
        let converted = Node::from_mdast(node, &(0..source.len()), source, 0);
        assert_eq!(converted.range(), 0..source.len());
        assert_eq!(converted.children()[0].range(), 0..source.len());
    }
}
