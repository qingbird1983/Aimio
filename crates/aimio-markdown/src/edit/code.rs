//! 编辑页代码卡与源码框布局（Phase-12 M4b，自 app `richtext/layout_code.rs` 迁入核心并去 cpui）：
//! 代码卡（语言 pill/复制按钮/行号/Mermaid 预览）与源码框（Math/HTML/Image/Frontmatter + 预览）。

use std::ops::Range;
use std::rc::Rc;

use crate::render::highlight::{HighlightCache, TokenKind, language_label, resolve_fence};
use crate::scene::{Color, FontSpec as Font, Rect};
use crate::typeset::text::TextEngineExt;

use super::EditEnv;
use super::display::{DisplayBlock, SourceKind};
use super::image::ImageVisual;
use super::inline::{StyleSpan, font_box, wrap_text};
use super::layout::{BlockLayout, PreviewMedia, base_layout};

fn is_mermaid(lang: Option<&str>) -> bool {
    lang.is_some_and(|lang| lang.trim().eq_ignore_ascii_case("mermaid"))
}

fn span_with_box(
    range: Range<usize>,
    font: Font,
    color: Color,
    own_baseline: f32,
    x_height: f32,
) -> StyleSpan {
    StyleSpan {
        model: range.clone(),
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

pub(super) fn code_span(
    env: &EditEnv<'_>,
    range: Range<usize>,
    font: Font,
    color: Color,
) -> StyleSpan {
    let (own_baseline, x_height) = font_box(env.engine, font);
    span_with_box(range, font, color, own_baseline, x_height)
}

#[allow(clippy::too_many_arguments)]
fn code_spans(
    env: &EditEnv<'_>,
    text: &str,
    lang: Option<&str>,
    font: Font,
    base: Color,
    cache: &mut HighlightCache,
    cache_key: u64,
) -> Vec<StyleSpan> {
    let language = lang.and_then(resolve_fence);
    if language.is_none() || text.is_empty() {
        return vec![code_span(env, 0..text.len(), font, base)];
    }
    let cached = cache.lines_cached(language, text, cache_key);
    let (span_baseline, span_x_height) = font_box(env.engine, font);
    let span = |range: Range<usize>, color: Color| {
        span_with_box(range, font, color, span_baseline, span_x_height)
    };
    let colors = env.colors();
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

/// 代码卡标题栏语言 pill 文本（Mermaid 特判与编辑页 paint 同口径）。
pub fn code_pill_label(lang: Option<&str>) -> String {
    if is_mermaid(lang) {
        "Mermaid".to_owned()
    } else {
        let language = lang.and_then(resolve_fence);
        language_label(lang, language)
    }
}

/// 代码块卡片：标题栏 36z（语言 pill + 底部 1px 线）、正文 pt 12z/pb 14z/pr 18z、
/// 文本左侧 56z、行号右对齐 38z（源行数 ≥2 才显示）、折行宽 = 卡片宽 - 56z - 18z。
pub(super) fn layout_code(
    env: &EditEnv<'_>,
    highlight: &mut HighlightCache,
    block: &DisplayBlock,
    base_x: f32,
    avail: f32,
) -> BlockLayout {
    let typo = env.typo();
    let colors = env.colors();
    let spec = typo.code;
    let card_w = avail.max(40.0);
    let show_numbers = block.text.split('\n').count() >= 2;
    let font = Font::mono(spec.size);
    let spans = code_spans(
        env,
        &block.text,
        block.code_lang.as_deref(),
        font,
        colors.code_text,
        highlight,
        block.rev,
    );
    let wrap_w = (card_w - spec.code_left - spec.code_right).max(1.0);
    let lines = wrap_text(env.engine, &block.text, &spans, wrap_w, spec.line_height);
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
    let mut preview_media = None;
    if is_mermaid(block.code_lang.as_deref()) {
        let pad = 18.0 * (typo.body.size / 16.0);
        let background = if colors.is_dark {
            Color::hex(0x181818)
        } else {
            Color::hex(0xffffff)
        };
        match env
            .media
            .layout_mermaid(&block.text, card_w, background, colors.is_dark)
        {
            Ok(layout) => {
                preview_h = layout.height + pad * 2.0;
                preview_media = Some(PreviewMedia::Mermaid(Rc::new(layout)));
            }
            Err(error) => {
                preview_text = format!("⚠ {error}");
                let size = typo.body.size;
                let line_h = typo.body.line_height;
                let font = Font::ui(size);
                preview_spans.push(code_span(env, 0..preview_text.len(), font, colors.caption));
                preview_lines =
                    wrap_text(env.engine, &preview_text, &preview_spans, card_w, line_h);
                preview_h = preview_lines.len() as f32 * line_h;
                let cap = base_layout(env, size, line_h);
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
    let mut layout = base_layout(env, spec.size, spec.line_height);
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
    let header_font = Font::ui(spec.header_size).weight(500);
    let pill_label = code_pill_label(block.code_lang.as_deref());
    let text_w = env.engine.width(header_font, &pill_label);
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
    layout.preview_media = preview_media;
    layout
}

/// 源码框（公式/HTML/图片/frontmatter 展开）：圆角 8z、内边距 20z/16z、mono 14z/22z + 下方预览区。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_source(
    env: &EditEnv<'_>,
    block: &DisplayBlock,
    kind: SourceKind,
    base_x: f32,
    avail: f32,
    image_visual: Option<&ImageVisual>,
) -> BlockLayout {
    let typo = env.typo();
    let colors = env.colors();
    let spec = typo.code;
    let card_w = avail.max(40.0);
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let font = Font::mono(spec.size);
    let spans = vec![code_span(env, 0..block.text.len(), font, colors.code_text)];
    let inner_w = (card_w - pad_x * 2.0).max(1.0);
    let lines = wrap_text(env.engine, &block.text, &spans, inner_w, spec.line_height);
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
    let mut preview_media = None;
    match kind {
        SourceKind::Math => {
            let math_spec = typo.math;
            if let Some(math) =
                env.media
                    .layout_math(&block.text, true, math_spec.display_size, colors.text)
            {
                preview_h = math.ascent + math.descent + math_spec.pad_y * 2.0;
                preview_media = Some(PreviewMedia::Math(Rc::new(math)));
            }
        }
        SourceKind::Image => {
            if let Some(meta) = &block.image {
                let visual = image_visual.cloned().unwrap_or(ImageVisual::Pending);
                let geo = super::image::image_geometry(
                    visual,
                    base_x,
                    base_x + card_w,
                    &meta.alt,
                    env.engine,
                    typo,
                    colors,
                );
                preview_h = geo.total_h;
                preview_image = Some(geo.image);
            }
        }
        SourceKind::Html => {
            preview_text = crate::semantic::html::preview_text(&block.text, colors.is_dark);
            if !preview_text.is_empty() {
                let size = typo.body.size;
                let line_h = typo.body.line_height;
                let font = Font::ui(size);
                preview_spans.push(code_span(env, 0..preview_text.len(), font, colors.text));
                preview_lines =
                    wrap_text(env.engine, &preview_text, &preview_spans, card_w, line_h);
                preview_h = preview_lines.len() as f32 * line_h;
                let cap = base_layout(env, size, line_h);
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
    let mut layout = base_layout(env, spec.size, spec.line_height);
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
    layout.preview_media = preview_media;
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
