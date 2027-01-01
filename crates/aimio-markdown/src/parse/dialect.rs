//! 笔记方言行内拆分(Q-241·T5/T6):`~x~` 下标、`^x^` 上标与 CJK 补充强调。
//!
//! 在 [`super::node::Node::split_highlights`] 之后运行(`==` 已消化);照其
//! flatten/配对骨架实现,所有拆出节点仍能 `Document::slice` 回原文。

use std::collections::VecDeque;

use super::node::{Node, NodeKind, escaped, flush_plain, is_splittable_text, push_plain};

// ===== 笔记方言行内拆分(Q-241·T5/T6)=====

/// 方言行内标记种类:`~x~` 下标、`^x^` 上标(Cmd+笔记口径),以及 CommonMark
/// flanking 规则对 CJK 标点失效场景的补充强调(`*…*`/`**…**`)。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DialectMarker {
    Bold,
    Emphasis,
    Sub,
    Sup,
}

impl DialectMarker {
    fn delim_len(self) -> usize {
        match self {
            Self::Bold => 2,
            Self::Emphasis | Self::Sub | Self::Sup => 1,
        }
    }
}

/// 展平的方言片段:可切分 `Text` 按方言定界符切段,其余节点保持原样。
enum DialectAtom {
    Text { start: usize, end: usize },
    Delim { start: usize, marker: DialectMarker },
    Node(Node),
}

impl Node {
    /// 笔记方言行内拆分(Q-241·T5/T6),在 [`Self::split_highlights`] 之后运行:
    /// - `~x~` 单波浪 → [`NodeKind::Subscript`]、`^x^` → [`NodeKind::Superscript`]
    ///   (Obsidian 口径;单波浪删除线已在解析层关闭,`~~` 双波浪仍由标准删除线消费);
    /// - `*…*`/`**…**` 补充强调:CommonMark 闭合定界符前置 CJK 标点时要求后置也是
    ///   空白/标点,`**《女人啊》**MV` 这类紧贴写法被标准拒绝——内容含 CJK 且内容
    ///   首尾紧贴 CJK 标点时补判为 Strong/Emphasis。
    ///
    /// 只配对同一行内、非空、首尾非空白、未转义的标记;未配对或条件不满足一律字面保留。
    /// 所有拆出的节点仍能 `Document::slice` 回原文。
    pub(crate) fn split_dialect(&mut self, source: &str) {
        for child in &mut self.children {
            child.split_dialect(source);
        }
        let children = std::mem::take(&mut self.children);
        self.children = split_dialect_children(children, source);
    }
}

fn split_dialect_children(children: Vec<Node>, source: &str) -> Vec<Node> {
    let mut atoms: VecDeque<DialectAtom> = flatten_dialect_atoms(children, source)
        .into_iter()
        .collect();
    let mut out = Vec::new();
    let mut pending: Option<(usize, usize)> = None;
    while let Some(atom) = atoms.pop_front() {
        match atom {
            DialectAtom::Text { start, end } => {
                push_plain(&mut out, &mut pending, start, end, source)
            }
            DialectAtom::Node(node) => {
                flush_plain(&mut out, &mut pending, source);
                out.push(node);
            }
            DialectAtom::Delim { start, marker } => {
                if escaped(source, start) {
                    push_plain(
                        &mut out,
                        &mut pending,
                        start,
                        start + marker.delim_len(),
                        source,
                    );
                    continue;
                }
                match find_dialect_close(&atoms, source, start, marker) {
                    Some((index, close)) => {
                        // 内容若全是无法携带样式的对象（如 `~$x$~` 的行内公式/图片），
                        // 配对会丢定界符（对象 run 不携带 sub/sup）——保留字面定界符（审计 45 附录）。
                        let inner_markable = atoms.iter().take(index).any(|atom| match atom {
                            DialectAtom::Text { start, end } => start < end,
                            DialectAtom::Node(node) => node_carries_mark(node),
                            DialectAtom::Delim { .. } => false,
                        });
                        if !inner_markable {
                            push_plain(
                                &mut out,
                                &mut pending,
                                start,
                                start + marker.delim_len(),
                                source,
                            );
                            continue;
                        }
                        let mut inner: VecDeque<DialectAtom> = atoms.drain(..=index).collect();
                        inner.pop_back();
                        let children = plain_dialect_atoms(inner, source);
                        flush_plain(&mut out, &mut pending, source);
                        out.push(Node {
                            kind: dialect_kind(marker),
                            range: start..close + marker.delim_len(),
                            children,
                        });
                    }
                    // 未配对:定界符按字面保留。
                    None => push_plain(
                        &mut out,
                        &mut pending,
                        start,
                        start + marker.delim_len(),
                        source,
                    ),
                }
            }
        }
    }
    flush_plain(&mut out, &mut pending, source);
    super::cjk_emphasis::resplit_cjk_emphasis(out, source)
}

/// 为 `open` 在剩余片段队列中找同标记的可配对闭合(与高亮同款的 find-next 模型;
/// 配对成功时中间片段整体成为子内容,方言不嵌套)。
///
/// 只需检查第一个同标记、未转义的候选:若它配对失败,后续候选的 content 必然
/// 包含这个定界符字符(`~`/`^`/`*`),按 `dialect_pair_ok` 的「内容不含同类定界符」
/// 约束也必失败——原实现继续扫描全部候选,大量未配对定界符退化为 O(n²)。
fn find_dialect_close(
    atoms: &VecDeque<DialectAtom>,
    source: &str,
    open: usize,
    marker: DialectMarker,
) -> Option<(usize, usize)> {
    let content_from = open + marker.delim_len();
    for (index, atom) in atoms.iter().enumerate() {
        let DialectAtom::Delim {
            start: close,
            marker: close_marker,
        } = atom
        else {
            continue;
        };
        if *close_marker != marker || escaped(source, *close) {
            continue;
        }
        let content = source.get(content_from..*close)?;
        return dialect_pair_ok(marker, content).then_some((index, *close));
    }
    None
}

/// 内容配对校验(公共:非空、单行、首尾非空白;各标记另有特定约束)。
fn dialect_pair_ok(marker: DialectMarker, content: &str) -> bool {
    if content.is_empty() || content.contains(['\n', '\r']) {
        return false;
    }
    let edge_ok = content.chars().next().is_some_and(|ch| !ch.is_whitespace())
        && content
            .chars()
            .next_back()
            .is_some_and(|ch| !ch.is_whitespace());
    match marker {
        // 下标/上标(Obsidian 口径):内容不含同类定界符;上标避开脚注 `[^1]` 语境。
        DialectMarker::Sub => edge_ok && !content.contains('~'),
        DialectMarker::Sup => edge_ok && !content.contains('^') && !content.contains(['[', ']']),
        // CJK 补充强调:内容含 CJK 且首或尾紧贴 CJK 标点(标准失效场景的充分条件),
        // 且内容不含同类定界字符(方言不嵌套);纯英文写法不补判,交给标准。
        DialectMarker::Bold | DialectMarker::Emphasis => {
            edge_ok
                && !content.contains('*')
                && content.chars().any(is_cjk_char)
                && (content.chars().next().is_some_and(is_cjk_punct)
                    || content.chars().next_back().is_some_and(is_cjk_punct))
        }
    }
}

/// 该节点的子树是否至少有一个可携带文本样式的文本节点（对象类行内节点不携带样式位）。
fn node_carries_mark(node: &Node) -> bool {
    match node.kind() {
        NodeKind::Text { .. } | NodeKind::InlineCode { .. } => true,
        NodeKind::Strong
        | NodeKind::Emphasis
        | NodeKind::Delete
        | NodeKind::Highlight
        | NodeKind::Subscript
        | NodeKind::Superscript
        | NodeKind::Link { .. } => node.children().iter().any(node_carries_mark),
        _ => false,
    }
}

fn dialect_kind(marker: DialectMarker) -> NodeKind {
    match marker {
        DialectMarker::Bold => NodeKind::Strong,
        DialectMarker::Emphasis => NodeKind::Emphasis,
        DialectMarker::Sub => NodeKind::Subscript,
        DialectMarker::Sup => NodeKind::Superscript,
    }
}

fn plain_dialect_atoms(atoms: VecDeque<DialectAtom>, source: &str) -> Vec<Node> {
    let mut out = Vec::new();
    let mut pending = None;
    for atom in atoms {
        match atom {
            DialectAtom::Text { start, end } => {
                push_plain(&mut out, &mut pending, start, end, source)
            }
            DialectAtom::Delim { start, marker } => push_plain(
                &mut out,
                &mut pending,
                start,
                start + marker.delim_len(),
                source,
            ),
            DialectAtom::Node(node) => {
                flush_plain(&mut out, &mut pending, source);
                out.push(node);
            }
        }
    }
    flush_plain(&mut out, &mut pending, source);
    out
}

fn flatten_dialect_atoms(nodes: Vec<Node>, source: &str) -> Vec<DialectAtom> {
    let mut atoms = Vec::new();
    for node in nodes {
        if !is_splittable_text(&node, source) {
            atoms.push(DialectAtom::Node(node));
            continue;
        }
        let base = node.range.start;
        let len = node.range.end - base;
        let bytes = source[node.range.clone()].as_bytes();
        // `~~` 双波浪不产定界符(标准删除线语境,或未配对的字面),并入后续文本段。
        let mut text_start = 0usize;
        let mut pos = 0usize;
        while pos < len {
            let Some(rel) = bytes[pos..]
                .iter()
                .position(|byte| matches!(byte, b'*' | b'~' | b'^'))
            else {
                break;
            };
            let at = pos + rel;
            let (marker, skip) = match bytes[at] {
                b'*' if bytes.get(at + 1) == Some(&b'*') => (DialectMarker::Bold, 2),
                b'*' => (DialectMarker::Emphasis, 1),
                b'~' if bytes.get(at + 1) == Some(&b'~') => {
                    pos = at + 2;
                    continue;
                }
                b'~' => (DialectMarker::Sub, 1),
                _ => (DialectMarker::Sup, 1),
            };
            if at > text_start {
                atoms.push(DialectAtom::Text {
                    start: base + text_start,
                    end: base + at,
                });
            }
            atoms.push(DialectAtom::Delim {
                start: base + at,
                marker,
            });
            pos = at + skip;
            text_start = pos;
        }
        if text_start < len {
            atoms.push(DialectAtom::Text {
                start: base + text_start,
                end: base + len,
            });
        }
    }
    atoms
}

/// CJK 表意或标点(方言触发范围;ASCII 与其他字母文字不在内)。
fn is_cjk_char(ch: char) -> bool {
    matches!(ch as u32,
        0x3000..=0x303F            // CJK 符号与标点(。、《》…)
        | 0x3040..=0x30FF          // 假名
        | 0x3400..=0x4DBF          // 表意扩展 A
        | 0x4E00..=0x9FFF          // 统一表意
        | 0xAC00..=0xD7AF          // 谚文
        | 0xF900..=0xFAFF          // 兼容表意
        | 0xFF00..=0xFFEF          // 全角形式
        | 0x2013..=0x2014          // – —
        | 0x2018..=0x201D          // ‘ ’ “ ”
        | 0x2026                   // …
        | 0x00B7) // · 间隔号
}

/// CJK 标点(定界符内侧紧贴判定;表意文字本身不算标点)。
pub(super) fn is_cjk_punct(ch: char) -> bool {
    matches!(ch as u32,
        0x3000..=0x303F            // CJK 符号与标点
        | 0xFF01..=0xFF0F          // 全角 ！＂＃…
        | 0xFF1A..=0xFF20          // 全角 ：；＜＝＞？＠
        | 0xFF3B..=0xFF40          // 全角 ［＼］＾＿｀
        | 0xFF5B..=0xFF65          // 全角 ｛｜｝～
        | 0x2013..=0x2014          // – —
        | 0x2018..=0x201D          // ‘ ’ “ ”
        | 0x2026                   // …
        | 0x00B7) // ·
}
