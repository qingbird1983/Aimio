//! 基座块排版：代码/Mermaid/公式/frontmatter/callout/源码回退（Phase-12 W1）。
//! 图片见 images.rs，表格/列表见 locks_table.rs。

use aimio_richtext::{Align, Block, InlineObject, PlacePath, RichDoc, RichText};
use cpui::{Font, FontWeight, Rect};

use super::inline::{self, Leaf};
use super::inline_query;
use super::layout::{BlockEnv, BuiltBlock, Ctx, append_inline, block_spacing, layout_block_into};
use super::types::Item;
use crate::preview::typography::Typography;

/// 译文行与相邻行合并间距用的首/尾块间距（统一模型口径，兼容旧 `md_extra::row_spacing`）。
pub(crate) fn row_spacing(rich: &RichDoc, typo: &Typography) -> (f32, f32) {
    let (Some(first), Some(last)) = (rich.blocks.first(), rich.blocks.last()) else {
        return (0.0, 0.0);
    };
    let before = block_spacing(first, 0, typo).0;
    let after = block_spacing(last, rich.blocks.len() - 1, typo).1;
    (before, after)
}

/// 仅含硬换行（独占 `<br>` 归一后的段落）：旧预览按 HTML `Break` 块计 4z 高。
pub(super) fn is_break_only_paragraph(rich: &RichText) -> bool {
    let mut has_break = false;
    for run in &rich.runs {
        match &run.marks.inline {
            Some(InlineObject::Break { .. }) => has_break = true,
            None => {
                let s = run.range.start.min(rich.text.len());
                let e = run.range.end.min(rich.text.len()).max(s);
                if !rich.text[s..e].trim().is_empty() {
                    return false;
                }
            }
            Some(_) => return false,
        }
    }
    has_break
}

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
                label: format!(
                    "mermaid: {}",
                    crate::preview::md_inline::quoted_head(source)
                ),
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
        rect: Rect::new(x, origin_y, math_w, height),
        label: format!("formula: {}", crate::preview::md_inline::quoted_head(tex)),
    });
    height
}

/// 读态 frontmatter：折叠摘要行（24px）+ 展开键值表卡片（覆盖层交互状态驱动）。
pub(super) fn layout_frontmatter_summary(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    raw: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let colors = ctx.style.colors;
    let typo = &ctx.style.typo;
    let ui = ctx.ui.of(out.id);
    let row_h = 24.0;
    let summary = aimio_richtext::meta::frontmatter_summary(raw);
    if ctx.style.still {
        // 缩略静态：不声明折叠控件，只留摘要行（预览同口径，字号取 caption_size）。
        let font = Font::ui(typo.caption_size);
        // cpui 文本元素未显式给行高时单行高 = ceil(ascent + descent)（预览 ui.text 同口径）。
        let metrics = ctx.fonts.metrics(font);
        let line_h = (metrics.ascent + metrics.descent).ceil();
        let laid = append_inline(
            ctx,
            out,
            chain,
            &RichText::plain(summary),
            font,
            typo.caption_size,
            colors.caption,
            line_h,
            origin_x,
            origin_y,
            width,
            false,
            Align::Left,
        );
        return laid.height;
    }
    // 预览 small ghost 按钮同口径：高 24、左右内边距 10、图标 13（font_size_sm 11 + 2）
    // + 行间距 6 + 空文本 → 宽 39；行 gap 4z 后摘要文本（字号 13）落在 x=43。
    let button = 39.0;
    out.items.push(Item::Action {
        kind: super::types::ActionKind::FrontmatterToggle,
        rect: Rect::new(origin_x, origin_y, button, row_h),
        payload: String::new(),
    });
    out.items.push(Item::NativeIcon {
        name: if ui.frontmatter_open {
            cpui::IconName::ChevronDown
        } else {
            cpui::IconName::ChevronRight
        },
        rect: Rect::new(origin_x + 10.0, origin_y + 5.5, 13.0, 13.0),
        // 预览 ghost 按钮图标取 app 主题 foreground（中性前景色），不是文档正文色。
        color: crate::ui::tokens::app_theme(colors.is_dark, false).foreground,
    });
    let text_font = Font::ui(13.0);
    let text_baseline = origin_y + inline::baseline_in(&ctx.fonts.metrics(text_font), row_h);
    out.items.push(Item::Text {
        x: origin_x + 43.0,
        baseline_y: text_baseline,
        text: summary,
        font: text_font,
        color: colors.caption,
    });
    if !ui.frontmatter_open {
        return row_h;
    }
    let spec = &typo.code;
    let z = typo.body.size / 16.0;
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let gap = 2.0 * z;
    let metrics = ctx.fonts.metrics(text_font);
    let line_h = (metrics.ascent + metrics.descent).ceil();
    let entries: Vec<(&str, &str)> = raw
        .lines()
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    let rows_h = entries.len() as f32 * line_h + entries.len().saturating_sub(1) as f32 * gap;
    let card_h = pad_y * 2.0 + rows_h;
    let card_y = origin_y + row_h;
    out.items.push(Item::Fill {
        rect: Rect::new(origin_x, card_y, width, card_h),
        color: colors.code_fill,
        radius: spec.fallback_radius,
    });
    out.items.push(Item::Border {
        rect: Rect::new(origin_x, card_y, width, card_h),
        color: colors.code_border,
        width: spec.border,
        radius: spec.fallback_radius,
        inside: true,
    });
    let mut y = card_y + pad_y;
    for (key, value) in entries {
        let baseline = y + inline::baseline_in(&metrics, line_h);
        let key_w = ctx.fonts.measure(text_font, key);
        out.items.push(Item::Text {
            x: origin_x + pad_x,
            baseline_y: baseline,
            text: key.to_owned(),
            font: text_font,
            color: colors.caption,
        });
        out.items.push(Item::Text {
            x: origin_x + pad_x + key_w + 8.0 * z,
            baseline_y: baseline,
            text: value.to_owned(),
            font: text_font,
            color: colors.text,
        });
        y += line_h + gap;
    }
    row_h + card_h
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
        math: ctx.math,
        cell: false,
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
    out.push_inline(ctx.fonts, content_x, origin_y + pad, &title_laid);
    let mut y = origin_y + pad + title_laid.height;
    for (index, child) in block.children.iter().enumerate() {
        y += gap;
        let mut child_chain = chain.to_vec();
        child_chain.push(index as u32);
        let h = layout_block_into(ctx, out, child, &child_chain, content_x, y, content_w, env);
        y += h;
    }
    let height = y + pad - origin_y;
    // 底色 → 描边 → 图标（描边须叠在底色之上）。
    out.items.insert(
        items_before.min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, height),
            color: tone.fill,
            radius: 8.0 * z,
        },
    );
    out.items.insert(
        (items_before + 1).min(out.items.len()),
        Item::Border {
            rect: Rect::new(origin_x, origin_y, width, height),
            color: tone.border,
            width: 1.0,
            radius: 8.0 * z,
            inside: true,
        },
    );
    out.items.insert(
        (items_before + 2).min(out.items.len()),
        Item::Icon {
            name: crate::preview::callout::icon(kind),
            rect: Rect::new(
                origin_x + pad + 3.0 * z,
                origin_y + pad + 3.0 * z,
                18.0 * z,
                18.0 * z,
            ),
            color: tone.ink,
        },
    );
    height
}
