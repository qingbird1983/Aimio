//! 编辑态显示 Markdown 标记（`MarkVisibility::Shown`）：按行内原子样式/链接合成规范标记，
//! 以次要色排入展示文本；标记 span 为 `ModelMap::Synthetic`，不占模型偏移。

use std::ops::Range;

use crate::ports::TextEngine;
use crate::scene::{Color, FontSpec as Font};

use super::inline::font_box;
use super::inline_flat::{FlatInline, FlatNode};
use super::types::{ModelMap, Span};

/// 标记显隐：单个原子是否显现哪类标记。
#[derive(Clone, Copy, Default)]
pub(super) struct RevealFlags {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) delete: bool,
    pub(super) highlight: bool,
    pub(super) sub: bool,
    pub(super) sup: bool,
    pub(super) code: bool,
    pub(super) link: bool,
    pub(super) markup: bool,
}

impl RevealFlags {
    pub(super) fn all() -> Self {
        Self {
            bold: true,
            italic: true,
            delete: true,
            highlight: true,
            sub: true,
            sup: true,
            code: true,
            link: true,
            markup: true,
        }
    }
}

/// 原子的模型字节范围（`InlineSource` 投影；合成内容无范围）。
pub(super) fn atom_model_range(atom: &FlatInline) -> Option<Range<usize>> {
    match &atom.source {
        crate::semantic::source::InlineSource::Text(pieces) => {
            let mut found: Option<Range<usize>> = None;
            for piece in pieces {
                let Some(offset) = piece.offset else { continue };
                let end = offset + piece.raw_len;
                found = Some(match found {
                    Some(range) => range.start.min(offset)..range.end.max(end),
                    None => offset..end,
                });
            }
            found.filter(|range| !range.is_empty())
        }
        crate::semantic::source::InlineSource::Anchor(offset) => {
            Some(*offset..*offset + '\u{FFFC}'.len_utf8())
        }
        _ => None,
    }
}

/// 连续为真的样式 run：源区间被 pin/reveal 覆盖时整段显现标记。
fn mark_bool_runs(
    atoms: &[FlatInline],
    ranges: &[Option<Range<usize>>],
    visible: &dyn Fn(&Range<usize>) -> bool,
    flags: &mut [RevealFlags],
    predicate: impl Fn(&FlatInline) -> bool,
    apply: impl Fn(&mut RevealFlags),
) {
    let mut index = 0usize;
    while index < atoms.len() {
        if !predicate(&atoms[index]) {
            index += 1;
            continue;
        }
        let start = index;
        let mut lo = usize::MAX;
        let mut hi = 0usize;
        while index < atoms.len() && predicate(&atoms[index]) {
            if let Some(range) = &ranges[index] {
                lo = lo.min(range.start);
                hi = hi.max(range.end);
            }
            index += 1;
        }
        if lo != usize::MAX && lo <= hi && visible(&(lo..hi)) {
            for flag in &mut flags[start..index] {
                apply(flag);
            }
        }
    }
}

/// 方言原子（WikiLink 等）的源区间被 pin/reveal 覆盖时显示原语法标记。
fn mark_markup_runs(
    atoms: &[FlatInline],
    ranges: &[Option<Range<usize>>],
    visible: &dyn Fn(&Range<usize>) -> bool,
    flags: &mut [RevealFlags],
) {
    let mut index = 0usize;
    while index < atoms.len() {
        if atoms[index].markup.is_none() {
            index += 1;
            continue;
        }
        let start = index;
        let mut lo = usize::MAX;
        let mut hi = 0usize;
        while index < atoms.len() && atoms[index].markup.is_some() {
            if let Some(range) = &ranges[index] {
                lo = lo.min(range.start);
                hi = hi.max(range.end);
            }
            index += 1;
        }
        if lo != usize::MAX && lo <= hi && visible(&(lo..hi)) {
            for flag in &mut flags[start..index] {
                flag.markup = true;
            }
        }
    }
}

/// 连续同一链接目标的 run：源区间被 pin/reveal 覆盖时显现 `[` 与 `](url)`。
fn mark_link_runs(
    atoms: &[FlatInline],
    ranges: &[Option<Range<usize>>],
    visible: &dyn Fn(&Range<usize>) -> bool,
    flags: &mut [RevealFlags],
) {
    let mut index = 0usize;
    while index < atoms.len() {
        let Some(key) = atoms[index].link_markup.as_deref() else {
            index += 1;
            continue;
        };
        let start = index;
        let mut lo = usize::MAX;
        let mut hi = 0usize;
        while index < atoms.len() && atoms[index].link_markup.as_deref() == Some(key) {
            if let Some(range) = &ranges[index] {
                lo = lo.min(range.start);
                hi = hi.max(range.end);
            }
            index += 1;
        }
        if lo != usize::MAX && lo <= hi && visible(&(lo..hi)) {
            for flag in &mut flags[start..index] {
                flag.link = true;
            }
        }
    }
}

/// 区间驱动的标记显隐：每个原子的源区间是否被 pin/reveal 覆盖。
pub(super) fn visible_flags(
    atoms: &[FlatInline],
    ranges: &[Option<Range<usize>>],
    visible: &dyn Fn(&Range<usize>) -> bool,
) -> Vec<RevealFlags> {
    let mut flags = vec![RevealFlags::default(); atoms.len()];
    mark_bool_runs(
        atoms,
        ranges,
        visible,
        &mut flags,
        |a| a.style.bold,
        |f| f.bold = true,
    );
    mark_bool_runs(
        atoms,
        ranges,
        visible,
        &mut flags,
        |a| a.style.italic,
        |f| f.italic = true,
    );
    mark_bool_runs(
        atoms,
        ranges,
        visible,
        &mut flags,
        |a| a.style.delete,
        |f| f.delete = true,
    );
    mark_bool_runs(
        atoms,
        ranges,
        visible,
        &mut flags,
        |a| a.style.highlight,
        |f| f.highlight = true,
    );
    mark_bool_runs(
        atoms,
        ranges,
        visible,
        &mut flags,
        |a| a.sub || a.style.sub,
        |f| f.sub = true,
    );
    mark_bool_runs(
        atoms,
        ranges,
        visible,
        &mut flags,
        |a| a.sup || a.style.sup,
        |f| f.sup = true,
    );
    mark_bool_runs(
        atoms,
        ranges,
        visible,
        &mut flags,
        |a| matches!(a.node, FlatNode::InlineCode(_)),
        |f| f.code = true,
    );
    mark_link_runs(atoms, ranges, visible, &mut flags);
    mark_markup_runs(atoms, ranges, visible, &mut flags);
    flags
}

/// 行内样式状态（相邻原子 diff 后生成最少开闭标记；链接目标变化单独开关）。
#[derive(Clone, Default, PartialEq)]
pub(super) struct RunState {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) delete: bool,
    pub(super) highlight: bool,
    pub(super) sub: bool,
    pub(super) sup: bool,
    pub(super) code: bool,
    pub(super) link_markup: Option<String>,
    pub(super) markup: Option<(usize, String, String)>,
}

impl RunState {
    /// 文本类原子的标记状态；对象原子返回 `None`（对象前后关闭/重开标记）。
    pub(super) fn from_atom(atom: &FlatInline) -> Option<Self> {
        let code = match &atom.node {
            FlatNode::Text(_) => false,
            FlatNode::InlineCode(_) => true,
            _ => return None,
        };
        let sup = atom.style.sup || atom.sup;
        let sub = (atom.style.sub || atom.sub) && !sup;
        Some(Self {
            bold: atom.style.bold,
            italic: atom.style.italic,
            delete: atom.style.delete,
            highlight: atom.style.highlight,
            sub,
            sup,
            code,
            link_markup: atom.link_markup.clone(),
            markup: atom.markup.clone(),
        })
    }
}

fn marker_span(
    range: std::ops::Range<usize>,
    font: Font,
    muted: Color,
    engine: &dyn TextEngine,
) -> Span {
    let (_, x_height) = font_box(engine, font);
    let raw_len = range.end.saturating_sub(range.start);
    Span {
        range,
        model: ModelMap::Synthetic,
        raw_len,
        font,
        color: muted,
        bg: None,
        bg_radius: 0.0,
        border: None,
        pad_x: 0.0,
        strike: false,
        underline: false,
        link: None,
        hidden: false,
        shift: 0.0,
        x_height,
        atom_w: None,
        math: None,
        math_label: None,
    }
}

pub(super) fn push_marker(
    text: &mut String,
    spans: &mut Vec<Span>,
    marker: &str,
    font: Font,
    muted: Color,
    engine: &dyn TextEngine,
) {
    if marker.is_empty() {
        return;
    }
    let start = text.len();
    text.push_str(marker);
    spans.push(marker_span(start..text.len(), font, muted, engine));
}

/// 同一插入点先关旧标记再开新标记（顺序与旧编辑显示态 `edit::markup` 一致）。
#[allow(clippy::too_many_arguments)]
pub(super) fn transition(
    text: &mut String,
    spans: &mut Vec<Span>,
    prev: &RunState,
    cur: &RunState,
    font: Font,
    muted: Color,
    engine: &dyn TextEngine,
) {
    if prev == cur {
        return;
    }
    let mut marker = String::new();
    if prev.code && !cur.code {
        marker.push('`');
    }
    if prev.highlight && !cur.highlight {
        marker.push_str("==");
    }
    if prev.delete && !cur.delete {
        marker.push_str("~~");
    }
    if prev.sub && !cur.sub {
        marker.push('~');
    }
    if prev.sup && !cur.sup {
        marker.push('^');
    }
    if prev.italic && !cur.italic {
        marker.push('*');
    }
    if prev.bold && !cur.bold {
        marker.push_str("**");
    }
    if prev.link_markup != cur.link_markup
        && let Some(close) = &prev.link_markup
    {
        marker.push_str(close);
    }
    if prev.link_markup != cur.link_markup && cur.link_markup.is_some() {
        marker.push('[');
    }
    if prev.markup != cur.markup {
        if let Some((_, _, close)) = &prev.markup {
            marker.push_str(close);
        }
        if let Some((_, open, _)) = &cur.markup {
            marker.push_str(open);
        }
    }
    if !prev.bold && cur.bold {
        marker.push_str("**");
    }
    if !prev.italic && cur.italic {
        marker.push('*');
    }
    if !prev.sup && cur.sup {
        marker.push('^');
    }
    if !prev.sub && cur.sub {
        marker.push('~');
    }
    if !prev.delete && cur.delete {
        marker.push_str("~~");
    }
    if !prev.highlight && cur.highlight {
        marker.push_str("==");
    }
    if !prev.code && cur.code {
        marker.push('`');
    }
    push_marker(text, spans, &marker, font, muted, engine);
}

pub(super) fn heading_prefix(level: u8) -> String {
    let level = level.clamp(1, 6) as usize;
    format!("{} ", "#".repeat(level))
}
