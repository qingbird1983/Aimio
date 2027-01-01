//! CJK 括号边界强调跨组重切（Phase-30 M5 / 调研 44 A3）。
//!
//! CommonMark 把 `**（括号边界）**与**【方括号边界】**` 解释成外层 `Strong` 包住
//! 内层 `Strong(与)`；这里按源码范围复查标准产出的 `Strong`/`Emphasis`，把
//! 「闭合定界符紧贴 CJK 标点、后跟非空白/CJK 字符」的分组重切为并列节点。
//! 纯英文/标准可解析写法与含空白相邻的写法保持标准结果。

use std::ops::Range;

use super::dialect::is_cjk_punct;
use super::node::{Node, NodeKind, escaped, is_splittable_text};

#[derive(Clone, Copy, PartialEq, Eq)]
enum EmphasisKind {
    Strong,
    Emphasis,
}

impl EmphasisKind {
    fn from_node_kind(kind: &NodeKind) -> Option<Self> {
        match kind {
            NodeKind::Strong => Some(Self::Strong),
            NodeKind::Emphasis => Some(Self::Emphasis),
            _ => None,
        }
    }

    fn marker(self) -> &'static str {
        match self {
            Self::Strong => "**",
            Self::Emphasis => "*",
        }
    }

    fn len(self) -> usize {
        self.marker().len()
    }

    fn node_kind(self) -> NodeKind {
        match self {
            Self::Strong => NodeKind::Strong,
            Self::Emphasis => NodeKind::Emphasis,
        }
    }
}

/// 对一层行内子节点做 A3 重切：先拆开标准嵌套同型强调，再处理被悬空定界符
/// 切开的跨兄弟链（如末尾紧跟正文导致标准未闭合外层）。
pub(super) fn resplit_cjk_emphasis(nodes: Vec<Node>, source: &str) -> Vec<Node> {
    let mut expanded = Vec::with_capacity(nodes.len());
    for node in nodes {
        expanded.extend(split_nested_emphasis(node, source));
    }
    split_dangling_chains(expanded, source)
}

fn marker_at(source: &str, pos: usize, kind: EmphasisKind) -> bool {
    let marker = kind.marker();
    let Some(end) = pos.checked_add(marker.len()) else {
        return false;
    };
    if source.get(pos..end) != Some(marker) || escaped(source, pos) {
        return false;
    }
    let before = source.get(..pos).and_then(|s| s.chars().next_back());
    let after = source.get(end..).and_then(|s| s.chars().next());
    before != Some('*') && after != Some('*')
}

fn char_before(source: &str, pos: usize) -> Option<char> {
    source.get(..pos).and_then(|s| s.chars().next_back())
}

fn char_after(source: &str, pos: usize) -> Option<char> {
    source.get(pos..).and_then(|s| s.chars().next())
}

fn segment_ok(source: &str, range: Range<usize>) -> bool {
    source.get(range).is_some_and(|slice| {
        !slice.is_empty()
            && !slice.contains(['\n', '\r'])
            && slice.chars().next().is_some_and(|c| !c.is_whitespace())
            && slice
                .chars()
                .next_back()
                .is_some_and(|c| !c.is_whitespace())
    })
}

/// 悬空链的纯内容段：不含未配对星号（不同型强调留给标准，不参与 A3 重切）。
fn segment_clean(source: &str, range: Range<usize>) -> bool {
    segment_ok(source, range.clone()) && source.get(range).is_some_and(|s| !s.contains('*'))
}

/// 直接子节点（递归进样式节点）的全部 `Text` 都不含星号；避免把 `****` 之类
/// 标准未配对的定界符卷进新粗体内容。
fn tree_text_star_free(nodes: &[Node], source: &str) -> bool {
    nodes.iter().all(|node| match node.kind() {
        NodeKind::Text { .. } => source
            .get(node.range.clone())
            .is_some_and(|slice| !slice.contains('*')),
        _ => tree_text_star_free(node.children(), source),
    })
}

/// 标准标准同型强调节点：两侧定界符精确匹配且内容非空、单行、首尾非空白。
fn emphasis_content_range(node: &Node, kind: EmphasisKind, source: &str) -> Option<Range<usize>> {
    if EmphasisKind::from_node_kind(node.kind()) != Some(kind) {
        return None;
    }
    let len = kind.len();
    let start = node.range.start;
    let end = node.range.end;
    if end <= start + 2 * len
        || !marker_at(source, start, kind)
        || !marker_at(source, end - len, kind)
    {
        return None;
    }
    let content = start + len..end - len;
    segment_ok(source, content.clone()).then_some(content)
}

/// A3 切分条件：闭合定界符紧贴 CJK 标点，且紧跟非空白/CJK 字符。
fn boundary_split_ok(source: &str, delimiter: usize, kind: EmphasisKind) -> bool {
    char_before(source, delimiter).is_some_and(is_cjk_punct)
        && char_after(source, delimiter + kind.len()).is_some_and(|c| !c.is_whitespace())
}

fn text_node(start: usize, end: usize, source: &str) -> Node {
    Node {
        kind: NodeKind::Text {
            value: source[start..end].to_owned(),
        },
        range: start..end,
        children: Vec::new(),
    }
}

fn split_nested_emphasis(node: Node, source: &str) -> Vec<Node> {
    let Some(kind) = EmphasisKind::from_node_kind(node.kind()) else {
        return vec![node];
    };
    let len = kind.len();
    let outer_start = node.range.start;
    let outer_end = node.range.end;
    if outer_end <= outer_start + 2 * len
        || !marker_at(source, outer_start, kind)
        || !marker_at(source, outer_end - len, kind)
    {
        return vec![node];
    }
    let inner_indices: Vec<usize> = node
        .children
        .iter()
        .enumerate()
        .filter(|(_, child)| EmphasisKind::from_node_kind(child.kind()) == Some(kind))
        .map(|(index, _)| index)
        .collect();
    if inner_indices.is_empty() || !tree_text_star_free(&node.children, source) {
        return vec![node];
    }
    let mut inner_ranges = Vec::with_capacity(inner_indices.len());
    for &index in &inner_indices {
        let inner = &node.children[index];
        if emphasis_content_range(inner, kind, source).is_none()
            || !boundary_split_ok(source, inner.range.start, kind)
        {
            return vec![node];
        }
        inner_ranges.push((inner.range.start, inner.range.end));
    }
    let k = inner_ranges.len();
    let mut segments_ok = segment_ok(source, outer_start + len..inner_ranges[0].0);
    for pair in inner_ranges.windows(2) {
        segments_ok &= segment_ok(source, pair[0].1..pair[1].0);
    }
    segments_ok &= segment_ok(source, inner_ranges[k - 1].1..outer_end - len);
    if !segments_ok {
        return vec![node];
    }
    let mut segments: Vec<Vec<Node>> = Vec::with_capacity(k + 1);
    let mut inners: Vec<Node> = Vec::with_capacity(k);
    let mut current = Vec::new();
    for child in node.children {
        if EmphasisKind::from_node_kind(child.kind()) == Some(kind) {
            segments.push(std::mem::take(&mut current));
            inners.push(child);
        } else {
            current.push(child);
        }
    }
    segments.push(current);
    let mut out = Vec::new();
    let group0_end = inner_ranges[0].0 + len;
    out.push(Node {
        kind: kind.node_kind(),
        range: outer_start..group0_end,
        children: std::mem::take(&mut segments[0]),
    });
    for (index, inner) in inners.into_iter().enumerate() {
        let inner_end = inner_ranges[index].1;
        out.extend(inner.children);
        let group_start = inner_end - len;
        let group_end = if index + 1 == k {
            outer_end
        } else {
            inner_ranges[index + 1].0 + len
        };
        out.push(Node {
            kind: kind.node_kind(),
            range: group_start..group_end,
            children: std::mem::take(&mut segments[index + 1]),
        });
    }
    out
}

struct DanglingPlan {
    kind: EmphasisKind,
    marker_pos: usize,
    inner_indices: Vec<usize>,
    inner_ranges: Vec<(usize, usize)>,
    closing_index: usize,
    closing_marker_pos: usize,
    consumed: usize,
}

fn split_dangling_chains(nodes: Vec<Node>, source: &str) -> Vec<Node> {
    let mut slots: Vec<Option<Node>> = nodes.into_iter().map(Some).collect();
    let mut out = Vec::new();
    let mut index = 0;
    while index < slots.len() {
        if let Some(plan) = plan_dangling_chain(&slots, index, source) {
            let consumed = plan.consumed;
            out.extend(apply_dangling_plan(&mut slots, index, plan, source));
            index += consumed;
            continue;
        }
        if let Some(node) = slots[index].take() {
            out.push(node);
        }
        index += 1;
    }
    out
}

fn plan_dangling_chain(slots: &[Option<Node>], start: usize, source: &str) -> Option<DanglingPlan> {
    let t0 = slots.get(start)?.as_ref()?;
    if !is_splittable_text(t0, source) {
        return None;
    }
    let inner0 = slots.get(start + 1)?.as_ref()?;
    let kind = EmphasisKind::from_node_kind(inner0.kind())?;
    let len = kind.len();
    emphasis_content_range(inner0, kind, source)?;
    if inner0.range.start != t0.range.end || !boundary_split_ok(source, inner0.range.start, kind) {
        return None;
    }
    let raw = source.get(t0.range.clone())?;
    let mut candidates = Vec::new();
    for (rel, _) in raw.char_indices() {
        let pos = t0.range.start + rel;
        if marker_at(source, pos, kind) && pos + len < t0.range.end {
            candidates.push(pos);
        }
    }
    for marker_pos in candidates.into_iter().rev() {
        if !segment_clean(source, marker_pos + len..inner0.range.start) {
            continue;
        }
        if let Some(plan) = scan_dangling_chain(slots, start, marker_pos, kind, inner0, source) {
            return Some(plan);
        }
    }
    None
}

fn scan_dangling_chain(
    slots: &[Option<Node>],
    start: usize,
    marker_pos: usize,
    kind: EmphasisKind,
    inner0: &Node,
    source: &str,
) -> Option<DanglingPlan> {
    let mut inner_indices = vec![start + 1];
    let mut inner_ranges = vec![(inner0.range.start, inner0.range.end)];
    let mut prev_content_start = inner0.range.end;
    let mut cursor = start + 2;
    loop {
        let node = slots.get(cursor)?.as_ref()?;
        if EmphasisKind::from_node_kind(node.kind()) == Some(kind) {
            emphasis_content_range(node, kind, source)?;
            if !tree_text_star_free(&node.children, source)
                || !boundary_split_ok(source, node.range.start, kind)
                || !segment_clean(source, prev_content_start..node.range.start)
            {
                return None;
            }
            inner_indices.push(cursor);
            inner_ranges.push((node.range.start, node.range.end));
            prev_content_start = node.range.end;
            cursor += 1;
            continue;
        }
        if matches!(node.kind(), NodeKind::Text { .. })
            && is_splittable_text(node, source)
            && let Some(closing_marker_pos) =
                find_closing_marker(node, kind, prev_content_start, source)
        {
            return Some(DanglingPlan {
                kind,
                marker_pos,
                inner_indices,
                inner_ranges,
                closing_index: cursor,
                closing_marker_pos,
                consumed: cursor - start + 1,
            });
        }
        cursor += 1;
    }
}

fn find_closing_marker(
    node: &Node,
    kind: EmphasisKind,
    prev_content_start: usize,
    source: &str,
) -> Option<usize> {
    let raw = source.get(node.range.clone())?;
    let len = kind.len();
    for (rel, _) in raw.char_indices() {
        let pos = node.range.start + rel;
        if !marker_at(source, pos, kind)
            || !char_before(source, pos).is_some_and(is_cjk_punct)
            || !char_after(source, pos + len).is_some_and(|c| !c.is_whitespace())
            || !segment_clean(source, prev_content_start..pos)
        {
            continue;
        }
        return Some(pos);
    }
    None
}

fn apply_dangling_plan(
    slots: &mut [Option<Node>],
    start: usize,
    plan: DanglingPlan,
    source: &str,
) -> Vec<Node> {
    let kind = plan.kind;
    let len = kind.len();
    let count = plan.closing_index - start + 1;
    let mut taken: Vec<Option<Node>> = (0..count)
        .map(|offset| slots[start + offset].take())
        .collect();
    let Some(t0) = taken[0].take() else {
        return Vec::new();
    };
    let Some(closing_node) = taken[plan.closing_index - start].take() else {
        return Vec::new();
    };
    let mut inner_nodes: Vec<Node> = Vec::with_capacity(plan.inner_indices.len());
    for &index in &plan.inner_indices {
        if let Some(node) = taken[index - start].take() {
            inner_nodes.push(node);
        }
    }
    let mut out = Vec::new();
    if plan.marker_pos > t0.range.start {
        out.push(text_node(t0.range.start, plan.marker_pos, source));
    }
    let tail = text_node(plan.marker_pos + len, t0.range.end, source);
    let group0_end = plan.inner_ranges[0].0 + len;
    out.push(Node {
        kind: kind.node_kind(),
        range: plan.marker_pos..group0_end,
        children: vec![tail],
    });
    let k = plan.inner_indices.len();
    let mut inner_iter = inner_nodes.into_iter();
    for index in 0..k {
        let Some(inner) = inner_iter.next() else {
            break;
        };
        let inner_range = plan.inner_ranges[index];
        out.extend(inner.children);
        let group_start = inner_range.1 - len;
        let mut children = Vec::new();
        if index + 1 < k {
            let from = plan.inner_indices[index] + 1;
            let to = plan.inner_indices[index + 1];
            for slot in &mut taken[from - start..to - start] {
                if let Some(node) = slot.take() {
                    children.push(node);
                }
            }
            let next = plan.inner_ranges[index + 1];
            out.push(Node {
                kind: kind.node_kind(),
                range: group_start..next.0 + len,
                children,
            });
        } else {
            let from = plan.inner_indices[index] + 1;
            let to = plan.closing_index;
            for slot in &mut taken[from - start..to - start] {
                if let Some(node) = slot.take() {
                    children.push(node);
                }
            }
            if plan.closing_marker_pos > closing_node.range.start {
                children.push(text_node(
                    closing_node.range.start,
                    plan.closing_marker_pos,
                    source,
                ));
            }
            out.push(Node {
                kind: kind.node_kind(),
                range: group_start..plan.closing_marker_pos + len,
                children,
            });
        }
    }
    if plan.closing_marker_pos + len < closing_node.range.end {
        out.push(text_node(
            plan.closing_marker_pos + len,
            closing_node.range.end,
            source,
        ));
    }
    out
}
