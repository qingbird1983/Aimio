//! 含行内公式的段落/标题：自绘行内混排（文本 runs + 公式盒子），支持选区与原文复制。
//!
//! `rich_text` 的 runs 不能嵌入自绘盒子，因此含 `InlineMath` 的段落改走这里：展开行内节点
//! 为 token → 按可用宽度贪心折行 → 一个 `canvas` 整段绘制。段落行高保持传入的
//! `line_height`；表格单元格由 [`render_cell`] 按实测公式墨迹撑开行盒。
//! 不含公式的段落仍走 `md_inline::render_runs_weighted`（零回归）。

use std::rc::Rc;

use aimio_md::{Document, Node};
use cpui::{Align, Font, Key, Sizing, Ui};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::footnote::FootnoteIndex;
use crate::preview::math::MathCache;
use crate::preview::md_view::{LinkClick, click_link};

#[path = "inline_layout.rs"]
mod layout;
#[path = "inline_select.rs"]
mod select;
#[path = "inline_source.rs"]
mod source;

// 段落布局产物给 math::MathCache 的段落缓存用（审计 16·5）。
pub(crate) use layout::ParagraphRender;

/// 段落/标题的文本规格（来自排版规格表）。
#[derive(Clone, Copy)]
pub(crate) struct TextStyle {
    pub(crate) size: f32,
    pub(crate) line_height: f32,
    /// 显式字重（标题 500；正文 `None`）。
    pub(crate) weight: Option<u16>,
}

fn block_source_range(doc: &Document, node: &Node) -> (usize, usize) {
    let range = node.range();
    let raw = doc.slice(node);
    let lead = raw.len() - raw.trim_start().len();
    let trail = raw.len() - raw.trim_end().len();
    let start = range.start + lead;
    let end = range.end.saturating_sub(trail).max(start);
    (start, end)
}

/// 渲染含行内公式的段落/标题（调用方先用 `math::has_inline_math` 分流）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_paragraph(
    ui: &mut Ui<'_>,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    style: TextStyle,
    links: &mut Option<LinkClick>,
    footnotes: &FootnoteIndex,
    cache: &mut MathCache,
) {
    let system = ui.font_system().clone();
    let available = ui.available_width().max(1.0);
    // 段落级缓存（审计 16·5）：`source::collect` 内 `source_chars` 对长段落是
    // O(n²) 字节扫描、`layout_tokens` 逐 token measure——两者只应在缓存 miss
    // 时发生一次；编辑改文本 / 改字号 / 改窗宽都会换键。
    let paragraph_key: super::ParagraphKey = (
        doc.slice(node).to_owned(),
        style.size.to_bits(),
        style.weight.unwrap_or(0) as u32,
        style.line_height.to_bits(),
        available.to_bits(),
        colors.is_dark,
    );
    let rendered = match cache.paragraph_lookup(&paragraph_key) {
        Some(hit) => hit,
        None => {
            let mut tokens = Vec::new();
            source::collect(
                doc,
                node.children(),
                source::Style::with_weight(style.weight),
                &None,
                footnotes,
                colors,
                &mut tokens,
            );
            let (lines, hits) = layout::layout_tokens(
                tokens,
                &system,
                available,
                style,
                colors,
                cache,
                Align::Start,
            );
            let rendered = Rc::new(layout::ParagraphRender { lines, hits });
            cache.paragraph_store(paragraph_key, Rc::clone(&rendered));
            rendered
        }
    };
    let lines = &rendered.lines;
    let hits = &rendered.hits;
    let line_height = style.line_height;
    let height = lines.len().max(1) as f32 * line_height;
    let base = system.metrics(Font::ui(style.size));
    let baseline = (line_height - (base.ascent + base.descent)) / 2.0 + base.ascent;
    if colors.still {
        // 缩略静态：只画无选区、禁命中（不注册交互画布）。
        let label = doc.slice(node).trim().to_owned();
        ui.canvas(Sizing::FILL, height)
            .pointer_events_none()
            .aria_label(label)
            .paint(|p| {
                layout::draw_lines(p, lines, line_height, baseline, &system, None);
            });
        return;
    }
    let (block_start, block_end) = block_source_range(doc, node);
    let key = ("math-inline-selection", node.range().start);
    let pointer = ui.pointer();
    let pinput = select::PointerInput {
        pointer,
        pressed: ui.input().pressed,
        down: ui.input().down,
        released: ui.input().released,
        shift: ui.input().shift,
    };
    let mut state = ui.local_mut(key, select::SelectionState::default, |state| {
        select::update(state, pinput, lines, line_height, block_start, block_end);
        state.clone()
    });
    let selection = state.range();
    let label = doc.slice(node).trim().to_owned();
    let response = ui
        .canvas(Sizing::FILL, height)
        .keys(&[Key::Copy, Key::SelectAll])
        .aria_label(label)
        .paint(|p| {
            layout::draw_lines(p, lines, line_height, baseline, &system, selection);
        });
    state.rect = response.rect();
    state.focused = response.focused();
    let mut changed = false;
    if response.focused() && ui.key_pressed_on(&response, Key::SelectAll) {
        state.anchor = block_start;
        state.focus = block_end;
        changed = true;
    }
    if response.focused()
        && ui.key_pressed_on(&response, Key::Copy)
        && let Some((start, end)) = state.range()
        && let Some(text) = doc.source().get(start..end)
    {
        ui.copy_text(text.to_owned());
    }
    if response.clicked()
        && let Some((px, py)) = ui.pointer()
    {
        let rect = response.rect();
        let (x, y) = (px - rect.x, py - rect.y);
        if let Some((_, url)) = hits.iter().find(|(r, _)| r.contains(x, y)) {
            click_link(url, links);
        }
    }
    if changed {
        ui.request_repaint();
    }
    ui.local_mut(key, select::SelectionState::default, |stored| {
        *stored = state;
    });
}

/// 表格单元格：行内混排 + GFM 对齐，返回实测内容高度（调用方用于行高）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_cell(
    ui: &mut Ui<'_>,
    doc: &Document,
    cell: &Node,
    colors: &ReadingStyle,
    style: TextStyle,
    align: Align,
    available: f32,
    footnotes: &FootnoteIndex,
    cache: &mut MathCache,
) -> f32 {
    let mut tokens = Vec::new();
    source::collect(
        doc,
        cell.children(),
        source::Style::with_weight(style.weight),
        &None,
        footnotes,
        colors,
        &mut tokens,
    );
    let system = ui.font_system().clone();
    let available = available.max(1.0);
    let (lines, _) = layout::layout_tokens(tokens, &system, available, style, colors, cache, align);
    let line_height = layout::line_height_for_formulas(&lines, style, &system);
    let height = lines.len().max(1) as f32 * line_height;
    let base = system.metrics(Font::ui(style.size));
    let baseline = (line_height - (base.ascent + base.descent)) / 2.0 + base.ascent;
    let label = doc.slice(cell).trim().to_owned();
    let canvas = ui.canvas(Sizing::FILL, height);
    let canvas = if colors.still {
        canvas.pointer_events_none()
    } else {
        canvas
    };
    let _ = canvas.aria_label(label).paint(|p| {
        layout::draw_lines(p, &lines, line_height, baseline, &system, None);
    });
    height
}

#[cfg(test)]
#[path = "inline_tests.rs"]
mod tests;
