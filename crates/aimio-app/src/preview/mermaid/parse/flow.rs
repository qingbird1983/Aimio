//! Mermaid flowchart 解析（节点形状、连线、子图、方向）。
//!
//! Adapted from plinth-markdown/src/mermaid.rs (Apache-2.0, see licenses/plinth/).

use std::collections::HashMap;

use super::{MAX_NODES, MermaidError, label};

/// 流程图的方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dir {
    Down,
    Up,
    Right,
    Left,
}

/// 节点形状（来源写法 → 绘制形状）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Rect,
    Round,
    Stadium,
    Subroutine,
    Cylinder,
    Circle,
    DoubleCircle,
    Asym,
    Diamond,
    Hexagon,
    Lean,
    LeanLeft,
    Trapezoid,
    TrapezoidDown,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub(crate) id: String,
    /// 显示文字，`\n` 表示换行。
    pub(crate) label: String,
    pub(crate) shape: Shape,
}

/// 连线线型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Line {
    Solid,
    Dotted,
    Thick,
    Hidden,
}

/// 线头样式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Head {
    None,
    Arrow,
    Circle,
    Cross,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Edge {
    /// 起点在 [`Flow::nodes`] 的序号。
    pub(crate) from: usize,
    /// 终点在 [`Flow::nodes`] 的序号。
    pub(crate) to: usize,
    pub(crate) label: String,
    pub(crate) line: Line,
    pub(crate) head: Head,
    pub(crate) tail: Head,
    pub(crate) span: usize,
}

/// `subgraph` 分组。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Group {
    pub(crate) title: String,
    pub(crate) members: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Flow {
    pub(crate) dir: Dir,
    pub(crate) nodes: Vec<Node>,
    pub(crate) edges: Vec<Edge>,
    pub(crate) groups: Vec<Group>,
}

/// 一张图允许的最大连线数（与 mermaid 默认 `maxEdges` 一致）。
const MAX_EDGES: usize = 500;

/// 解析流程图正文；连线超过 [`MAX_EDGES`] 返回 `TooManyEdges`。
pub(super) fn flowchart(dir: Dir, lines: &[&str]) -> Result<Flow, MermaidError> {
    let mut b = FlowBuilder {
        flow: Flow {
            dir,
            nodes: Vec::new(),
            edges: Vec::new(),
            groups: Vec::new(),
        },
        open: Vec::new(),
        ids: HashMap::new(),
        too_many_nodes: false,
    };
    for line in lines {
        for statement in line.split(';') {
            b.statement(statement.trim());
            if b.too_many_nodes {
                return Err(MermaidError::TooManyNodes);
            }
            if b.flow.edges.len() > MAX_EDGES {
                return Err(MermaidError::TooManyEdges);
            }
        }
    }
    b.finish()
}

struct FlowBuilder {
    flow: Flow,
    /// 尚未遇到 `end` 的 `subgraph`，内容为 [`Flow::groups`] 的序号。
    open: Vec<usize>,
    ids: HashMap<String, usize>,
    too_many_nodes: bool,
}

impl FlowBuilder {
    fn finish(mut self) -> Result<Flow, MermaidError> {
        if self.too_many_nodes {
            return Err(MermaidError::TooManyNodes);
        }
        if self.flow.edges.len() > MAX_EDGES {
            return Err(MermaidError::TooManyEdges);
        }
        let groups = &mut self.flow.groups;
        for group in groups.iter_mut() {
            group.members.sort_unstable();
            group.members.dedup();
        }
        self.flow.groups.retain(|group| !group.members.is_empty());
        Ok(self.flow)
    }

    /// 名字是 `id` 的节点，没有时新建一个（形状、文字先按名字）。
    /// 新建超过 [`MAX_NODES`] 时置 `too_many_nodes` 并由外层返回 `TooManyNodes`。
    fn node(&mut self, id: &str) -> Option<usize> {
        let i = match self.ids.get(id) {
            Some(&i) => i,
            None => {
                if self.flow.nodes.len() >= MAX_NODES {
                    self.too_many_nodes = true;
                    return None;
                }
                self.flow.nodes.push(Node {
                    id: id.to_owned(),
                    label: id.to_owned(),
                    shape: Shape::Rect,
                });
                let i = self.flow.nodes.len() - 1;
                self.ids.insert(id.to_owned(), i);
                i
            }
        };
        for &group in &self.open {
            self.flow.groups[group].members.push(i);
        }
        Some(i)
    }

    fn statement(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        let word = s.split_whitespace().next().unwrap_or("");
        match word {
            "subgraph" => {
                let rest = s["subgraph".len()..].trim();
                // `subgraph id [标题]`、`subgraph id["标题"]`、`subgraph 标题`。
                let title = match rest.find('[') {
                    Some(i) if rest.ends_with(']') => label(&rest[i + 1..rest.len() - 1]),
                    _ => label(rest),
                };
                self.flow.groups.push(Group {
                    title,
                    members: Vec::new(),
                });
                self.open.push(self.flow.groups.len() - 1);
                return;
            }
            "end" => {
                self.open.pop();
                return;
            }
            "classDef" | "class" | "style" | "linkStyle" | "click" | "direction" | "accTitle"
            | "accDescr" => return,
            _ => {}
        }
        let mut rest = s;
        let Some((mut prev, after)) = self.nodes(rest) else {
            return;
        };
        rest = after;
        while let Some((spec, after)) = edge(rest) {
            let Some((next, after)) = self.nodes(after) else {
                break;
            };
            for &from in &prev {
                for &to in &next {
                    if self.flow.edges.len() > MAX_EDGES {
                        return;
                    }
                    self.flow.edges.push(Edge {
                        from,
                        to,
                        ..spec.clone()
                    });
                }
            }
            prev = next;
            rest = after;
        }
    }

    /// `A & B[文字] & C` 这样的一组节点。
    fn nodes<'s>(&mut self, s: &'s str) -> Option<(Vec<usize>, &'s str)> {
        let mut out = Vec::new();
        let mut rest = s.trim_start();
        loop {
            let (i, after) = self.one_node(rest)?;
            out.push(i);
            rest = after.trim_start();
            match rest.strip_prefix('&') {
                Some(after) => rest = after.trim_start(),
                None => return Some((out, rest)),
            }
        }
    }

    fn one_node<'s>(&mut self, s: &'s str) -> Option<(usize, &'s str)> {
        let end = id_end(s);
        if end == 0 {
            return None;
        }
        let id = &s[..end];
        let mut rest = &s[end..];
        let i = self.node(id)?;
        if let Some((shape, text, after)) = shape(rest) {
            let node = &mut self.flow.nodes[i];
            node.shape = shape;
            node.label = label(text);
            rest = after;
        }
        if let Some(after) = rest.strip_prefix(":::") {
            rest = &after[id_end(after)..];
        }
        Some((i, rest))
    }
}

/// 节点名字到哪里为止：字母、数字、`_`、非 ASCII 的字；`-` 后面接字母数字时也算。
fn id_end(s: &str) -> usize {
    let mut end = 0;
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next = chars.peek().map(|&(_, n)| n);
        let ok = c.is_alphanumeric()
            || c == '_'
            || (c == '-' && i > 0 && next.is_some_and(|n| n.is_alphanumeric() || n == '_'))
            || (c == '.' && i > 0 && next.is_some_and(char::is_alphanumeric));
        if !ok {
            break;
        }
        end = i + c.len_utf8();
    }
    end
}

/// 节点名字后面的形状括号。
fn shape(s: &str) -> Option<(Shape, &str, &str)> {
    const SHAPES: &[(&str, &str, Shape)] = &[
        ("(((", ")))", Shape::DoubleCircle),
        ("((", "))", Shape::Circle),
        ("([", "])", Shape::Stadium),
        ("[[", "]]", Shape::Subroutine),
        ("[(", ")]", Shape::Cylinder),
        ("{{", "}}", Shape::Hexagon),
        ("[/", "/]", Shape::Lean),
        ("[/", "\\]", Shape::Trapezoid),
        ("[\\", "\\]", Shape::LeanLeft),
        ("[\\", "/]", Shape::TrapezoidDown),
        ("{", "}", Shape::Diamond),
        ("(", ")", Shape::Round),
        ("[", "]", Shape::Rect),
        (">", "]", Shape::Asym),
    ];
    for &(open, close, shape) in SHAPES {
        let Some(after) = s.strip_prefix(open) else {
            continue;
        };
        let text_end = if after.trim_start().starts_with('"') {
            let start = after.find('"')? + 1;
            start + after[start..].find('"')? + 1
        } else {
            0
        };
        let Some(i) = after[text_end..].find(close).map(|i| i + text_end) else {
            continue;
        };
        if (open == "[/" || open == "[\\") && after[..i].contains(['/', '\\']) && text_end == 0 {
            let other = if close.starts_with('/') { "\\]" } else { "/]" };
            if after.find(other).is_some_and(|j| j < i) {
                continue;
            }
        }
        return Some((shape, &after[..i], &after[i + close.len()..]));
    }
    None
}

/// 一条连线及标签。
fn edge(s: &str) -> Option<(Edge, &str)> {
    let s = s.trim_start();
    let mut rest = s;
    let mut tail = Head::None;
    for (mark, head) in [('<', Head::Arrow), ('o', Head::Circle), ('x', Head::Cross)] {
        if let Some(after) = rest.strip_prefix(mark)
            && after.starts_with(['-', '=', '.'])
        {
            tail = head;
            rest = after;
            break;
        }
    }
    let body_len = rest
        .find(|c: char| !matches!(c, '-' | '=' | '.' | '~'))
        .unwrap_or(rest.len());
    if body_len < 2 && !rest.starts_with("-.") {
        return None;
    }
    let mut body = rest[..body_len].to_owned();
    rest = &rest[body_len..];
    let mut head = arrow_head(&mut rest);
    let mut text = String::new();
    if head == Head::None
        && matches!(body.as_str(), "--" | "==" | "-.")
        && let Some((start, len)) = label_close(rest, &body)
    {
        text = label(&rest[..start]);
        body.push_str(&rest[start..start + len]);
        rest = &rest[start + len..];
        head = arrow_head(&mut rest);
    }
    let trimmed = rest.trim_start();
    if let Some(after) = trimmed.strip_prefix('|')
        && let Some(end) = after.find('|')
    {
        text = label(&after[..end]);
        rest = &after[end + 1..];
    }
    let line = if body.contains('~') {
        Line::Hidden
    } else if body.contains('.') {
        Line::Dotted
    } else if body.contains('=') {
        Line::Thick
    } else {
        Line::Solid
    };
    let dashes = body.chars().filter(|&c| c == '-' || c == '=').count();
    Some((
        Edge {
            from: 0,
            to: 0,
            label: text,
            line,
            head,
            tail,
            span: dashes.saturating_sub(2).clamp(1, 16),
        },
        rest,
    ))
}

/// 连线末尾的线头：`>`、`o`、`x`。
fn arrow_head(rest: &mut &str) -> Head {
    if let Some(after) = rest.strip_prefix('>') {
        *rest = after;
        return Head::Arrow;
    }
    for (mark, head) in [('o', Head::Circle), ('x', Head::Cross)] {
        if let Some(after) = rest.strip_prefix(mark)
            && after.starts_with(char::is_whitespace)
        {
            *rest = after;
            return head;
        }
    }
    Head::None
}

/// 定位引号外、带空格的连线标签收尾标记。
fn label_close(text: &str, opener: &str) -> Option<(usize, usize)> {
    let spaced = text.starts_with(char::is_whitespace);
    let mut quoted = false;
    let mut escaped = false;
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if c == '"' && !escaped {
            quoted = !quoted;
        }
        escaped = c == '\\' && !escaped;
        if start == 0 || quoted || !matches!(c, '-' | '=' | '.') {
            continue;
        }
        let right = &text[start..];
        let mut marks = 1;
        while chars
            .next_if(|&(_, c)| matches!(c, '-' | '=' | '.'))
            .is_some()
        {
            marks += 1;
        }
        let line = &right[..marks];
        let fits = match opener {
            "--" => marks >= 2 && line.bytes().all(|b| b == b'-'),
            "==" => marks >= 2 && line.bytes().all(|b| b == b'='),
            "-." => line.contains('.') && line.contains('-'),
            _ => false,
        };
        if fits && (spaced || right[marks..].starts_with('>')) && !text[..start].trim().is_empty() {
            return Some((start, marks));
        }
    }
    None
}
