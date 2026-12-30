//! 含行内公式的叶子混排（Phase-12 W1）：富文本 runs + 公式盒 → 与预览
//! `preview::math::inline` 同口径的 token 折行、绘制项跨度与模型映射。
//!
//! 规则对齐：ASCII 单词/CJK 单字/空格 token；公式盒不可拆分；段落/标题行高保持
//! `line_height`（表格单元格按公式墨迹撑高行盒）。

use std::ops::Range;
use std::rc::Rc;

use crate::ports::TextEngine;
use crate::scene::{Align, Color, FontSpec as Font};

use super::style::RenderStyle;
use super::text::TextEngineExt;
use crate::media::math::MathBox;
use crate::render::colors::DocumentColors;

use super::inline::{InlineLayout, InlineLine, Leaf, font_box};
use super::types::{ModelMap, Span};

pub(super) enum Kind {
    Text {
        font: Font,
        color: Color,
        bg: Option<Color>,
        strike: bool,
        link: Option<String>,
    },
    Code {
        font: Font,
        color: Color,
        strike: bool,
    },
    Formula {
        math: Rc<MathBox>,
        label: String,
    },
}

pub(super) struct Tok {
    pub(super) display: String,
    pub(super) model: ModelMap,
    pub(super) raw_len: usize,
    pub(super) width: f32,
    pub(super) kind: Kind,
}

impl Tok {
    pub(super) fn is_space(&self) -> bool {
        self.display == " " && matches!(&self.kind, Kind::Text { .. })
    }

    fn is_break(&self) -> bool {
        self.display == "\n"
    }
}

/// 行内公式布局主入口（由 `inline::layout` 在检测到 `InlineObject::Math` 时调用）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout(
    leaf: &Leaf<'_>,
    style: &RenderStyle,
    engine: &dyn TextEngine,
    base_font: Font,
    size: f32,
    base_color: Color,
    line_h: f32,
    width: f32,
    align: Align,
) -> InlineLayout {
    let colors = style.colors;
    let typo = &style.typo;
    let mut tokens: Vec<Tok> = Vec::new();
    super::math_inline_source::collect(
        leaf,
        typo,
        &colors,
        engine,
        base_font.weight,
        size,
        base_color,
        &mut tokens,
    );
    let available = width.max(1.0);
    let mut lines: Vec<Vec<(f32, Tok)>> = vec![Vec::new()];
    let mut breaks: Vec<bool> = vec![false];
    let mut x = 0.0f32;
    for tok in tokens {
        if tok.is_break() {
            lines.push(Vec::new());
            breaks.push(true);
            x = 0.0;
            continue;
        }
        if tok.is_space() {
            if x <= 0.0 {
                continue;
            }
            if x + tok.width > available {
                lines.push(Vec::new());
                breaks.push(true);
                x = 0.0;
                continue;
            }
            let w = tok.width;
            lines.last_mut().expect("line exists").push((x, tok));
            x += w;
            continue;
        }
        if x > 0.0 && x + tok.width > available {
            lines.push(Vec::new());
            breaks.push(true);
            x = 0.0;
        }
        let w = tok.width;
        lines.last_mut().expect("line exists").push((x, tok));
        x += w;
    }

    // 表格单元格：含公式时把行盒撑到足以容纳公式墨迹（与预览 `line_height_for_formulas` 同口径）。
    let mut line_height = line_h;
    if leaf.cell {
        let base = engine.font_metrics(Font::ui(size));
        let text_h = base.ascent + base.descent;
        for line in &lines {
            for (_, tok) in line {
                if let Kind::Formula { math, .. } = &tok.kind {
                    let top = 2.0 * (math.asc - base.ascent) + text_h + 1.0;
                    let bottom = 2.0 * (base.ascent + math.desc) - text_h + 1.0;
                    line_height = line_height.max(top).max(bottom);
                }
            }
        }
    }

    let mut text = String::new();
    let mut spans: Vec<Span> = Vec::new();
    let mut out_lines: Vec<InlineLine> = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        if index > 0 && breaks.get(index).copied().unwrap_or(true) {
            text.push('\n');
        }
        let line_start = text.len();
        let line_w = line
            .iter()
            .map(|(x, tok)| x + tok.width)
            .fold(0.0f32, f32::max);
        let shift = match align {
            Align::Center => ((available - line_w) * 0.5).max(0.0),
            Align::Right => (available - line_w).max(0.0),
            _ => 0.0,
        };
        for (_, tok) in line {
            let start = text.len();
            text.push_str(&tok.display);
            let end = text.len();
            spans.push(span_for(
                tok,
                start..end,
                engine,
                colors,
                colors.inline_fill,
            ));
        }
        out_lines.push(InlineLine {
            range: line_start..text.len(),
            x: shift,
            top: index as f32 * line_height,
        });
    }
    if out_lines.is_empty() {
        out_lines.push(InlineLine {
            range: 0..0,
            x: 0.0,
            top: 0.0,
        });
    }
    let base_metrics = engine.font_metrics(Font::ui(size));
    let baseline =
        (line_height - (base_metrics.ascent + base_metrics.descent)) / 2.0 + base_metrics.ascent;
    let metrics = engine.font_metrics(base_font);
    let glyph_h = (metrics.ascent + metrics.descent).ceil();
    let glyph_top = (line_height - glyph_h) * 0.5;
    let height = out_lines.len().max(1) as f32 * line_height;
    InlineLayout {
        text,
        spans,
        lines: out_lines,
        height,
        line_h: line_height,
        baseline,
        glyph_top,
        glyph_h,
    }
}

/// 含公式段落有公式布局失败回退为原文时：补整段 Role::Image 无障碍节点（预览口径）。
pub(super) fn paragraph_fallback_a11y(
    ctx: &super::layout::Ctx<'_>,
    out: &mut super::layout::BuiltBlock,
    items_before: usize,
    block: &crate::semantic::LayoutBlock,
    atoms: &[super::inline_flat::FlatInline],
    rect: crate::scene::Rect,
) {
    let formulas = atoms
        .iter()
        .filter(|atom| matches!(atom.node, super::inline_flat::FlatNode::Math(_)))
        .count();
    let built = out.items[items_before..]
        .iter()
        .filter(|item| matches!(item, super::types::Item::Math { .. }))
        .count();
    if built < formulas {
        let label = ctx
            .source
            .get(block.source.clone())
            .unwrap_or("")
            .trim()
            .to_owned();
        out.items.push(super::types::Item::A11yImage {
            rect,
            label,
            anchor: None,
        });
    }
}

fn span_for(
    tok: &Tok,
    range: Range<usize>,
    engine: &dyn TextEngine,
    colors: DocumentColors,
    code_fill: Color,
) -> Span {
    let (font, color, bg, bg_radius, pad_x, strike, link, atom_w, math, math_label) =
        match &tok.kind {
            Kind::Text {
                font,
                color,
                bg,
                strike,
                link,
            } => (
                *font,
                *color,
                *bg,
                if bg.is_some() { 2.0 } else { 0.0 },
                0.0,
                *strike,
                link.clone(),
                None,
                None,
                None,
            ),
            Kind::Code {
                font,
                color,
                strike,
            } => (
                *font,
                *color,
                Some(code_fill),
                3.0,
                3.0,
                *strike,
                None,
                None,
                None,
                None,
            ),
            Kind::Formula { math, label } => (
                Font::ui(12.0),
                colors.text,
                None,
                0.0,
                0.0,
                false,
                None,
                Some(tok.width),
                Some(math.clone()),
                Some(label.clone()),
            ),
        };
    let (own_baseline, x_height) = font_box(engine, font);
    // 预览 math::inline 的文本以 `baseline - ascent` 定位；基座 Item::Text 以行盒基线减
    // 字形自身基线定位，故补 shift 使两者换算后的字形顶一致（公式盒保持基线不变）。
    let shift = if math.is_some() {
        0.0
    } else {
        own_baseline - engine.font_metrics(font).ascent
    };
    Span {
        range,
        model: tok.model.clone(),
        raw_len: tok.raw_len,
        font,
        color,
        bg,
        bg_radius,
        pad_x,
        border: None,
        strike,
        underline: false,
        link,
        hidden: false,
        shift,
        x_height,
        atom_w,
        math,
        math_label,
    }
}
