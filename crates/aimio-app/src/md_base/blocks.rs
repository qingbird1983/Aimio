//! 基座块排版：代码/Mermaid/公式/frontmatter/callout/源码回退（Phase-12 W1）。
//! 图片见 images.rs，表格/列表见 locks_table.rs。

use aimio_richtext::{Align, Block, PlacePath, RichText};
use cpui::{Font, FontWeight, Rect};

use super::inline::{self, Leaf};
use super::inline_query;
use super::layout::{BlockEnv, BuiltBlock, Ctx, append_inline, layout_block_into};
use super::types::Item;
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_fallback_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    raw: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let spec = ctx.style.typo.code;
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let rich = RichText::plain(raw);
    let items_before = out.items.len();
    let laid = append_inline(
        ctx,
        out,
        chain,
        &rich,
        Font::mono(spec.size),
        spec.size,
        ctx.style.colors.code_text,
        spec.line_height,
        origin_x + pad_x,
        origin_y + pad_y,
        (width - pad_x * 2.0).max(1.0),
        false,
        Align::Left,
    );
    let height = laid.height + pad_y * 2.0;
    out.items.insert(
        items_before.min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, height),
            color: ctx.style.colors.code_fill,
            radius: spec.fallback_radius,
        },
    );
    height
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_code(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    block: &Block,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    _env: BlockEnv,
    lang: Option<&str>,
) -> f32 {
    use crate::preview::highlight::{Token, TokenKind, language_label, resolve_fence};

    let typo = &ctx.style.typo;
    let spec = &typo.code;
    let colors = ctx.style.colors;
    let value = block.text.text.as_str();
    let language = lang.and_then(resolve_fence);
    let label = language_label(lang, language);
    let content_hash = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        lang.unwrap_or("").hash(&mut hasher);
        value.hash(&mut hasher);
        hasher.finish()
    };
    let token_lines = {
        let mut cache = ctx.highlight.borrow_mut();
        cache.lines_cached(language, value, content_hash)
    };
    let source_lines: Vec<&str> = value.split('\n').collect();
    let show_numbers = source_lines.len() >= 2;
    let inner_w = (width - spec.code_left - spec.code_right).max(1.0);
    let path = super::layout::wrap_path(chain, PlacePath::Text);
    let leaf = Leaf {
        block: out.id,
        path: &path,
        rich: &block.text,
        meta: ctx.meta,
    };
    let items_before = out.items.len();
    let body_top = origin_y + spec.header_height + spec.body_pad_top;
    let mut y = body_top;
    let mut line_offset = 0usize;
    for (index, line) in source_lines.iter().enumerate() {
        let line_tokens: &[Token] = token_lines.get(index).map_or(&[], Vec::as_slice);
        let chunks = code_chunks(line, line_tokens, line_offset, ctx.style);
        let laid = inline::layout_code_line(
            ctx.style,
            ctx.fonts,
            Some(&leaf),
            &chunks,
            spec.size,
            spec.line_height,
            inner_w,
        );
        if show_numbers {
            let number_font = Font::ui(spec.gutter_size);
            let label = (index + 1).to_string();
            let number_w = ctx.fonts.measure(number_font, &label);
            let baseline =
                y + inline::baseline_in(&ctx.fonts.metrics(number_font), spec.line_height);
            out.items.push(Item::Text {
                x: origin_x + spec.gutter_right - number_w,
                baseline_y: baseline,
                text: label,
                font: number_font,
                color: colors.code_line_number,
            });
        }
        let line_x = origin_x + spec.code_left;
        out.items
            .extend(inline_query::items(&laid, ctx.fonts, line_x, y));
        out.push_inline(line_x, y, &laid);
        y += laid.height;
        line_offset += line.len() + 1;
    }
    let height = spec.header_height + spec.body_pad_top + (y - body_top) + spec.code_bottom;
    let header_h = (spec.header_height - 1.0).max(1.0);
    out.items.insert(
        items_before.min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, height),
            color: colors.code_fill,
            radius: spec.radius,
        },
    );
    out.items.insert(
        (items_before + 1).min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, header_h),
            color: colors.code_header_fill,
            radius: spec.radius * 0.5,
        },
    );
    out.items.insert(
        (items_before + 2).min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y + header_h, width, 1.0),
            color: colors.code_header_divider,
            radius: 0.0,
        },
    );
    // 语言胶囊（常显）：最小宽 56z，圆角 6，高 24，水平/垂直居中于卡头。
    let z = spec.size / 14.0;
    let pill_font = Font::ui(spec.header_size).weight(FontWeight(500));
    let text_w = ctx.fonts.measure(pill_font, &label);
    let pill_w = (text_w + spec.pill_pad_x * 2.0).max(56.0 * z);
    let pill_x = origin_x + spec.pill_edge;
    let pill_y = origin_y + (header_h - spec.pill_height) * 0.5;
    out.items.push(Item::Fill {
        rect: Rect::new(pill_x, pill_y, pill_w, spec.pill_height),
        color: colors.code_pill_fill,
        radius: spec.pill_radius,
    });
    let baseline = pill_y + inline::baseline_in(&ctx.fonts.metrics(pill_font), spec.pill_height);
    out.items.push(Item::Text {
        x: pill_x + (pill_w - text_w) * 0.5,
        baseline_y: baseline,
        text: label,
        font: pill_font,
        color: colors.code_header_ink,
    });
    height
}

fn code_chunks(
    line: &str,
    tokens: &[crate::preview::highlight::Token],
    line_offset: usize,
    style: &crate::preview::document_theme::ReadingStyle,
) -> Vec<(usize, String, cpui::Color)> {
    use crate::preview::highlight::TokenKind;
    let mut chunks = Vec::new();
    let mut at = 0usize;
    for token in tokens {
        let start = token.start.min(line.len());
        let end = token.end.min(line.len());
        if start < at
            || start >= end
            || !line.is_char_boundary(start)
            || !line.is_char_boundary(end)
        {
            continue;
        }
        if start > at {
            chunks.push((
                line_offset + at,
                line[at..start].to_owned(),
                style.colors.code_text,
            ));
        }
        let color = match token.kind {
            TokenKind::Text => style.colors.code_text,
            kind => style.colors.syntax.of(kind),
        };
        chunks.push((line_offset + start, line[start..end].to_owned(), color));
        at = end;
    }
    if at < line.len() {
        chunks.push((
            line_offset + at,
            line[at..].to_owned(),
            style.colors.code_text,
        ));
    }
    if chunks.is_empty() {
        chunks.push((line_offset, " ".to_owned(), style.colors.code_text));
    }
    chunks
}

/// Mermaid 图表块：成功为居中图表画布（上下 18z），失败为错误提示 + 源码回退卡片。
pub(super) fn layout_mermaid(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let background = if ctx.style.colors.is_dark {
        cpui::Color::hex(0x181818)
    } else {
        cpui::Color::hex(0xffffff)
    };
    let result = {
        let mut cache = ctx.mermaid.borrow_mut();
        cache.layout(source, ctx.style, width.max(1.0), background, ctx.fonts)
    };
    match result {
        Ok(layout) => {
            let (canvas_w, canvas_h) = layout.canvas_size();
            let pad = 18.0 * z;
            let x = origin_x + ((width - canvas_w) * 0.5).max(0.0);
            out.items.push(Item::Mermaid {
                layout,
                x,
                y: origin_y + pad,
            });
            pad * 2.0 + canvas_h
        }
        Err(error) => {
            let message = crate::preview::mermaid::error_message(&error);
            let gap = 6.0 * z;
            let rich = RichText::plain(format!("⚠ {message}"));
            let laid = append_inline(
                ctx,
                out,
                chain,
                &rich,
                Font::ui(typo.body.size),
                typo.body.size,
                ctx.style.colors.caption,
                typo.body.line_height,
                origin_x,
                origin_y,
                width,
                false,
                Align::Left,
            );
            let card_h = layout_fallback_source(
                ctx,
                out,
                chain,
                source,
                origin_x,
                origin_y + laid.height + gap,
                width,
            );
            laid.height + gap + card_h
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_math(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    tex: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let spec = typo.math;
    if env.editing {
        let rich = if tex.is_empty() {
            RichText::default()
        } else {
            RichText::plain(tex)
        };
        let items_before = out.items.len();
        let laid = append_inline(
            ctx,
            out,
            chain,
            &rich,
            Font::ui(spec.display_size),
            spec.display_size,
            ctx.style.colors.text,
            typo.body.line_height,
            origin_x,
            origin_y + spec.pad_y,
            width,
            false,
            Align::Center,
        );
        let height = laid.height + spec.pad_y * 2.0;
        out.items.insert(
            items_before.min(out.items.len()),
            Item::Fill {
                rect: Rect::new(origin_x, origin_y, width, height),
                color: ctx.style.colors.code_fill,
                radius: typo.code.fallback_radius,
            },
        );
        return height;
    }
    let math = ctx.math.borrow_mut().layout(
        tex,
        true,
        spec.display_size,
        ctx.style.colors.text,
        ctx.fonts,
    );
    let Some(math) = math else {
        return layout_fallback_source(ctx, out, chain, tex, origin_x, origin_y, width);
    };
    let math_w = math.w.ceil().max(1.0);
    let height = math.asc + math.desc + spec.pad_y * 2.0;
    let baseline = spec.pad_y + math.asc;
    let x = origin_x + ((width - math_w) * 0.5).max(0.0);
    out.items.push(Item::Math {
        math,
        x,
        baseline_y: origin_y + baseline,
    });
    height
}

/// 读态 frontmatter：折叠摘要行（预览同口径：24px 行高，title: 行优先、否则首行）。
pub(super) fn layout_frontmatter_summary(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    raw: &str,
    origin_x: f32,
    origin_y: f32,
) -> f32 {
    let summary = aimio_richtext::meta::frontmatter_summary(raw);
    let height = 24.0;
    let font = Font::ui(ctx.style.typo.caption_size);
    out.items.push(Item::Text {
        x: origin_x + 28.0,
        baseline_y: origin_y + 12.0 + ctx.style.typo.caption_size * 0.35,
        text: summary,
        font,
        color: ctx.style.colors.caption,
    });
    height
}

/// 读态 callout 卡片（预览同口径：圆角底/描边、左内边距 16z、图标列 24z、标题+正文列 8z 间距）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_callout(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    head: &aimio_richtext::CalloutHead,
    block: &Block,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let pad = 16.0 * z;
    let icon_col = 24.0 * z;
    let gap = 8.0 * z;
    let (kind, title) = match crate::preview::callout::parse_callout_head(&head.raw) {
        Some((kind, title)) => (
            kind,
            title.unwrap_or_else(|| crate::preview::callout::default_title(kind).to_owned()),
        ),
        None => (
            crate::preview::document_theme::CalloutKind::Note,
            head.raw.trim().to_owned(),
        ),
    };
    let tone = crate::preview::document_theme::callout_tone(kind, ctx.style.colors.is_dark);
    let content_x = origin_x + pad + icon_col + gap;
    let content_w = (width - pad * 2.0 - icon_col - gap).max(20.0);
    let body = typo.body;
    let items_before = out.items.len();
    let title_rich = RichText::plain(title);
    let title_path = super::layout::wrap_path(chain, PlacePath::Text);
    let leaf = Leaf {
        block: out.id,
        path: &title_path,
        rich: &title_rich,
        meta: ctx.meta,
    };
    let title_laid = inline::layout(
        &leaf,
        ctx.style,
        ctx.fonts,
        Font::ui(body.size).weight(FontWeight(typo.bold_weight)),
        body.size,
        tone.ink,
        body.line_height,
        content_w,
        false,
        Align::Left,
    );
    out.items.extend(inline_query::items(
        &title_laid,
        ctx.fonts,
        content_x,
        origin_y + pad,
    ));
    let mut y = origin_y + pad + title_laid.height;
    let mut callout_env = env;
    callout_env.quote_depth += 1;
    for (index, child) in block.children.iter().enumerate() {
        y += gap;
        let mut child_chain = chain.to_vec();
        child_chain.push(index as u32);
        let h = layout_block_into(
            ctx,
            out,
            child,
            &child_chain,
            content_x,
            y,
            content_w,
            callout_env,
        );
        y += h;
    }
    let height = y + pad - origin_y;
    out.items.insert(
        items_before.min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, height),
            color: tone.fill,
            radius: 8.0 * z,
        },
    );
    height
}
