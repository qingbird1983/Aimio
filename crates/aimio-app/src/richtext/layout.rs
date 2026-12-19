//! 富编辑页块布局与几何：与预览自研排版同源的块内规格与块间距。
//!
//! 行内样式/折行/行盒在 `layout_inline`；表格网格/块外间距/callout/引用几何在 `table_layout`；
//! 代码卡与源码框在 `layout_code`；大文档估算在 `layout_estimate`；图片在 `image`。
//! 布局按 `(叶身份, 内容修订, 列宽/表格列宽, 图片状态)` 缓存；只重排改动块。

use std::cell::RefCell;

use cpui::{Color, Font, FontSystem, FontWeight, Rect};

use crate::preview::document_theme::{ReadingStyle, Typography, callout_tone};

use super::display::{DisplayBlock, DisplayKind};
use super::preview::PreviewCaches;
use super::{RichEditorState, image, layout_code, layout_estimate, layout_inline, table_layout};

pub(crate) use layout_inline::{
    Line, OBJECT_PAD, StyleSpan, font_at, hit_line, line_for_offset, measure_range, object_label,
};

/// 首个 `range.end > at` 的 span 下标（按 range 有序；用于按行/范围局部扫描）。
pub(crate) fn first_span_index(spans: &[StyleSpan], at: usize) -> usize {
    let mut lo = 0usize;
    let mut hi = spans.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if spans[mid].range.end <= at {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// 与 `range` 相交的 span 连续切片（二分定位首尾，供折行/绘制/命中按行遍历）。
pub(crate) fn spans_in_range(spans: &[StyleSpan], range: std::ops::Range<usize>) -> &[StyleSpan] {
    let start = first_span_index(spans, range.start);
    let end = spans.partition_point(|span| span.range.start < range.end);
    if start < end { &spans[start..end] } else { &[] }
}

#[derive(Clone)]
pub(crate) struct BlockLayout {
    /// 块自身高度（不含块外间距；块间距由 `table_layout::layout_positions` 计算）。
    pub(crate) height: f32,
    /// 文本内容顶（行盒顶）相对块顶（代码卡标题栏/源码框内边距/单元格垂直居中）。
    pub(crate) top_pad: f32,
    /// 文本左缘相对正文列左（引用/列表/callout/脚注缩进 + 卡片内边距）。
    pub(crate) text_x: f32,
    /// 文本/内容可用宽（去缩进与右内边距）。
    pub(crate) inner_w: f32,
    /// 文本内容总高（不含 top_pad）。
    pub(crate) content_h: f32,
    /// 行盒基准字号（决定基线/字形框，与预览 `inline_text` 的 para_font 一致）。
    pub(crate) font_size: f32,
    pub(crate) line_h: f32,
    /// 段落基线（行盒内）与字形框（背景矩形用）。
    pub(crate) baseline: f32,
    pub(crate) glyph_top: f32,
    pub(crate) glyph_h: f32,
    pub(crate) spans: Vec<StyleSpan>,
    pub(crate) lines: Vec<Line>,
    /// 卡片（代码卡/源码框）：位置相对列左、内容顶；`card_h` 为卡片自身高度。
    pub(crate) card: bool,
    pub(crate) card_x: f32,
    pub(crate) card_w: f32,
    pub(crate) card_h: f32,
    /// 代码块行号列（源行数 ≥2）。
    pub(crate) code_numbers: bool,
    /// 代码卡标题栏语言 pill / 复制按钮 / 展开 frontmatter 折叠按钮（相对卡片左上）。
    pub(crate) chrome_pill: Option<Rect>,
    pub(crate) chrome_copy: Option<Rect>,
    pub(crate) chrome_fold: Option<Rect>,
    /// 表格单元格：等高后的行高与上下内边距。
    pub(crate) cell_h: f32,
    pub(crate) cell_pad_y: f32,
    /// 卡片后的预览区（公式/Mermaid/HTML）高度、顶部偏移（相对块顶）。
    pub(crate) preview_h: f32,
    pub(crate) preview_top: f32,
    pub(crate) preview_text: String,
    pub(crate) preview_spans: Vec<StyleSpan>,
    pub(crate) preview_lines: Vec<Line>,
    pub(crate) preview_line_h: f32,
    pub(crate) preview_baseline: f32,
    pub(crate) preview_glyph_top: f32,
    pub(crate) preview_glyph_h: f32,
    /// 独占段落图片的显示几何（仅图片块）。
    pub(crate) image: Option<image::LayoutImage>,
}

pub(crate) struct CachedLayout {
    pub(crate) rev: u64,
    pub(crate) width: f32,
    /// 多列宽（表格单元格列宽；其余 0）：列宽随内容权重变化时失效。
    pub(crate) cell_w: f32,
    /// 图片加载态戳记（未变则复用布局）。
    pub(crate) image_stamp: u64,
    /// 大文档降级下的占位估算布局（滚入视口后替换为真实布局）。
    pub(crate) estimated: bool,
    pub(crate) layout: BlockLayout,
}

/// 预览同口径的基础缩进（相对正文列左）：引用层 + 列表层 + callout/脚注额外左缩进。
pub(crate) fn base_x(block: &DisplayBlock, typo: &Typography) -> f32 {
    let z = typo.body.size / 16.0;
    block.quote_depth as f32 * (typo.quote.bar_width + typo.quote.gap)
        + block.list_depth as f32 * typo.list.indent
        + block.extra_left * z
}

/// 不依赖字体的空白版式（大文档估算占位用；绘制前会被真实布局替换）。
pub(crate) fn blank_layout(size: f32, line_h: f32) -> BlockLayout {
    BlockLayout {
        height: 0.0,
        top_pad: 0.0,
        text_x: 0.0,
        inner_w: 0.0,
        content_h: 0.0,
        font_size: size,
        line_h,
        baseline: line_h * 0.5,
        glyph_top: 0.0,
        glyph_h: 0.0,
        spans: Vec::new(),
        lines: Vec::new(),
        card: false,
        card_x: 0.0,
        card_w: 0.0,
        card_h: 0.0,
        code_numbers: false,
        chrome_pill: None,
        chrome_copy: None,
        chrome_fold: None,
        cell_h: 0.0,
        cell_pad_y: 0.0,
        preview_h: 0.0,
        preview_top: 0.0,
        preview_text: String::new(),
        preview_spans: Vec::new(),
        preview_lines: Vec::new(),
        preview_line_h: 0.0,
        preview_baseline: 0.0,
        preview_glyph_top: 0.0,
        preview_glyph_h: 0.0,
        image: None,
    }
}

/// 与预览 `inline_text` 同口径的空白版式（行盒基线/字形高度按 `Font::ui(size)` 计算）。
pub(crate) fn base_layout(
    _style: &ReadingStyle,
    fonts: &FontSystem,
    size: f32,
    line_h: f32,
) -> BlockLayout {
    let metrics = fonts.metrics(Font::ui(size));
    let mut layout = blank_layout(size, line_h);
    layout.glyph_h = (metrics.ascent + metrics.descent).ceil();
    layout.baseline = layout_inline::baseline_in(&metrics, line_h);
    layout.glyph_top = (line_h - layout.glyph_h) * 0.5;
    layout
}

/// 确保每个展示项的布局已缓存；随后计算网格/Callout/引用几何与全部 `ys`。
/// `viewport = (滚动偏移, 视口高)`：≥512KB 文档只真实排版视口附近（±一屏）与光标块。
pub(crate) fn ensure_layout(
    state: &mut RichEditorState,
    fonts: &FontSystem,
    style: &ReadingStyle,
    width: f32,
    background: Color,
    viewport: (f32, f32),
) {
    let heavy = state
        .editor
        .as_ref()
        .is_some_and(|editor| editor.doc.source.len() >= layout_estimate::HEAVY_DOC_BYTES);
    let caret_block = state
        .editor
        .as_ref()
        .map(|editor| editor.selection.caret.block);
    let (view_top, view_h) = viewport;
    let overscan = view_h.max(300.0);
    let view_bottom = view_top + view_h;
    let table_metrics = table_layout::compute_metrics(&state.blocks, width, style);
    let content_h = {
        let RichEditorState {
            blocks,
            cache,
            preview,
            images,
            ys,
            tables,
            callouts,
            quote_bars,
            table_hscroll,
            ..
        } = state;
        let mut running_y = style.typo.page.top;
        for block in blocks.iter() {
            let raw_image_stamp = images.get(&block.key).map_or(0, image::ImageVisual::stamp);
            let cell = block.table.as_ref().and_then(|meta| {
                let metrics = table_metrics.get(&block.own_id)?;
                let col = meta.col.min(metrics.widths.len().saturating_sub(1));
                let x = metrics.x
                    + metrics.widths[..col].iter().sum::<f32>()
                    + col as f32 * style.typo.table.border;
                Some((x, *metrics.widths.get(col)?))
            });
            let cell_w = cell.map_or(0.0, |(_, w)| w);
            let cached = cache.get(&block.key).map(|cached| {
                (
                    cached.layout.height,
                    cached.rev,
                    cached.width,
                    cached.cell_w,
                    cached.image_stamp,
                    cached.estimated,
                )
            });
            let estimated_h = match cached {
                Some((height, ..)) => height,
                None => {
                    let approx =
                        layout_estimate::estimate_layout(block, style, width, block.first_doc);
                    approx.height
                }
            };
            let in_view = running_y + estimated_h >= view_top - overscan
                && running_y <= view_bottom + overscan;
            let want_real = !heavy || in_view || caret_block == Some(block.id);
            // 离屏图片视觉状态已清（prepare_images 只保留视口附近）：保留缓存几何，
            // 避免清除状态引起离屏块高度/后续 ys 漂移；滚回视口加载后再按真实尺寸重排。
            let image_stamp = if raw_image_stamp == 0
                && cached.is_some_and(|(_, _, _, _, cached_stamp, _)| cached_stamp != 0)
            {
                cached.map_or(0, |(_, _, _, _, cached_stamp, _)| cached_stamp)
            } else {
                raw_image_stamp
            };
            let fresh = cached.is_some_and(
                |(_, rev, cached_width, cached_cell, cached_stamp, estimated)| {
                    rev == block.rev
                        && (cached_width - width).abs() < 0.01
                        && (cached_cell - cell_w).abs() < 0.01
                        && cached_stamp == image_stamp
                        && estimated == !want_real
                },
            );
            if fresh {
                running_y += estimated_h;
                continue;
            }
            let (layout, estimated) = if want_real {
                (
                    layout_block(
                        block,
                        fonts,
                        style,
                        width,
                        background,
                        preview,
                        images.get(&block.key),
                        cell,
                    ),
                    false,
                )
            } else {
                (
                    layout_estimate::estimate_layout(block, style, width, block.first_doc),
                    true,
                )
            };
            running_y += layout.height;
            cache.insert(
                block.key,
                CachedLayout {
                    rev: block.rev,
                    width,
                    cell_w,
                    image_stamp: raw_image_stamp,
                    estimated,
                    layout,
                },
            );
        }
        table_layout::layout_positions(
            blocks,
            cache,
            ys,
            style,
            width,
            &table_metrics,
            tables,
            callouts,
            quote_bars,
            table_hscroll,
        )
    };
    state.content_h = content_h;
}

#[allow(clippy::too_many_arguments)]
fn layout_block(
    block: &DisplayBlock,
    fonts: &FontSystem,
    style: &ReadingStyle,
    width: f32,
    background: Color,
    preview: &RefCell<PreviewCaches>,
    image_visual: Option<&image::ImageVisual>,
    cell: Option<(f32, f32)>,
) -> BlockLayout {
    let typo = style.typo;
    let colors = style.colors;
    let z = typo.body.size / 16.0;
    let base = base_x(block, &typo);
    let right_pad = block.extra_right * z;
    let avail = (width - base - right_pad).max(20.0);
    let text_color = if block.task_done {
        colors.task_done
    } else if block.quote_depth > 0 {
        colors.caption
    } else {
        colors.text
    };
    let strike_all = block.task_done;
    match block.kind {
        DisplayKind::Paragraph => {
            if block.image.is_some() {
                return image::layout_image_block(block, image_visual, base, avail, style, fonts);
            }
            let body = typo.body;
            let font = Font::ui(body.size);
            let spans = layout_inline::text_spans(
                block, font, body.size, text_color, &typo, &colors, fonts, strike_all,
            );
            let lines =
                layout_inline::wrap_text(fonts, &block.text, &spans, avail, body.line_height);
            let mut layout = base_layout(style, fonts, body.size, body.line_height);
            layout.content_h = lines.len().max(1) as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = avail;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::Heading(level) => {
            let spec = typo.heading_at(level.clamp(1, 6), block.first_doc);
            let font = Font::ui(spec.size).weight(FontWeight(typo.heading_weight));
            let spans = layout_inline::text_spans(
                block, font, spec.size, text_color, &typo, &colors, fonts, strike_all,
            );
            let lines =
                layout_inline::wrap_text(fonts, &block.text, &spans, avail, spec.line_height);
            let mut layout = base_layout(style, fonts, spec.size, spec.line_height);
            layout.content_h = lines.len().max(1) as f32 * spec.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = avail;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::Code => {
            layout_code::layout_code(block, base, avail, fonts, style, background, preview)
        }
        DisplayKind::Source(kind) => layout_code::layout_source(
            block,
            kind,
            base,
            avail,
            fonts,
            style,
            preview,
            image_visual,
        ),
        DisplayKind::TableCell => {
            let (cell_x, cell_w) = cell.unwrap_or((base, avail));
            let spec = typo.table;
            let pad_x = spec.pad_x;
            let mut font = Font::ui(spec.size);
            if block.table.as_ref().is_some_and(|meta| meta.header) {
                font = font.weight(FontWeight(typo.table_header_weight));
            }
            let spans = layout_inline::text_spans(
                block, font, spec.size, text_color, &typo, &colors, fonts, strike_all,
            );
            let inner_w = (cell_w - pad_x * 2.0).max(1.0);
            let mut lines =
                layout_inline::wrap_text(fonts, &block.text, &spans, inner_w, spec.line_height);
            if let Some(meta) = &block.table {
                layout_inline::align_lines(
                    fonts,
                    &mut lines,
                    &spans,
                    &block.text,
                    inner_w,
                    meta.align,
                );
            }
            let mut layout = base_layout(style, fonts, spec.size, spec.line_height);
            layout.content_h = lines.len().max(1) as f32 * spec.line_height;
            layout.height = layout.content_h + spec.pad_y * 2.0;
            layout.cell_h = layout.height;
            layout.cell_pad_y = spec.pad_y;
            layout.top_pad = spec.pad_y;
            layout.card_x = cell_x;
            layout.card_w = cell_w;
            layout.text_x = cell_x + pad_x;
            layout.inner_w = inner_w;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::CalloutHead => {
            let kind = block
                .callout_kind
                .unwrap_or(crate::preview::document_theme::CalloutKind::Note);
            let tone = callout_tone(kind, colors.is_dark);
            let body = typo.body;
            let font = Font::ui(body.size).weight(FontWeight(typo.bold_weight));
            let spans = layout_inline::text_spans(
                block, font, body.size, tone.ink, &typo, &colors, fonts, false,
            );
            let lines =
                layout_inline::wrap_text(fonts, &block.text, &spans, avail, body.line_height);
            let mut layout = base_layout(style, fonts, body.size, body.line_height);
            layout.content_h = lines.len().max(1) as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = avail;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::FootnoteHead => {
            let body = typo.body;
            let size = 12.0 * z;
            let font = Font::ui(size);
            let spans = layout_inline::text_spans(
                block,
                font,
                size,
                colors.link,
                &typo,
                &colors,
                fonts,
                false,
            );
            let inner_w = 36.0 * z;
            let lines =
                layout_inline::wrap_text(fonts, &block.text, &spans, inner_w, body.line_height);
            let mut layout = base_layout(style, fonts, size, body.line_height);
            layout.content_h = lines.len().max(1) as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = inner_w;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::Frontmatter => {
            let body = typo.body;
            let font = Font::ui(body.size);
            let spans = layout_inline::text_spans(
                block,
                font,
                body.size,
                colors.caption,
                &typo,
                &colors,
                fonts,
                false,
            );
            let lines =
                layout_inline::wrap_text(fonts, &block.text, &spans, avail, body.line_height);
            let mut layout = base_layout(style, fonts, body.size, body.line_height);
            layout.content_h = lines.len().max(1) as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base + 40.0 * z;
            layout.inner_w = (avail - 40.0 * z).max(1.0);
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::Raw => {
            let body = typo.body;
            let font = Font::ui(body.size);
            let spans = layout_inline::text_spans(
                block, font, body.size, text_color, &typo, &colors, fonts, strike_all,
            );
            let lines =
                layout_inline::wrap_text(fonts, &block.text, &spans, avail, body.line_height);
            let mut layout = base_layout(style, fonts, body.size, body.line_height);
            layout.content_h = lines.len().max(1) as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = avail;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::ThematicBreak => {
            let body = typo.body;
            let height = 25.0 * z;
            let mut layout = base_layout(style, fonts, body.size, height);
            layout.height = height;
            layout.text_x = base;
            layout.inner_w = avail;
            layout.top_pad = 12.5 * z;
            layout
        }
    }
}
