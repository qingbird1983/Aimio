//! 行内绘制项生成、命中与字符↔模型映射（Phase-12 W0 切片）。

use super::text::TextEngineExt;
use crate::document::{BlockId, DocPos};
use crate::ports::TextEngine;
use crate::scene::FontSpec as Font;

use super::inline::{self, InlineLayout, InlineLine};
use super::types::{Item, LinkEditTarget, ModelMap, Span};

/// 链接编辑目标：HTML 块文本链接按 raw `<a>` 序号；Markdown 文本链接指向 run 内部
/// 首个字符之后的模型偏移（保持在 UTF-8 字符边界且不与相邻链接 run 撞边界）。
fn link_edit(block: BlockId, span: &Span, slice: &str) -> Option<LinkEditTarget> {
    if let Some(ordinal) = span.link_anchor {
        return Some(LinkEditTarget::HtmlText { block, ordinal });
    }
    match &span.model {
        ModelMap::Consecutive(pos) => {
            let step = slice.chars().next().map_or(0, |ch| ch.len_utf8());
            let target = DocPos {
                offset: pos.offset + step,
                ..pos.clone()
            };
            Some(if span.inline_html_link {
                LinkEditTarget::InlineHtml(target)
            } else {
                LinkEditTarget::Text(target)
            })
        }
        _ => None,
    }
}

/// 链接热点：下划线位置与旧预览 `inline_text::build_links` 同口径。
#[allow(clippy::too_many_arguments)]
fn link_item(
    rect: crate::scene::Rect,
    url: String,
    label: String,
    baseline: f32,
    font: Font,
    color: crate::scene::Color,
    engine: &dyn TextEngine,
    edit: Option<LinkEditTarget>,
) -> Item {
    let descent = engine.font_metrics(font).descent;
    Item::Link {
        rect,
        url,
        label,
        underline_y: baseline + (descent * 0.4).max(1.0) - rect.y,
        thickness: (font.size / 14.0).max(1.0),
        color,
        edit,
    }
}

pub(crate) fn items(
    layout: &InlineLayout,
    engine: &dyn TextEngine,
    origin_x: f32,
    origin_y: f32,
    block: BlockId,
) -> Vec<Item> {
    let mut out = Vec::new();
    items_into(&mut out, layout, engine, origin_x, origin_y, block);
    out
}

/// 把行内绘制项追加到既有列表（代码块逐行生成时不分配临时 Vec）。
pub(crate) fn items_into(
    out: &mut Vec<Item>,
    layout: &InlineLayout,
    engine: &dyn TextEngine,
    origin_x: f32,
    origin_y: f32,
    block: BlockId,
) {
    let measure = |font: Font, s: &str| engine.width(font, s);
    for line in &layout.lines {
        let line_y = origin_y + line.top;
        let baseline_y = line_y + layout.baseline;
        let mut x = origin_x + line.x;
        for span in inline::spans_in_range(&layout.spans, line.range.clone()) {
            if span.hidden {
                continue;
            }
            let lo = line.range.start.max(span.range.start);
            let hi = line.range.end.min(span.range.end);
            if lo >= hi {
                continue;
            }
            let Some(slice) = layout.text.get(lo..hi) else {
                continue;
            };
            if slice.is_empty() {
                continue;
            }
            let lead = if lo == span.range.start {
                span.pad_x
            } else {
                0.0
            };
            let trail = if hi == span.range.end {
                span.pad_x
            } else {
                0.0
            };
            let w = match span.atom_w {
                Some(atom) => atom,
                None => measure(span.font, slice),
            };
            // 全透明占位片段（空表格单元格锚点）：只占几何，不生成绘制项。
            if span.color.a <= 0.0 {
                x += lead + w + trail;
                continue;
            }
            if let Some(math) = &span.math {
                let anchor = match &span.model {
                    ModelMap::Anchor(pos) => Some(pos.clone()),
                    _ => None,
                };
                out.push(Item::Math {
                    vector: std::rc::Rc::new(crate::media::math::to_vector_asset(math)),
                    x: x + lead,
                    baseline_y: baseline_y + span.shift,
                    rect: crate::scene::Rect::new(x + lead, line_y, w, layout.line_h),
                    label: span.math_label.clone().unwrap_or_default(),
                    anchor,
                });
                if let Some(url) = &span.link {
                    out.push(link_item(
                        crate::scene::Rect::new(
                            x + lead,
                            baseline_y + span.shift - span.font.size,
                            w,
                            span.font.size * 1.35,
                        ),
                        url.clone(),
                        slice.to_owned(),
                        baseline_y + span.shift,
                        span.font,
                        span.color,
                        engine,
                        link_edit(block, span, slice),
                    ));
                }
                x += lead + w + trail;
                continue;
            }
            if let Some(bg) = span.bg {
                let radius = span.bg_radius.min(layout.glyph_h * 0.5).max(0.0);
                let rect = crate::scene::Rect::new(
                    x,
                    line_y + layout.glyph_top,
                    lead + w + trail,
                    layout.glyph_h,
                );
                out.push(Item::Fill {
                    rect,
                    color: bg,
                    radius,
                });
                if let Some((border, width)) = span.border {
                    out.push(Item::Border {
                        rect,
                        color: border,
                        width,
                        radius,
                        inside: false,
                    });
                }
            }
            out.push(Item::Text {
                x: x + lead,
                baseline_y: baseline_y + span.shift,
                text: slice.to_owned(),
                font: span.font,
                color: span.color,
            });
            if let Some(url) = &span.link {
                out.push(link_item(
                    crate::scene::Rect::new(
                        x + lead,
                        baseline_y + span.shift - span.font.size,
                        w,
                        span.font.size * 1.35,
                    ),
                    url.clone(),
                    slice.to_owned(),
                    baseline_y + span.shift,
                    span.font,
                    span.color,
                    engine,
                    link_edit(block, span, slice),
                ));
            }
            if span.strike {
                let thickness = (span.font.size / 14.0).max(1.0);
                let sy = baseline_y + span.shift - span.x_height * 0.5 - thickness * 0.5;
                out.push(Item::Fill {
                    rect: crate::scene::Rect::new(x + lead, sy, w, thickness),
                    color: span.color,
                    radius: 0.0,
                });
            }
            x += lead + w + trail;
        }
    }
}

/// 行内位置命中：`x` 为相对文本左缘的局部坐标 → 字节偏移（含 span 首尾 padding）。
pub fn hit_line(
    engine: &dyn TextEngine,
    text: &str,
    spans: &[Span],
    line: &InlineLine,
    x: f32,
) -> usize {
    let fallback = Font::ui(14.0);
    let mut acc = 0.0f32;
    let mut offset = line.range.start.min(text.len());
    let end = line.range.end.min(text.len());
    let mut span_index = inline::first_span_index(spans, offset);
    while offset < end {
        let Some(ch) = text[offset..end].chars().next() else {
            break;
        };
        while spans
            .get(span_index)
            .is_some_and(|span| span.range.end <= offset)
        {
            span_index += 1;
        }
        let span = spans.get(span_index);
        let hidden = span.is_some_and(|span| span.hidden);
        let font = span.map_or(fallback, |span| span.font);
        let lead = if hidden {
            0.0
        } else {
            span.filter(|span| offset == span.range.start)
                .map_or(0.0, |span| span.pad_x)
        };
        let trail = if hidden {
            0.0
        } else {
            span.filter(|span| offset + ch.len_utf8() == span.range.end)
                .map_or(0.0, |span| span.pad_x)
        };
        let mut buf = [0u8; 4];
        let w = if hidden {
            0.0
        } else if let Some(atom) = span.and_then(|span| span.atom_w) {
            atom
        } else {
            engine.width(font, ch.encode_utf8(&mut buf))
        };
        if x < acc + lead + w * 0.5 {
            break;
        }
        acc += lead + w + trail;
        offset += ch.len_utf8();
    }
    offset.clamp(line.range.start.min(text.len()), end)
}

fn span_start(span: &Span) -> Option<DocPos> {
    match &span.model {
        ModelMap::Consecutive(start) | ModelMap::Anchor(start) => Some(start.clone()),
        ModelMap::Synthetic => None,
    }
}

fn span_end(span: &Span) -> Option<DocPos> {
    match &span.model {
        ModelMap::Consecutive(start) => Some(DocPos {
            offset: start.offset + (span.range.end - span.range.start),
            ..start.clone()
        }),
        ModelMap::Anchor(anchor) => Some(anchor.clone()),
        ModelMap::Synthetic => None,
    }
}

/// 展示文字位置 → 模型位置。落在合成标记上时映射到相邻正文边界
/// （优先后一个可映射片段的起点，否则前一个片段终点）。
pub fn model_at(spans: &[Span], text_len: usize, offset: usize) -> Option<DocPos> {
    if spans.is_empty() {
        return None;
    }
    let at = offset.min(text_len);
    let span = spans
        .iter()
        .find(|span| at >= span.range.start && at < span.range.end)
        // 叶末尾（如表格单元格末字之后、多叶拼接的换行前）：回落前一个 span 的结尾。
        .or_else(|| {
            spans
                .iter()
                .rev()
                .find(|span| !span.range.is_empty() && at == span.range.end)
        })
        .or_else(|| {
            spans
                .iter()
                .find(|span| !span.range.is_empty() && at == span.range.start)
        })?;
    match &span.model {
        ModelMap::Consecutive(start) => {
            let delta = at
                .saturating_sub(span.range.start)
                .min(span.range.end - span.range.start);
            Some(DocPos {
                block: start.block,
                path: start.path.clone(),
                offset: start.offset + delta,
            })
        }
        ModelMap::Anchor(pos) => Some(pos.clone()),
        ModelMap::Synthetic => spans
            .iter()
            .filter(|next| next.range.start >= span.range.end)
            .find_map(span_start)
            .or_else(|| {
                spans
                    .iter()
                    .rev()
                    .filter(|prev| prev.range.start < span.range.start)
                    .find_map(span_end)
            }),
    }
}

fn base_offset_for_model(spans: &[Span], pos: &DocPos) -> Option<usize> {
    // 行内对象（U+FFFC）之后的位置（如硬换行/对象末尾）映射到该对象展示范围末尾。
    let object_len = '\u{FFFC}'.len_utf8();
    let mut after_object = None;
    for span in spans {
        match &span.model {
            ModelMap::Consecutive(start) if start.block == pos.block && start.path == pos.path => {
                let end = start.offset + (span.range.end - span.range.start);
                if pos.offset >= start.offset && pos.offset <= end {
                    return Some(span.range.start + (pos.offset - start.offset));
                }
            }
            ModelMap::Anchor(anchor)
                if anchor.block == pos.block
                    && anchor.path == pos.path
                    && anchor.offset == pos.offset =>
            {
                return Some(span.range.start);
            }
            ModelMap::Anchor(anchor)
                if anchor.block == pos.block
                    && anchor.path == pos.path
                    && anchor.offset + object_len == pos.offset =>
            {
                after_object = Some(span.range.end);
            }
            _ => {}
        }
    }
    after_object
}

/// 模型位置 → 展示文字字节偏移；落在模型边界时越过紧随的合成标记
/// （光标位于开标记后、闭标记后）。仅连续文本片段精确匹配；合成片段按锚点落在起点。
pub fn offset_for_model(spans: &[Span], pos: &DocPos) -> Option<usize> {
    let mut offset = base_offset_for_model(spans, pos)?;
    while let Some(marker) = spans
        .iter()
        .find(|span| span.range.start == offset && matches!(span.model, ModelMap::Synthetic))
    {
        if marker.range.end <= offset {
            break;
        }
        offset = marker.range.end;
    }
    Some(offset)
}

/// 模型位置 → 展示偏移（不越过该模型边界紧随的合成标记）：选区终点用。
pub fn offset_for_model_before(spans: &[Span], pos: &DocPos) -> Option<usize> {
    base_offset_for_model(spans, pos)
}
