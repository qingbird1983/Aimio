//! 编辑态显示 Markdown 标记（`MarkVisibility::Shown`）：按行内原子样式/链接合成规范标记，
//! 以次要色排入展示文本；标记 span 为 `ModelMap::Synthetic`，不占模型偏移。

use crate::ports::TextEngine;
use crate::scene::{Color, FontSpec as Font};

use super::inline::font_box;
use super::inline_flat::{FlatInline, FlatNode};
use super::types::{ModelMap, Span};

/// 行内样式状态（相邻原子 diff 后生成最少开闭标记；链接目标变化单独开关）。
#[derive(Clone, Default, PartialEq)]
pub(super) struct RunState {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) delete: bool,
    pub(super) highlight: bool,
    pub(super) code: bool,
    pub(super) link_markup: Option<String>,
}

impl RunState {
    /// 文本类原子的标记状态；对象原子返回 `None`（对象前后关闭/重开标记）。
    pub(super) fn from_atom(atom: &FlatInline) -> Option<Self> {
        let code = match &atom.node {
            FlatNode::Text(_) => false,
            FlatNode::InlineCode(_) => true,
            _ => return None,
        };
        Some(Self {
            bold: atom.style.bold,
            italic: atom.style.italic,
            delete: atom.style.delete,
            highlight: atom.style.highlight,
            code,
            link_markup: atom.link_markup.clone(),
        })
    }
}

fn marker_span(
    range: std::ops::Range<usize>,
    font: Font,
    muted: Color,
    engine: &dyn TextEngine,
) -> Span {
    let (own_baseline, x_height) = font_box(engine, font);
    Span {
        range,
        model: ModelMap::Synthetic,
        font,
        color: muted,
        bg: None,
        bg_radius: 0.0,
        border: None,
        pad_x: 0.0,
        strike: false,
        link: None,
        hidden: false,
        shift: 0.0,
        own_baseline,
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
    if !prev.bold && cur.bold {
        marker.push_str("**");
    }
    if !prev.italic && cur.italic {
        marker.push('*');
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
