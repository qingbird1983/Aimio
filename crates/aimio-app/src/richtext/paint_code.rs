//! 代码卡与源码框卡片绘制（对齐 `preview/code.rs`：标题栏/语言 pill/分割线/外框/
//! 行号列；源码框按 `render_fallback` 卡片规格）。

use cpui::{Corners, Font, FontSystem, FontWeight, Painter, Path, Rect, StrokeStyle};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::highlight::{language_label, resolve_fence};

use super::display::{DisplayBlock, DisplayKind};
use super::layout::BlockLayout;
use super::layout_inline::{baseline_in, font_box};

/// 文本行盒内按预览 `inline_text` 同口径的 `Painter::text` 顶坐标。
pub(crate) fn line_text_top(fonts: &FontSystem, font: Font, line_top: f32, line_h: f32) -> f32 {
    let metrics = fonts.metrics(font);
    let own = font_box(fonts, font).0;
    line_top + baseline_in(&metrics, line_h) - own
}

/// 画代码卡/源码框卡片本体与装饰（在文本字形之前画；预览区由 `paint.rs` 另画）。
pub(crate) fn paint_card(
    p: &mut Painter<'_>,
    block: &DisplayBlock,
    layout: &BlockLayout,
    origin_y: f32,
    col_x: f32,
    style: &ReadingStyle,
    fonts: &FontSystem,
) {
    let spec = &style.typo.code;
    let colors = style.colors;
    let z = style.typo.body.size / 16.0;
    let x = col_x + layout.card_x;
    let y = origin_y;
    let w = layout.card_w;
    let h = layout.card_h;
    let radius = if block.kind == DisplayKind::Code {
        spec.radius
    } else {
        spec.fallback_radius
    };
    p.rounded(Rect::new(x, y, w, h), radius, colors.code_fill);
    if block.kind == DisplayKind::Code {
        let header_h = spec.header_height;
        let head_h = (header_h - 1.0).max(1.0);
        let corners = Corners {
            top_left: radius,
            top_right: radius,
            bottom_right: 0.0,
            bottom_left: 0.0,
        };
        p.rounded(Rect::new(x, y, w, head_h), corners, colors.code_header_fill);
        p.rect(Rect::new(x, y + head_h, w, 1.0), colors.code_header_divider);
        // 语言 pill：高 24z、圆角 6z、12z 字重 500、最小宽 56z、水平内边距 10z。
        let label = if block
            .code_lang
            .as_deref()
            .is_some_and(|lang| lang.trim().eq_ignore_ascii_case("mermaid"))
        {
            "Mermaid".to_owned()
        } else {
            let language = block.code_lang.as_deref().and_then(resolve_fence);
            language_label(block.code_lang.as_deref(), language)
        };
        let font = Font::ui(spec.header_size).weight(FontWeight(500));
        let text_w = p.measure(font, &label);
        let pill_w = (text_w + spec.pill_pad_x * 2.0).max(56.0 * (spec.size / 14.0));
        let pill_h = spec.pill_height;
        let pill_x = x + spec.pill_edge;
        let pill_y = y + (head_h - pill_h) * 0.5;
        p.rounded(
            Rect::new(pill_x, pill_y, pill_w, pill_h),
            spec.pill_radius,
            colors.code_pill_fill,
        );
        p.text(
            font,
            (
                pill_x + (pill_w - text_w) * 0.5,
                line_text_top(fonts, font, pill_y, pill_h),
            ),
            &label,
            colors.code_header_ink,
        );
        // 行号列（源行数 ≥2）：右对齐锚点距卡片左缘 `gutter_right`（38z）。
        if layout.code_numbers {
            let num_font = Font::ui(spec.gutter_size);
            let content_top = origin_y + layout.top_pad;
            let mut last_source = usize::MAX;
            for line in &layout.lines {
                if line.source_line == last_source {
                    continue;
                }
                last_source = line.source_line;
                let label = (line.source_line + 1).to_string();
                let num_w = p.measure(num_font, &label);
                let nx = col_x + layout.card_x + spec.gutter_right - num_w;
                let ny = line_text_top(fonts, num_font, content_top + line.top, spec.line_height);
                p.text(num_font, (nx, ny), &label, colors.code_line_number);
            }
        }
    }
    let _ = z;
    let mut path = Path::new();
    path.rounded_rect(Rect::new(x, y, w, h), radius);
    p.stroke_path(&path, StrokeStyle::new(spec.border), colors.code_border);
}
