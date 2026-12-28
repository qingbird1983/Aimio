//! 基座块排版：代码/Mermaid/公式/frontmatter/callout/源码回退（Phase-12 M3，消费 L1 投影）。

use super::text::TextEngineExt;
use crate::document::PlacePath;
use crate::render::typography::Typography;
use crate::scene::{Align, FontSpec as Font, Rect};
use crate::semantic::source::{LayoutBlock, LayoutFamily, LayoutGroup};

use super::inline;
use super::inline_flat::synthetic_text;
use super::layout::{BlockEnv, BuiltBlock, Ctx, append_inline_at, layout_block_into, linear_color};
use super::types::Item;

/// 顶层块前/后间距（统一基座口径，供排版与估算共用）。
pub(super) fn block_spacing(group: &LayoutGroup, index: usize, typo: &Typography) -> (f32, f32) {
    let z = typo.body.size / 16.0;
    if group.from_html {
        return (typo.block_gap, typo.block_gap);
    }
    match group.blocks.first().map(|block| &block.family) {
        Some(LayoutFamily::Heading { level }) => {
            let spec = typo.heading_at(*level, index == 0);
            (spec.top, spec.bottom)
        }
        Some(LayoutFamily::Table(_)) => (22.0 * z, 22.0 * z),
        Some(LayoutFamily::Callout { .. }) => (16.0 * z, 24.0 * z),
        Some(LayoutFamily::ImageBlock(_)) => (16.0 * z, 18.0 * z),
        _ => (typo.block_gap, typo.block_gap),
    }
}

/// 空段落：预览基准下不占高度；编辑态只补零宽锚点行（高度同样 0），
/// 让新建/清空的段落可由覆盖层落光标、显示光标框，且不被 `normalize_caret` 拉回文首。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_empty_paragraph(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    if ctx.options.editing {
        let laid = inline::empty_anchor_line(
            ctx.engine,
            out.id,
            &block.path,
            1.0,
            typo.body.size,
            typo.body.line_height,
        );
        out.push_inline(ctx.engine, origin_x, origin_y, &laid);
        // 空段落不占高度（预览基准）：锚点行只提供覆盖层的光标/命中几何。
        return laid.height;
    }
    let align = block.align.unwrap_or(env.align);
    let laid = append_inline_at(
        ctx,
        out,
        &block.path,
        &[],
        Font::ui(typo.body.size),
        typo.body.size,
        linear_color(ctx, env),
        typo.body.line_height,
        origin_x,
        origin_y,
        width,
        false,
        align,
    );
    laid.height
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_fallback_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    raw: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let spec = ctx.style.typo.code;
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let atoms = synthetic_text(raw);
    let items_before = out.items.len();
    let laid = append_inline_at(
        ctx,
        out,
        path,
        &atoms,
        Font::source(spec.size),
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
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_mermaid(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let background = if ctx.style.colors.is_dark {
        crate::scene::Color::hex(0x181818)
    } else {
        crate::scene::Color::hex(0xffffff)
    };
    let style = crate::render::diagram::DiagramStyle::new(ctx.style.colors, ctx.style.typo);
    let result = ctx.media.layout_mermaid(
        source,
        &style,
        width.max(1.0),
        background,
        ctx.engine,
        ctx.localizer,
    );
    match result {
        Ok(layout) => {
            let (layout_w, canvas_h) = layout.canvas_size();
            let pad = 18.0 * z;
            let x = origin_x + ((width - layout_w) * 0.5).max(0.0);
            out.items.push(Item::Mermaid {
                vector: std::rc::Rc::new(crate::media::diagram::to_vector_asset(
                    &layout, ctx.engine,
                )),
                x,
                y: origin_y + pad,
                label: format!("mermaid: {}", super::quote::quoted_head(source)),
            });
            pad * 2.0 + canvas_h
        }
        Err(message) => {
            let gap = 6.0 * z;
            let atoms = synthetic_text(&format!("⚠ {message}"));
            let laid = append_inline_at(
                ctx,
                out,
                path,
                &atoms,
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
                path,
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
    path: &PlacePath,
    tex: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    _env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let spec = typo.math;
    let Some(math) = ctx.media.layout_math(
        tex,
        true,
        spec.display_size,
        ctx.style.colors.text,
        ctx.engine,
    ) else {
        return layout_fallback_source(ctx, out, path, tex, origin_x, origin_y, width);
    };
    let math_w = math.w.ceil().max(1.0);
    let height = math.asc + math.desc + spec.pad_y * 2.0;
    let baseline = spec.pad_y + math.asc;
    let x = origin_x + ((width - math_w) * 0.5).max(0.0);
    out.items.push(Item::Math {
        vector: std::rc::Rc::new(crate::media::math::to_vector_asset(&math)),
        x,
        baseline_y: origin_y + baseline,
        rect: Rect::new(x, origin_y, math_w, height),
        label: format!("formula: {}", super::quote::quoted_head(tex)),
        anchor: None,
    });
    height
}

/// 读态 frontmatter：折叠摘要行（24px）+ 展开键值表卡片（覆盖层交互状态驱动）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_frontmatter_summary(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    raw: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let colors = ctx.style.colors;
    let typo = &ctx.style.typo;
    let ui = ctx.ui.of(out.id);
    let row_h = 24.0;
    let summary = crate::document::meta::frontmatter_summary(raw);
    if ctx.style.still {
        // 缩略静态：不声明折叠控件，只留摘要行（预览同口径，字号取 caption_size）。
        let font = Font::ui(typo.caption_size);
        // cpui 文本元素未显式给行高时单行高 = ceil(ascent + descent)（预览 ui.text 同口径）。
        let metrics = ctx.engine.font_metrics(font);
        let line_h = (metrics.ascent + metrics.descent).ceil();
        let atoms = synthetic_text(&summary);
        let laid = append_inline_at(
            ctx,
            out,
            path,
            &atoms,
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
            crate::scene::IconName::ChevronDown
        } else {
            crate::scene::IconName::ChevronRight
        },
        rect: Rect::new(origin_x + 10.0, origin_y + 5.5, 13.0, 13.0),
        // 预览 ghost 按钮图标取 app 主题 foreground（中性前景色），不是文档正文色。
        color: ctx.style.ui_foreground,
    });
    let text_font = Font::ui(13.0);
    let text_baseline = origin_y + inline::baseline_in(&ctx.engine.font_metrics(text_font), row_h);
    out.items.push(Item::Text {
        x: origin_x + 43.0,
        baseline_y: text_baseline,
        text: summary,
        font: text_font,
        color: colors.caption,
    });
    // 编辑态展开由下方可编辑源码框承接（见 layout.rs），摘要行只保留折叠按钮。
    if !ui.frontmatter_open || ctx.options.editing {
        return row_h;
    }
    let spec = &typo.code;
    let z = typo.body.size / 16.0;
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let gap = 2.0 * z;
    let metrics = ctx.engine.font_metrics(text_font);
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
        let key_w = ctx.engine.width(text_font, key);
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

/// frontmatter 编辑态：折叠为摘要行；展开为摘要行（折叠按钮）+ 可编辑源码框（阅读展开仍键值卡）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_frontmatter_block(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    raw: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let head = layout_frontmatter_summary(ctx, out, path, raw, origin_x, origin_y, width);
    if !(ctx.options.editing && ctx.ui.of(out.id).frontmatter_open) {
        return head;
    }
    let body = super::source_box::layout_editable_source(
        ctx,
        out,
        path,
        raw,
        origin_x,
        origin_y + head,
        width,
    );
    head + body
}

/// 读态 callout 卡片（预览同口径：圆角底/描边、左内边距 16z、图标列 24z、标题+正文列 8z 间距）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_callout(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    kind: crate::document::CalloutKind,
    title: Option<&str>,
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
    let title_text = title
        .map(str::to_owned)
        .unwrap_or_else(|| ctx.localizer.text(super::callout::default_title_key(kind)));
    let tone = crate::render::colors::callout_tone(kind, ctx.style.colors.is_dark);
    let content_x = origin_x + pad + icon_col + gap;
    let content_w = (width - pad * 2.0 - icon_col - gap).max(20.0);
    let body = typo.body;
    let items_before = out.items.len();
    let title_atoms = synthetic_text(&title_text);
    let title_laid = append_inline_at(
        ctx,
        out,
        &block.path,
        &title_atoms,
        Font::ui(body.size).weight(typo.bold_weight),
        body.size,
        tone.ink,
        body.line_height,
        content_x,
        origin_y + pad,
        content_w,
        false,
        Align::Left,
    );
    if ctx.options.editing {
        // 编辑态 callout 头部命中：点击标题/头部打开类型与标题面板（阅读态不生成）。
        out.items.push(Item::Action {
            kind: super::types::ActionKind::CalloutEdit,
            rect: Rect::new(
                origin_x + pad,
                origin_y + pad,
                (width - pad * 2.0).max(1.0),
                title_laid.height.max(body.line_height),
            ),
            payload: String::new(),
        });
    }
    let mut y = origin_y + pad + title_laid.height;
    for child in &block.children {
        y += gap;
        let h = layout_block_into(ctx, out, child, content_x, y, content_w, env);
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
            name: super::callout::icon(kind),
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

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_quote(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let indent = typo.quote.bar_width + typo.quote.gap;
    let items_before = out.items.len();
    let mut y = origin_y;
    let mut quote_env = env;
    quote_env.quote_depth += 1;
    let smart_caret = (ctx.options.mark_visibility == crate::typeset::types::MarkVisibility::Smart)
        .then(|| ctx.ui.of(out.id).caret)
        .flatten();
    let head_revealed = smart_caret.as_ref().is_some_and(|caret| {
        caret.offset == 0
            && block
                .children
                .first()
                .is_some_and(|child| caret.path == child.path)
    });
    for (index, child) in block.children.iter().enumerate() {
        if index > 0 {
            y += typo.block_gap;
        }
        let h = layout_block_into(
            ctx,
            out,
            child,
            origin_x + indent,
            y,
            (width - indent).max(20.0),
            quote_env,
        );
        y += h;
    }
    let content_h = (y - origin_y).max(typo.body.line_height);
    if head_revealed {
        let font = Font::ui(typo.body.size);
        let baseline =
            origin_y + inline::baseline_in(&ctx.engine.font_metrics(font), typo.body.line_height);
        out.items.insert(
            items_before.min(out.items.len()),
            Item::Text {
                x: origin_x + 2.0,
                baseline_y: baseline,
                text: ">".to_owned(),
                font,
                color: ctx.style.colors.caption,
            },
        );
    } else {
        let bar = Item::Fill {
            rect: Rect::new(origin_x, origin_y, typo.quote.bar_width, content_h),
            color: ctx.style.colors.quote_border,
            radius: typo.quote.bar_width * 0.5,
        };
        out.items.insert(items_before.min(out.items.len()), bar);
    }
    content_h
}
