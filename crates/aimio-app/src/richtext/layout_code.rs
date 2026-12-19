//! 代码块与源码框/复杂块预览布局（对齐 `preview/code.rs` 与 `preview/{math,mermaid,html}`）。

use std::cell::RefCell;

use cpui::{Color, Font, FontSystem, FontWeight, Rect};

use crate::preview::document_theme::{DocumentColors, ReadingStyle};
use crate::preview::highlight::{TokenKind, language_label, resolve_fence};

use super::display::{DisplayBlock, SourceKind};
use super::layout::{BlockLayout, base_layout};
use super::layout_inline::{StyleSpan, font_box, wrap_text};
use super::preview::PreviewCaches;

fn is_mermaid(lang: Option<&str>) -> bool {
    lang.is_some_and(|lang| lang.trim().eq_ignore_ascii_case("mermaid"))
}

fn span_with_box(
    range: std::ops::Range<usize>,
    font: Font,
    color: Color,
    own_baseline: f32,
    x_height: f32,
) -> StyleSpan {
    StyleSpan {
        range,
        font,
        color,
        bg: None,
        bg_radius: 0.0,
        pad_x: 0.0,
        strike: false,
        object: None,
        object_text: None,
        shift: 0.0,
        border: None,
        hidden: false,
        own_baseline,
        x_height,
    }
}

fn code_span(
    range: std::ops::Range<usize>,
    font: Font,
    color: Color,
    fonts: &FontSystem,
) -> StyleSpan {
    let (own_baseline, x_height) = font_box(fonts, font);
    span_with_box(range, font, color, own_baseline, x_height)
}

#[allow(clippy::too_many_arguments)]
fn code_spans(
    text: &str,
    lang: Option<&str>,
    font: Font,
    base: Color,
    colors: &DocumentColors,
    fonts: &FontSystem,
    cache: &mut crate::preview::highlight::HighlightCache,
    cache_key: u64,
) -> Vec<StyleSpan> {
    let language = lang.and_then(resolve_fence);
    if language.is_none() || text.is_empty() {
        return vec![code_span(0..text.len(), font, base, fonts)];
    }
    let cached = cache.lines_cached(language, text, cache_key);
    let (span_baseline, span_x_height) = font_box(fonts, font);
    let span = |range: std::ops::Range<usize>, color: Color| {
        span_with_box(range, font, color, span_baseline, span_x_height)
    };
    let mut spans: Vec<StyleSpan> = Vec::new();
    let mut base_offset = 0usize;
    for tokens in cached.iter() {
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
                spans.push(span(at..start, base));
            }
            let color = match token.kind {
                TokenKind::Text => base,
                kind => colors.syntax.of(kind),
            };
            spans.push(span(start..end, color));
            at = end;
        }
        if at < line_end {
            spans.push(span(at..line_end, base));
        }
        base_offset = if line_end < text.len() {
            line_end + 1
        } else {
            text.len()
        };
    }
    if spans.is_empty() {
        spans.push(span(0..text.len(), base));
    }
    spans
}

/// 代码卡标题栏语言 pill 文本（Mermaid 特判与 `paint_code` 同口径）。
pub(crate) fn code_pill_label(lang: Option<&str>) -> String {
    if lang.is_some_and(|value| value.trim().eq_ignore_ascii_case("mermaid")) {
        "Mermaid".to_owned()
    } else {
        let language = lang.and_then(resolve_fence);
        language_label(lang, language)
    }
}

/// 代码块卡片：标题栏 36z（语言 pill + 底部 1px 线）、正文 pt 12z/pb 14z/pr 18z、
/// 文本左侧 56z、行号右对齐 38z（源行数 ≥2 才显示）、折行宽 = 卡片宽 - 56z - 18z。
pub(crate) fn layout_code(
    block: &DisplayBlock,
    base_x: f32,
    avail: f32,
    fonts: &FontSystem,
    style: &ReadingStyle,
    background: Color,
    preview: &RefCell<PreviewCaches>,
) -> BlockLayout {
    let typo = style.typo;
    let colors = style.colors;
    let spec = typo.code;
    let card_w = avail.max(40.0);
    let show_numbers = block.text.split('\n').count() >= 2;
    let font = Font::mono(spec.size);
    let spans = {
        let mut caches = preview.borrow_mut();
        code_spans(
            &block.text,
            block.code_lang.as_deref(),
            font,
            colors.code_text,
            &colors,
            fonts,
            &mut caches.highlight,
            block.rev,
        )
    };
    let wrap_w = (card_w - spec.code_left - spec.code_right).max(1.0);
    let lines = wrap_text(fonts, &block.text, &spans, wrap_w, spec.line_height);
    let content_h = lines.len().max(1) as f32 * spec.line_height;
    let header_h = spec.header_height;
    let top_pad = header_h + spec.body_pad_top;
    let card_h = header_h + spec.body_pad_top + content_h + spec.code_bottom;
    let mut preview_h = 0.0f32;
    let mut preview_text = String::new();
    let mut preview_spans = Vec::new();
    let mut preview_lines = Vec::new();
    let mut preview_line_h = 0.0f32;
    let mut preview_baseline = 0.0f32;
    let mut preview_glyph_top = 0.0f32;
    let mut preview_glyph_h = 0.0f32;
    let mut preview_gap = 0.0f32;
    if is_mermaid(block.code_lang.as_deref()) {
        let mut caches = preview.borrow_mut();
        let pad = 18.0 * (typo.body.size / 16.0);
        match caches
            .mermaid
            .layout(&block.text, style, card_w, background, fonts)
        {
            Ok(layout) => preview_h = layout.canvas_size().1 + pad * 2.0,
            Err(error) => {
                // 失败回退与预览同口径：`⚠ 错误` 行（源码卡本身即上方可编辑源码框）。
                preview_text = format!("⚠ {}", crate::preview::mermaid::error_message(&error));
                let size = typo.body.size;
                let line_h = typo.body.line_height;
                let font = Font::ui(size);
                preview_spans.push(code_span(
                    0..preview_text.len(),
                    font,
                    colors.caption,
                    fonts,
                ));
                preview_lines = wrap_text(fonts, &preview_text, &preview_spans, card_w, line_h);
                preview_h = preview_lines.len() as f32 * line_h;
                let cap = base_layout(style, fonts, size, line_h);
                preview_line_h = line_h;
                preview_baseline = cap.baseline;
                preview_glyph_top = cap.glyph_top;
                preview_glyph_h = cap.glyph_h;
                preview_gap = 8.0 * (typo.body.size / 16.0);
            }
        }
    }
    let preview_top = if preview_h > 0.0 {
        card_h + preview_gap
    } else {
        0.0
    };
    let mut layout = base_layout(style, fonts, spec.size, spec.line_height);
    layout.height = card_h + preview_gap + preview_h;
    layout.top_pad = top_pad;
    layout.text_x = base_x + spec.code_left;
    layout.inner_w = wrap_w;
    layout.content_h = content_h;
    layout.spans = spans;
    layout.lines = lines;
    layout.card = true;
    layout.card_x = base_x;
    layout.card_w = card_w;
    layout.card_h = card_h;
    layout.code_numbers = show_numbers;
    let header_font = Font::ui(spec.header_size).weight(FontWeight(500));
    let pill_label = code_pill_label(block.code_lang.as_deref());
    let text_w = fonts.measure(header_font, &pill_label);
    let pill_w = (text_w + spec.pill_pad_x * 2.0).max(56.0 * (spec.size / 14.0));
    let head_h = (header_h - 1.0).max(1.0);
    layout.chrome_pill = Some(Rect::new(
        spec.pill_edge,
        (head_h - spec.pill_height) * 0.5,
        pill_w,
        spec.pill_height,
    ));
    let copy_size = 24.0 * (spec.size / 14.0);
    layout.chrome_copy = Some(Rect::new(
        (card_w - spec.pill_edge - copy_size).max(spec.pill_edge),
        (head_h - copy_size) * 0.5,
        copy_size,
        copy_size,
    ));
    layout.preview_h = preview_h;
    layout.preview_top = preview_top;
    layout.preview_text = preview_text;
    layout.preview_spans = preview_spans;
    layout.preview_lines = preview_lines;
    layout.preview_line_h = preview_line_h;
    layout.preview_baseline = preview_baseline;
    layout.preview_glyph_top = preview_glyph_top;
    layout.preview_glyph_h = preview_glyph_h;
    layout
}

/// 源码框（公式/HTML）：按 `preview/code.rs::render_fallback` 卡片规格（圆角 8z、
/// 内边距 20z/16z、mono 14z/22z）+ 下方预览区（公式 pad_y、Mermaid 18z、HTML 纯文本）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_source(
    block: &DisplayBlock,
    kind: SourceKind,
    base_x: f32,
    avail: f32,
    fonts: &FontSystem,
    style: &ReadingStyle,
    preview: &RefCell<PreviewCaches>,
    image_visual: Option<&super::image::ImageVisual>,
) -> BlockLayout {
    let typo = style.typo;
    let colors = style.colors;
    let spec = typo.code;
    let card_w = avail.max(40.0);
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let font = Font::mono(spec.size);
    let spans = vec![code_span(
        0..block.text.len(),
        font,
        colors.code_text,
        fonts,
    )];
    let inner_w = (card_w - pad_x * 2.0).max(1.0);
    let lines = wrap_text(fonts, &block.text, &spans, inner_w, spec.line_height);
    let content_h = lines.len().max(1) as f32 * spec.line_height;
    let card_h = pad_y * 2.0 + content_h;
    let mut preview_h = 0.0f32;
    let mut preview_text = String::new();
    let mut preview_spans = Vec::new();
    let mut preview_lines = Vec::new();
    let mut preview_line_h = 0.0f32;
    let mut preview_baseline = 0.0f32;
    let mut preview_glyph_top = 0.0f32;
    let mut preview_glyph_h = 0.0f32;
    let mut preview_image = None;
    match kind {
        SourceKind::Math => {
            let math_spec = typo.math;
            let mut caches = preview.borrow_mut();
            if let Some(math) = caches.math.layout(
                &block.text,
                true,
                math_spec.display_size,
                colors.text,
                fonts,
            ) {
                preview_h = math.asc + math.desc + math_spec.pad_y * 2.0;
            }
        }
        SourceKind::Image => {
            if let Some(meta) = &block.image {
                let geo = super::image::image_geometry(
                    image_visual,
                    base_x,
                    base_x + card_w,
                    &meta.alt,
                    fonts,
                    style,
                );
                preview_h = geo.total_h;
                preview_image = Some(geo.image);
            }
        }
        SourceKind::Html => {
            preview_text = crate::preview::html::preview_text(&block.text, colors.is_dark);
            if !preview_text.is_empty() {
                let size = typo.body.size;
                let line_h = typo.body.line_height;
                let font = Font::ui(size);
                preview_spans.push(code_span(0..preview_text.len(), font, colors.text, fonts));
                preview_lines = wrap_text(fonts, &preview_text, &preview_spans, card_w, line_h);
                preview_h = preview_lines.len() as f32 * line_h;
                let cap = base_layout(style, fonts, size, line_h);
                preview_line_h = line_h;
                preview_baseline = cap.baseline;
                preview_glyph_top = cap.glyph_top;
                preview_glyph_h = cap.glyph_h;
            }
        }
        SourceKind::Frontmatter => {}
    }
    let z = (typo.body.size / 16.0).max(0.75);
    let gap = if preview_h > 0.0 && matches!(kind, SourceKind::Html | SourceKind::Image) {
        8.0 * z
    } else {
        0.0
    };
    let preview_top = if preview_h > 0.0 { card_h + gap } else { 0.0 };
    let mut layout = base_layout(style, fonts, spec.size, spec.line_height);
    layout.height = card_h + gap + preview_h;
    layout.top_pad = pad_y;
    layout.text_x = base_x + pad_x;
    layout.inner_w = inner_w;
    layout.content_h = content_h;
    layout.spans = spans;
    layout.lines = lines;
    layout.card = true;
    layout.card_x = base_x;
    layout.card_w = card_w;
    layout.card_h = card_h;
    layout.preview_h = preview_h;
    layout.preview_top = preview_top;
    layout.preview_text = preview_text;
    layout.preview_spans = preview_spans;
    layout.preview_lines = preview_lines;
    layout.preview_line_h = preview_line_h;
    layout.preview_baseline = preview_baseline;
    layout.preview_glyph_top = preview_glyph_top;
    layout.preview_glyph_h = preview_glyph_h;
    if let Some(mut img) = preview_image {
        img.y += preview_top;
        if let Some(caption) = &mut img.caption {
            caption.y += preview_top;
        }
        layout.image = Some(img);
    }
    if matches!(kind, SourceKind::Frontmatter) {
        let size = 24.0 * z;
        layout.chrome_fold = Some(Rect::new(
            (card_w - spec.pill_edge - size).max(0.0),
            spec.fallback_pad_y * 0.4,
            size,
            size,
        ));
    }
    layout
}
