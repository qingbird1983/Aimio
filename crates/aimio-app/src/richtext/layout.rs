//! 富编辑页块布局与几何：按展示项缓存块布局，统一计算正文列内的折行/表格/源码框/预览。
//!
//! 行内样式 spans、UAX#14 折行与命中在 `layout_inline`（拆分以守住单文件 ≤600 行）。
//! 布局按 `(叶身份, 内容修订, 列宽)` 缓存（见 `RichEditorState.cache`）；只重排改动块。

use std::cell::RefCell;

use cpui::{Color, Font, FontSystem, FontWeight};

use crate::preview::document_theme::{DocumentColors, ReadingStyle};
use crate::preview::highlight::{TokenKind, highlight_source, resolve_fence};

use super::display::{DisplayBlock, DisplayKind, SourceKind};
use super::preview::PreviewCaches;
use super::{RichEditorState, layout_inline};

pub(crate) use layout_inline::{
    Line, OBJECT_PAD, StyleSpan, font_at, hit_line, line_for_offset, measure_range, object_label,
};

#[derive(Clone)]
pub(crate) struct BlockLayout {
    /// 含块间间距的总高。
    pub(crate) height: f32,
    /// 内容顶相对块顶（标题上间距/代码卡内边距）。
    pub(crate) top_pad: f32,
    /// 文本左缘相对正文列左（引用/列表缩进 + 卡片内边距）。
    pub(crate) text_x: f32,
    /// 文本内容总高（不含 top_pad/间距）。
    pub(crate) content_h: f32,
    pub(crate) font_size: f32,
    pub(crate) line_h: f32,
    pub(crate) spans: Vec<StyleSpan>,
    pub(crate) lines: Vec<Line>,
    pub(crate) card: bool,
    pub(crate) card_x: f32,
    pub(crate) card_w: f32,
    pub(crate) card_pad_y: f32,
    /// 表格单元格等高后的行高（0 表示非表格）。
    pub(crate) cell_h: f32,
    /// 卡片后的预览区高度（0 表示无预览）与顶部偏移（相对块顶）。
    pub(crate) preview_h: f32,
    pub(crate) preview_top: f32,
    /// HTML 纯文本预览（仅在布局时生成并缓存到布局项）。
    pub(crate) preview_text: String,
    pub(crate) preview_spans: Vec<StyleSpan>,
    pub(crate) preview_lines: Vec<Line>,
    /// 独占段落图片的显示几何（仅图片块）。
    pub(crate) image: Option<super::image::LayoutImage>,
}

pub(crate) struct CachedLayout {
    pub(crate) rev: u64,
    pub(crate) width: f32,
    /// 图片加载态戳记（未变则复用布局）。
    pub(crate) image_stamp: u64,
    /// 大文档降级下的占位估算布局（滚入视口后替换为真实布局）。
    pub(crate) estimated: bool,
    pub(crate) layout: BlockLayout,
}

/// 确保每个展示项的布局已缓存，并累计各块顶坐标（`ys`）与内容总高。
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
        .is_some_and(|editor| editor.doc.source.len() >= super::layout_estimate::HEAVY_DOC_BYTES);
    let caret_block = state
        .editor
        .as_ref()
        .map(|editor| editor.selection.caret.block);
    let (view_top, view_h) = viewport;
    let overscan = view_h.max(300.0);
    let view_bottom = view_top + view_h;
    let RichEditorState {
        blocks,
        cache,
        preview,
        images,
        ..
    } = state;
    let mut running_y = style.typo.page.top;
    for (index, block) in blocks.iter().enumerate() {
        let image_stamp = images
            .get(&block.key)
            .map_or(0, super::image::ImageVisual::stamp);
        let cached = cache.get(&block.key).map(|cached| {
            (
                cached.layout.height,
                cached.rev,
                cached.width,
                cached.image_stamp,
                cached.estimated,
            )
        });
        let estimated_h = match cached {
            Some((height, ..)) => height,
            None => super::layout_estimate::estimate_layout(block, style, width, index == 0).height,
        };
        let in_view =
            running_y + estimated_h >= view_top - overscan && running_y <= view_bottom + overscan;
        let want_real = !heavy || in_view || caret_block == Some(block.id);
        let fresh = cached.is_some_and(|(_, rev, cached_width, cached_stamp, estimated)| {
            rev == block.rev
                && (cached_width - width).abs() < 0.01
                && cached_stamp == image_stamp
                && estimated == !want_real
        });
        if fresh {
            running_y += estimated_h;
            continue;
        }
        let (layout, estimated) = if want_real {
            (
                layout_block(
                    block,
                    index == 0,
                    fonts,
                    style,
                    width,
                    background,
                    preview,
                    images.get(&block.key),
                ),
                false,
            )
        } else {
            (
                super::layout_estimate::estimate_layout(block, style, width, index == 0),
                true,
            )
        };
        running_y += layout.height;
        cache.insert(
            block.key,
            CachedLayout {
                rev: block.rev,
                width,
                image_stamp,
                estimated,
                layout,
            },
        );
    }
    state.content_h = super::table_layout::layout_positions(
        blocks,
        cache,
        &mut state.ys,
        style.typo.block_gap,
        style.typo.table.min_row_height,
        style.typo.page.top,
        style.typo.page.bottom,
    );
}

fn code_spans(
    text: &str,
    lang: Option<&str>,
    font: Font,
    base: Color,
    colors: &DocumentColors,
) -> Vec<StyleSpan> {
    let language = lang.and_then(resolve_fence);
    if language.is_none() || text.is_empty() {
        return vec![StyleSpan {
            range: 0..text.len(),
            font,
            color: base,
            code_bg: false,
            highlight: false,
            strike: false,
            link: false,
            object: None,
        }];
    }
    let mut spans: Vec<StyleSpan> = Vec::new();
    let mut base_offset = 0usize;
    let plain = |range: std::ops::Range<usize>| StyleSpan {
        range,
        font,
        color: base,
        code_bg: false,
        highlight: false,
        strike: false,
        link: false,
        object: None,
    };
    for tokens in highlight_source(language, text) {
        if base_offset > text.len() {
            break;
        }
        let line_end = text[base_offset..]
            .find('\n')
            .map(|offset| base_offset + offset)
            .unwrap_or(text.len());
        let mut at = base_offset;
        for token in tokens {
            let start = (base_offset + token.start).min(line_end);
            let end = (base_offset + token.end).min(line_end);
            if start < at || end <= start {
                continue;
            }
            if start > at {
                spans.push(plain(at..start));
            }
            let color = match token.kind {
                TokenKind::Text => base,
                kind => colors.syntax.of(kind),
            };
            spans.push(StyleSpan {
                range: start..end,
                font,
                color,
                code_bg: false,
                highlight: false,
                strike: false,
                link: false,
                object: None,
            });
            at = end;
        }
        if at < line_end {
            spans.push(plain(at..line_end));
        }
        base_offset = if line_end < text.len() {
            line_end + 1
        } else {
            text.len()
        };
    }
    if spans.is_empty() {
        spans.push(plain(0..text.len()));
    }
    spans
}

fn is_mermaid(lang: Option<&str>) -> bool {
    lang.is_some_and(|lang| lang.trim().eq_ignore_ascii_case("mermaid"))
}

#[allow(clippy::too_many_arguments)]
fn layout_block(
    block: &DisplayBlock,
    first: bool,
    fonts: &FontSystem,
    style: &ReadingStyle,
    width: f32,
    background: Color,
    preview: &RefCell<PreviewCaches>,
    image_visual: Option<&super::image::ImageVisual>,
) -> BlockLayout {
    let typo = style.typo;
    let colors = style.colors;
    let quote_indent = block.quote_depth as f32 * (typo.quote.bar_width + typo.quote.gap);
    let list_indent = block.list_depth as f32 * typo.list.indent;
    let base_x = quote_indent + list_indent;
    let gap = typo.block_gap;
    let empty_extra = || (0.0, 0.0, String::new(), Vec::new(), Vec::new());
    let base_layout = |height: f32,
                       top_pad: f32,
                       text_x: f32,
                       content_h: f32,
                       font_size: f32,
                       line_h: f32,
                       spans: Vec<StyleSpan>,
                       lines: Vec<Line>| BlockLayout {
        height,
        top_pad,
        text_x,
        content_h,
        font_size,
        line_h,
        spans,
        lines,
        card: false,
        card_x: 0.0,
        card_w: 0.0,
        card_pad_y: 0.0,
        cell_h: 0.0,
        preview_h: empty_extra().0,
        preview_top: empty_extra().1,
        preview_text: empty_extra().2,
        preview_spans: empty_extra().3,
        preview_lines: empty_extra().4,
        image: None,
    };
    if block.image.is_some() {
        return super::image::layout_image_block(
            block,
            image_visual,
            base_x,
            width,
            gap,
            style,
            fonts,
        );
    }
    match block.kind {
        DisplayKind::Paragraph => {
            let size = typo.body.size;
            let line_h = typo.body.line_height;
            let base_color = if block.quote_depth > 0 {
                colors.caption
            } else {
                colors.text
            };
            let spans =
                layout_inline::text_spans(block, Font::ui(size), size, base_color, &typo, &colors);
            let inner_w = (width - base_x).max(40.0);
            let lines = layout_inline::wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            let content_h = lines.len().max(1) as f32 * line_h;
            base_layout(
                content_h + gap,
                0.0,
                base_x,
                content_h,
                size,
                line_h,
                spans,
                lines,
            )
        }
        DisplayKind::Heading(level) => {
            let spec = typo.heading_at(level.clamp(1, 6), first);
            let size = spec.size;
            let line_h = spec.line_height;
            let base_color = if block.quote_depth > 0 {
                colors.caption
            } else {
                colors.text
            };
            let base_font = Font::ui(size).weight(FontWeight(typo.heading_weight));
            let spans =
                layout_inline::text_spans(block, base_font, size, base_color, &typo, &colors);
            let inner_w = (width - base_x).max(40.0);
            let lines = layout_inline::wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            let content_h = lines.len().max(1) as f32 * line_h;
            base_layout(
                spec.top + content_h + spec.bottom,
                spec.top,
                base_x,
                content_h,
                size,
                line_h,
                spans,
                lines,
            )
        }
        DisplayKind::Code => {
            let z = (typo.body.size / 16.0).max(0.75);
            let size = typo.code.size;
            let line_h = typo.code.line_height;
            let pad_x = 14.0 * z;
            let pad_y = 12.0 * z;
            let header_h = typo.code.header_height;
            let card_x = base_x;
            let card_w = (width - base_x).max(40.0);
            let text_x = base_x + pad_x;
            let font = Font::mono(size);
            let spans = code_spans(
                &block.text,
                block.code_lang.as_deref(),
                font,
                colors.code_text,
                &colors,
            );
            let inner_w = (width - text_x - pad_x).max(40.0);
            let lines = layout_inline::wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            let content_h = lines.len().max(1) as f32 * line_h;
            let top_pad = header_h + pad_y;
            let card_bottom = top_pad + content_h + pad_y;
            let mut preview_h = 0.0;
            if is_mermaid(block.code_lang.as_deref()) {
                let mut caches = preview.borrow_mut();
                preview_h = crate::preview::mermaid::layout_preview(
                    &mut caches.mermaid,
                    &block.text,
                    style,
                    card_w,
                    background,
                    fonts,
                )
                .map(|layout| layout.canvas_size().1 + 12.0)
                .unwrap_or(0.0);
            }
            let preview_top = if preview_h > 0.0 {
                card_bottom + 12.0
            } else {
                0.0
            };
            let mut layout = base_layout(
                card_bottom + preview_h + gap,
                top_pad,
                text_x,
                content_h,
                size,
                line_h,
                spans,
                lines,
            );
            layout.card = true;
            layout.card_x = card_x;
            layout.card_w = card_w;
            layout.card_pad_y = pad_y;
            layout.preview_h = preview_h;
            layout.preview_top = preview_top;
            layout
        }
        DisplayKind::Source(kind) => {
            let z = (typo.body.size / 16.0).max(0.75);
            let size = typo.code.size * 0.95;
            let line_h = typo.code.line_height;
            let pad_x = 12.0 * z;
            let pad_y = 10.0 * z;
            let card_x = base_x;
            let card_w = (width - base_x).max(40.0);
            let text_x = base_x + pad_x;
            let spans = vec![StyleSpan {
                range: 0..block.text.len(),
                font: Font::mono(size),
                color: colors.code_text,
                code_bg: false,
                highlight: false,
                strike: false,
                link: false,
                object: None,
            }];
            let inner_w = (width - text_x - pad_x).max(40.0);
            let lines = layout_inline::wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            let content_h = lines.len().max(1) as f32 * line_h;
            let card_bottom = pad_y * 2.0 + content_h;
            let mut preview_h = 0.0;
            let mut preview_text = String::new();
            let mut preview_spans = Vec::new();
            let mut preview_lines = Vec::new();
            match kind {
                SourceKind::Math => {
                    let spec = typo.math;
                    let mut caches = preview.borrow_mut();
                    if let Some(math) =
                        caches
                            .math
                            .layout(&block.text, true, spec.display_size, colors.text, fonts)
                    {
                        preview_h = math.asc + math.desc + spec.pad_y * 2.0 + 12.0;
                    }
                }
                SourceKind::Html => {
                    preview_text = crate::preview::html::preview_text(&block.text, colors.is_dark);
                    if !preview_text.is_empty() {
                        let caption_size = typo.body.size * 0.94;
                        let caption_line = typo.body.line_height;
                        preview_spans.push(StyleSpan {
                            range: 0..preview_text.len(),
                            font: Font::ui(caption_size),
                            color: colors.caption,
                            code_bg: false,
                            highlight: false,
                            strike: false,
                            link: false,
                            object: None,
                        });
                        preview_lines = layout_inline::wrap_text(
                            fonts,
                            &preview_text,
                            &preview_spans,
                            (width - base_x).max(40.0),
                            caption_line,
                        );
                        preview_h = preview_lines.len() as f32 * caption_line + 12.0;
                    }
                }
            }
            let preview_top = if preview_h > 0.0 {
                card_bottom + 12.0
            } else {
                0.0
            };
            let mut layout = base_layout(
                card_bottom + preview_h + gap,
                pad_y,
                text_x,
                content_h,
                size,
                line_h,
                spans,
                lines,
            );
            layout.card = true;
            layout.card_x = card_x;
            layout.card_w = card_w;
            layout.card_pad_y = pad_y;
            layout.preview_h = preview_h;
            layout.preview_top = preview_top;
            layout.preview_text = preview_text;
            layout.preview_spans = preview_spans;
            layout.preview_lines = preview_lines;
            layout
        }
        DisplayKind::TableCell => {
            let spec = typo.table;
            let size = spec.size;
            let line_h = spec.line_height;
            let pad_x = spec.pad_x;
            let pad_y = spec.pad_y;
            let (cols, col, align, header) = block
                .table
                .as_ref()
                .map(|meta| (meta.cols.max(1), meta.col, meta.align, meta.header))
                .unwrap_or((1, 0, aimio_richtext::Align::None, false));
            let cell_w = ((width - base_x).max(40.0)) / cols as f32;
            let card_x = base_x + col as f32 * cell_w;
            let text_x = card_x + pad_x;
            let mut font = Font::ui(size);
            if header {
                font = font.weight(FontWeight(typo.table_header_weight));
            }
            let spans = layout_inline::text_spans(block, font, size, colors.text, &typo, &colors);
            let inner_w = (cell_w - pad_x * 2.0).max(20.0);
            let mut lines = layout_inline::wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            layout_inline::align_lines(fonts, &mut lines, &spans, &block.text, inner_w, align);
            let content_h = lines.len().max(1) as f32 * line_h;
            let mut layout = base_layout(
                content_h + pad_y * 2.0,
                pad_y,
                text_x,
                content_h,
                size,
                line_h,
                spans,
                lines,
            );
            layout.card_x = card_x;
            layout.card_w = cell_w;
            layout.card_pad_y = pad_y;
            layout.cell_h = content_h + pad_y * 2.0;
            layout
        }
        DisplayKind::Raw => {
            let size = typo.code.size * 0.95;
            let line_h = typo.code.line_height;
            let spans = if block.text.is_empty() {
                Vec::new()
            } else {
                vec![StyleSpan {
                    range: 0..block.text.len(),
                    font: Font::mono(size),
                    color: colors.caption,
                    code_bg: false,
                    highlight: false,
                    strike: false,
                    link: false,
                    object: None,
                }]
            };
            let text_x = base_x + 2.0;
            let inner_w = (width - text_x - 4.0).max(40.0);
            let lines = layout_inline::wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            let content_h = lines.len().max(1) as f32 * line_h;
            base_layout(
                content_h + gap,
                2.0,
                text_x,
                content_h,
                size,
                line_h,
                spans,
                lines,
            )
        }
        DisplayKind::ThematicBreak => {
            let mut layout = base_layout(
                24.0 + gap,
                12.0,
                base_x,
                0.0,
                typo.body.size,
                24.0,
                Vec::new(),
                Vec::new(),
            );
            layout.top_pad = 12.0;
            layout
        }
    }
}
