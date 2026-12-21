//! 编辑页绘制项生成（Phase-12 M4b）：由叶布局几何产出核心 `Item`（块内坐标：x 相对正文列左、
//! y 相对块顶）。`pre_items` 在选区/查找高亮之下，`items` 为主文本与预览（前景）。

use crate::scene::{Corners, FontSpec as Font, IconName, Rect};
use crate::typeset::quote::quoted_head;
use crate::typeset::text::TextEngineExt;
use crate::typeset::types::Item;

use super::EditEnv;
use super::display::{DisplayBlock, DisplayKind, Marker, SourceKind};
use super::image::{ImageLayoutKind, ImageVisual, image_radius};
use super::inline::{
    self, Line, OBJECT_PAD, StyleSpan, baseline_in, font_box, span_piece, spans_in_range,
};
use super::layout::{BlockLayout, PreviewMedia};

#[derive(Clone, Copy)]
pub(super) struct LineBox {
    pub(super) line_h: f32,
    pub(super) baseline: f32,
    pub(super) glyph_top: f32,
    pub(super) glyph_h: f32,
}

impl LineBox {
    fn of(layout: &BlockLayout) -> Self {
        Self {
            line_h: layout.line_h,
            baseline: layout.baseline,
            glyph_top: layout.glyph_top,
            glyph_h: layout.glyph_h,
        }
    }
}

pub(super) fn emit_block(env: &EditEnv<'_>, block: &DisplayBlock, layout: &mut BlockLayout) {
    layout.pre_items.clear();
    layout.items.clear();
    emit_decorations(env, block, layout);
    emit_markers(env, block, layout);
    if !(block.kind == DisplayKind::Paragraph && layout.image.is_some()) {
        emit_inline(
            env,
            &layout.display_text,
            &layout.spans,
            &layout.lines,
            layout.text_x,
            layout.top_pad,
            LineBox::of(layout),
            &mut layout.items,
        );
    }
    emit_preview(env, block, layout);
}

fn emit_decorations(env: &EditEnv<'_>, block: &DisplayBlock, layout: &mut BlockLayout) {
    let typo = env.typo();
    let colors = env.colors();
    if layout.card {
        let spec = typo.code;
        let x = layout.card_x;
        let w = layout.card_w;
        let h = layout.card_h;
        let radius = if block.kind == DisplayKind::Code {
            spec.radius
        } else {
            spec.fallback_radius
        };
        layout.pre_items.push(Item::Fill {
            rect: Rect::new(x, 0.0, w, h),
            color: colors.code_fill,
            radius,
        });
        if block.kind == DisplayKind::Code {
            let header_h = spec.header_height;
            let head_h = (header_h - 1.0).max(1.0);
            layout.pre_items.push(Item::FillCorners {
                rect: Rect::new(x, 0.0, w, head_h),
                color: colors.code_header_fill,
                corners: Corners {
                    top_left: radius,
                    top_right: radius,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                },
            });
            layout.pre_items.push(Item::Fill {
                rect: Rect::new(x, head_h, w, 1.0),
                color: colors.code_header_divider,
                radius: 0.0,
            });
            if let Some(pill) = layout.chrome_pill {
                let label = super::code::code_pill_label(block.code_lang.as_deref());
                let font = Font::ui(spec.header_size).weight(500);
                let text_w = env.engine.width(font, &label);
                let px = x + pill.x;
                let py = pill.y;
                layout.pre_items.push(Item::Fill {
                    rect: Rect::new(px, py, pill.width, pill.height),
                    color: colors.code_pill_fill,
                    radius: spec.pill_radius,
                });
                let baseline = py + baseline_in(&env.engine.font_metrics(font), pill.height);
                layout.pre_items.push(Item::Text {
                    x: px + (pill.width - text_w) * 0.5,
                    baseline_y: baseline,
                    text: label,
                    font,
                    color: colors.code_header_ink,
                });
            }
            if let Some(copy) = layout.chrome_copy {
                let rect = Rect::new(x + copy.x, copy.y, copy.width, copy.height);
                if layout.copied {
                    layout.pre_items.push(Item::Fill {
                        rect,
                        color: colors.code_copied_fill,
                        radius: spec.pill_radius,
                    });
                }
                let inset = (copy.width * 0.22).max(3.0);
                let icon_rect = Rect::new(
                    rect.x + inset,
                    rect.y + inset,
                    (copy.width - inset * 2.0).max(1.0),
                    (copy.height - inset * 2.0).max(1.0),
                );
                let (icon, ink) = if layout.copied {
                    (IconName::Check, colors.code_copied_ink)
                } else {
                    (IconName::Copy, colors.code_header_ink)
                };
                layout.pre_items.push(Item::Icon {
                    name: icon,
                    rect: icon_rect,
                    color: ink,
                });
            }
            if layout.code_numbers {
                let num_font = Font::ui(spec.gutter_size);
                let metrics = env.engine.font_metrics(num_font);
                let mut last_source = usize::MAX;
                for line in &layout.lines {
                    if line.source_line == last_source {
                        continue;
                    }
                    last_source = line.source_line;
                    let label = (line.source_line + 1).to_string();
                    let num_w = env.engine.width(num_font, &label);
                    let nx = layout.card_x + spec.gutter_right - num_w;
                    let baseline_y =
                        layout.top_pad + line.top + baseline_in(&metrics, spec.line_height);
                    layout.pre_items.push(Item::Text {
                        x: nx,
                        baseline_y,
                        text: label,
                        font: num_font,
                        color: colors.code_line_number,
                    });
                }
            }
        }
        if let Some(fold) = layout.chrome_fold {
            let rect = Rect::new(x + fold.x, fold.y, fold.width, fold.height);
            let inset = (fold.width * 0.2).max(2.0);
            layout.pre_items.push(Item::Icon {
                name: IconName::ChevronUp,
                rect: Rect::new(
                    rect.x + inset,
                    rect.y + inset,
                    (fold.width - inset * 2.0).max(1.0),
                    (fold.height - inset * 2.0).max(1.0),
                ),
                color: colors.caption,
            });
        }
        layout.pre_items.push(Item::Border {
            rect: Rect::new(x, 0.0, w, h),
            color: colors.code_border,
            width: spec.border,
            radius,
            inside: false,
        });
    }
    if block.kind == DisplayKind::Frontmatter {
        let z = typo.body.size / 16.0;
        let cx = layout.text_x - 26.0 * z;
        let cy = layout.top_pad + layout.line_h * 0.5;
        layout.pre_items.push(Item::Icon {
            name: IconName::ChevronRight,
            rect: Rect::new(cx - 8.0 * z, cy - 8.0 * z, 16.0 * z, 16.0 * z),
            color: colors.caption,
        });
    }
    if block.kind == DisplayKind::ThematicBreak {
        layout.pre_items.push(Item::Fill {
            rect: Rect::new(layout.text_x, layout.top_pad, layout.inner_w, 1.0),
            color: colors.divider,
            radius: 0.0,
        });
    }
}

fn emit_markers(env: &EditEnv<'_>, block: &DisplayBlock, layout: &mut BlockLayout) {
    let Some(marker) = &block.marker else {
        return;
    };
    let typo = env.typo();
    let colors = env.colors();
    let text_left = layout.text_x;
    let content_top = layout.top_pad;
    match marker {
        Marker::Bullet { depth } => {
            let size = typo.list.dot_size;
            let cx = text_left - typo.list.marker_offset + size * 0.5;
            let cy = content_top + layout.line_h * 0.5;
            let r = (size * 0.5).max(1.5);
            match depth % 3 {
                1 => layout.pre_items.push(Item::Fill {
                    rect: Rect::new(cx - r, cy - r, r * 2.0, r * 2.0),
                    color: colors.marker,
                    radius: r,
                }),
                2 => {
                    let stroke = 1.0f32.max(typo.body.size / 16.0);
                    layout.pre_items.push(Item::Ring {
                        center: (cx, cy),
                        radius: ((size - stroke) * 0.5).max(0.0),
                        width: stroke,
                        color: colors.marker,
                    });
                }
                _ => {
                    let half = typo.list.square_size * 0.5;
                    layout.pre_items.push(Item::Fill {
                        rect: Rect::new(cx - half, cy - half, half * 2.0, half * 2.0),
                        color: colors.marker,
                        radius: 0.5,
                    });
                }
            }
        }
        Marker::Number { label, .. } => {
            let font = Font::ui(typo.list.marker_size);
            let width = env.engine.width(font, label);
            let x = text_left - typo.list.marker_right - width;
            let baseline_y =
                content_top + baseline_in(&env.engine.font_metrics(font), layout.line_h);
            layout.pre_items.push(Item::Text {
                x,
                baseline_y,
                text: label.clone(),
                font,
                color: colors.marker,
            });
        }
        Marker::Task { checked, .. } => {
            let (x, y, size) = super::geometry::task_box(
                text_left,
                content_top,
                layout.line_h,
                typo.list.indent,
                typo.body.size,
            );
            let z = (typo.body.size / 16.0).max(0.75);
            layout.pre_items.push(Item::Checkbox {
                rect: Rect::new(x, y, size, size),
                checked: *checked,
                radius: 4.0 * z,
                stroke: 1.0f32.max(z),
                tick: 1.75 * z,
                checked_fill: colors.link,
                border: colors.task_border,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_inline(
    env: &EditEnv<'_>,
    text: &str,
    spans: &[StyleSpan],
    lines: &[Line],
    text_left: f32,
    content_top: f32,
    line_box: LineBox,
    out: &mut Vec<Item>,
) {
    let colors = env.colors();
    let measure = |font: Font, s: &str| env.engine.width(font, s);
    for line in lines {
        let line_y = content_top + line.top;
        let line_left = text_left + line.x;
        let mut x = line_left;
        for span in spans_in_range(spans, line.range.clone()) {
            if span.hidden {
                continue;
            }
            let lo = line.range.start.max(span.range.start);
            let hi = line.range.end.min(span.range.end);
            if lo >= hi {
                continue;
            }
            if let Some(text_value) = &span.object_text {
                let w = env.engine.width(span.font, text_value);
                out.push(Item::Text {
                    x,
                    baseline_y: line_y + line_box.baseline + span.shift,
                    text: text_value.clone(),
                    font: span.font,
                    color: span.color,
                });
                x += w;
                continue;
            }
            if let Some(object) = &span.object {
                if object.is_break() {
                    continue;
                }
                let label = inline::object_label(object);
                let width = env.engine.width(span.font, &label) + OBJECT_PAD;
                out.push(Item::Fill {
                    rect: Rect::new(x, line_y + 1.0, width, (line_box.line_h - 2.0).max(1.0)),
                    color: colors.inline_fill,
                    radius: 4.0,
                });
                out.push(Item::Text {
                    x: x + OBJECT_PAD * 0.5,
                    baseline_y: line_y + line_box.baseline,
                    text: label,
                    font: span.font,
                    color: colors.inline_text,
                });
                if span.strike {
                    let thickness = (span.font.size / 14.0).max(1.0);
                    let sy = line_y + line_box.baseline - span.x_height * 0.5 - thickness * 0.5;
                    out.push(Item::Fill {
                        rect: Rect::new(x, sy, width, thickness),
                        color: span.color,
                        radius: 0.0,
                    });
                }
                x += width;
                continue;
            }
            let slice = &text[lo..hi];
            if slice.is_empty() {
                continue;
            }
            let (lead, w, trail) = span_piece(&measure, span, text, lo, hi);
            if let Some(bg) = span.bg {
                let radius = span.bg_radius.min(line_box.glyph_h * 0.5).max(0.0);
                let corners = Corners {
                    top_left: if lo == span.range.start { radius } else { 0.0 },
                    top_right: if hi == span.range.end { radius } else { 0.0 },
                    bottom_right: if hi == span.range.end { radius } else { 0.0 },
                    bottom_left: if lo == span.range.start { radius } else { 0.0 },
                };
                let rect = Rect::new(
                    x,
                    line_y + line_box.glyph_top,
                    lead + w + trail,
                    line_box.glyph_h,
                );
                layout_bg(out, rect, bg, corners);
                if let Some((border, width)) = span.border {
                    let uniform = corners.top_left == corners.top_right
                        && corners.top_left == corners.bottom_right
                        && corners.top_left == corners.bottom_left;
                    out.push(Item::Border {
                        rect,
                        color: border,
                        width,
                        radius: if uniform { corners.top_left } else { 0.0 },
                        inside: false,
                    });
                }
            }
            let text_x = x + lead;
            out.push(Item::Text {
                x: text_x,
                baseline_y: line_y + line_box.baseline + span.shift,
                text: slice.to_owned(),
                font: span.font,
                color: span.color,
            });
            if span.strike {
                let thickness = (span.font.size / 14.0).max(1.0);
                let sy =
                    line_y + line_box.baseline + span.shift - span.x_height * 0.5 - thickness * 0.5;
                out.push(Item::Fill {
                    rect: Rect::new(text_x, sy, w, thickness),
                    color: span.color,
                    radius: 0.0,
                });
            }
            x += lead + w + trail;
        }
    }
}

fn layout_bg(out: &mut Vec<Item>, rect: Rect, color: crate::scene::Color, corners: Corners) {
    let uniform = corners.top_left == corners.top_right
        && corners.top_left == corners.bottom_right
        && corners.top_left == corners.bottom_left;
    if uniform {
        out.push(Item::Fill {
            rect,
            color,
            radius: corners.top_left,
        });
    } else {
        out.push(Item::FillCorners {
            rect,
            color,
            corners,
        });
    }
}

fn fit_text(env: &EditEnv<'_>, font: Font, text: &str, max_w: f32) -> String {
    if env.engine.width(font, text) <= max_w {
        return text.to_owned();
    }
    let mut out = String::new();
    let ellipsis = "…";
    for ch in text.chars() {
        let mut probe = out.clone();
        probe.push(ch);
        probe.push_str(ellipsis);
        if env.engine.width(font, &probe) > max_w {
            break;
        }
        out.push(ch);
    }
    out.push_str(ellipsis);
    out
}

fn emit_preview(env: &EditEnv<'_>, block: &DisplayBlock, layout: &mut BlockLayout) {
    let typo = env.typo();
    let colors = env.colors();
    match block.kind {
        DisplayKind::Source(SourceKind::Math) => {
            let Some(PreviewMedia::Math(math)) = &layout.preview_media else {
                return;
            };
            let spec = typo.math;
            let math_w = math.width.ceil().max(1.0);
            let x = layout.card_x + ((layout.card_w - math_w).max(0.0)) * 0.5;
            let baseline_y = layout.preview_top + spec.pad_y + math.ascent;
            let rect = Rect::new(x, layout.preview_top, math_w, layout.preview_h);
            let label = format!("formula: {}", quoted_head(&block.text));
            layout.items.push(Item::Math {
                math: math.clone(),
                x,
                baseline_y,
                rect,
                label,
            });
        }
        DisplayKind::Source(SourceKind::Html) => {
            if !layout.preview_lines.is_empty() {
                emit_preview_lines(env, layout);
            }
        }
        DisplayKind::Code => {
            if !layout.preview_lines.is_empty() {
                emit_preview_lines(env, layout);
            } else if let Some(PreviewMedia::Mermaid(diagram)) = &layout.preview_media {
                let z = typo.body.size / 16.0;
                let pad = 18.0 * z;
                let x = layout.card_x + ((layout.card_w - diagram.width).max(0.0)) * 0.5;
                let y = layout.preview_top + pad;
                let label = format!("mermaid: {}", quoted_head(&block.text));
                layout.items.push(Item::Mermaid {
                    layout: diagram.clone(),
                    x,
                    y,
                    label,
                });
            }
        }
        DisplayKind::Paragraph | DisplayKind::Source(SourceKind::Image)
            if layout.image.is_some() =>
        {
            emit_image_preview(env, block, layout);
        }
        _ => {}
    }
    let _ = colors;
}

fn emit_preview_lines(env: &EditEnv<'_>, layout: &mut BlockLayout) {
    let line_box = LineBox {
        line_h: layout.preview_line_h,
        baseline: layout.preview_baseline,
        glyph_top: layout.preview_glyph_top,
        glyph_h: layout.preview_glyph_h,
    };
    emit_inline(
        env,
        &layout.preview_text,
        &layout.preview_spans,
        &layout.preview_lines,
        layout.card_x,
        layout.preview_top,
        line_box,
        &mut layout.items,
    );
}

fn emit_image_preview(env: &EditEnv<'_>, block: &DisplayBlock, layout: &mut BlockLayout) {
    let Some(img) = &layout.image else {
        return;
    };
    let typo = env.typo();
    let colors = env.colors();
    let body = typo.body;
    let z = body.size / 16.0;
    let alt = block.image.as_ref().map_or("", |meta| meta.alt.as_str());
    match &img.visual {
        ImageVisual::Ready { asset, .. } if img.kind != ImageLayoutKind::Placeholder => {
            let radius = crate::typeset::image::image_corner_radius(z, img.w, img.h);
            layout.items.push(Item::Image {
                content: asset.handle.clone(),
                rect: Rect::new(img.x, img.y, img.w, img.h),
                radius,
                alt: if alt.is_empty() {
                    "image".to_owned()
                } else {
                    alt.to_owned()
                },
                source: None,
            });
        }
        visual => {
            let radius = image_radius(z);
            layout.items.push(Item::Fill {
                rect: Rect::new(img.x, img.y, img.w, img.h),
                color: colors.border,
                radius,
            });
            layout.items.push(Item::Fill {
                rect: Rect::new(
                    img.x + 1.0,
                    img.y + 1.0,
                    (img.w - 2.0).max(0.0),
                    (img.h - 2.0).max(0.0),
                ),
                color: colors.code_fill,
                radius: (radius - 1.0).max(0.0),
            });
            let key = match visual {
                ImageVisual::Remote => "richtext-image-remote",
                ImageVisual::Error => "richtext-image-failed",
                _ => "preview-image-loading",
            };
            let message = env.localizer.text(key);
            let font = Font::ui(body.size);
            let fitted = fit_text(env, font, &message, img.w - 24.0);
            let text_w = env.engine.width(font, &fitted);
            let (own, _) = font_box(env.engine, font);
            let top = img.y + (img.h - body.line_height) * 0.5;
            layout.items.push(Item::Text {
                x: img.x + (img.w - text_w) * 0.5,
                baseline_y: top + own,
                text: fitted,
                font,
                color: colors.caption,
            });
        }
    }
    if let Some(meta) = &block.image
        && let Some(caption) = &img.caption
    {
        let font = Font::ui(body.size);
        let (own, _) = font_box(env.engine, font);
        for (index, (start, end, x)) in caption.lines.iter().enumerate() {
            let Some(slice) = meta.alt.get(*start..*end) else {
                continue;
            };
            if slice.is_empty() {
                continue;
            }
            layout.items.push(Item::Text {
                x: *x,
                baseline_y: caption.y + index as f32 * body.line_height + own,
                text: slice.to_owned(),
                font,
                color: colors.caption,
            });
        }
    }
}
