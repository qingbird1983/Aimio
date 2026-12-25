//! 编辑显示态源码框与媒体槽登记（Phase-12 M4a/M4d；Phase-22 统一媒体域）：
//! 公式 / Mermaid / 独占图片默认只显示渲染结果，需要时在媒体下方展开统一源码卡。
//! 本文件只登记媒体槽（几何 / 能力 / 源码），悬停 chrome 显隐由场景命中 + app 覆盖层即时消费。

use crate::document::{DocPos, PlacePath};
use crate::scene::{Align, FontSpec as Font, Rect};
use crate::semantic::image::ImageNode;
use crate::semantic::source::{LayoutBlock, LayoutFamily};
use crate::typeset::inline_flat::synthetic_text;
use crate::typeset::layout::{BlockEnv, BuiltBlock, Ctx, append_inline_at};
use crate::typeset::media_card as mc;
use crate::typeset::media_card::MediaSpec;
use crate::typeset::types::{Item, MediaKind, MediaLink};

/// 追加源码框卡片（Definition 等非媒体块沿用）：mono 源码文本 + 卡片底/描边。
#[allow(clippy::too_many_arguments)]
fn append_source_card(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    origin_x: f32,
    origin_y: f32,
    card_w: f32,
) -> f32 {
    let spec = &ctx.style.typo.code;
    let colors = ctx.style.colors;
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let items_before = out.items.len();
    let atoms = synthetic_text(source);
    let laid = append_inline_at(
        ctx,
        out,
        path,
        &atoms,
        Font::mono(spec.size),
        spec.size,
        colors.code_text,
        spec.line_height,
        origin_x + pad_x,
        origin_y + pad_y,
        (card_w - pad_x * 2.0).max(1.0),
        false,
        Align::Left,
    );
    let card_h = pad_y * 2.0 + laid.height;
    out.items.insert(
        items_before.min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, card_w, card_h),
            color: colors.code_fill,
            radius: spec.fallback_radius,
        },
    );
    out.items.insert(
        (items_before + 1).min(out.items.len()),
        Item::Border {
            rect: Rect::new(origin_x, origin_y, card_w, card_h),
            color: colors.code_border,
            width: spec.border,
            radius: spec.fallback_radius,
            inside: true,
        },
    );
    card_h
}

/// 编辑态源码框（Definition）：可定位模型文本的源码卡片。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_editable_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    append_source_card(ctx, out, path, source, origin_x, origin_y, width.max(40.0))
}

fn added_media_rect(out: &BuiltBlock, items_before: usize) -> Option<Rect> {
    out.items[items_before..]
        .iter()
        .find_map(|item| match item {
            Item::Math { rect, .. } => Some(*rect),
            Item::Mermaid { x, y, vector, .. } => {
                Some(Rect::new(*x, *y, vector.width, vector.height))
            }
            Item::Image { rect, .. } | Item::A11yImage { rect, .. } => Some(*rect),
            _ => None,
        })
}

/// 编辑态公式块：公式排版 + 登记媒体槽（源码卡与悬停 chrome 由统一收尾/覆盖层负责）。
#[allow(clippy::too_many_arguments)]
fn layout_math_editing(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    tex: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let items_before = out.items.len();
    let media_h = super::blocks::layout_math(ctx, out, path, tex, origin_x, origin_y, width, env);
    if let Some(rect) = added_media_rect(out, items_before) {
        let radius = 8.0 * mc::z(ctx);
        let spec = MediaSpec::new(
            MediaKind::Math,
            rect,
            Rect::new(origin_x, origin_y, width, media_h),
            radius,
        )
        .source(tex.to_owned(), true, path.clone(), 0, origin_x, width);
        mc::register_media(ctx, out, spec);
    }
    media_h
}

/// 编辑态 Mermaid：图表排版 + 登记媒体槽（解析失败保留错误 + 源码回退，无槽）。
#[allow(clippy::too_many_arguments)]
fn layout_mermaid_editing(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let items_before = out.items.len();
    let media_h = super::blocks::layout_mermaid(ctx, out, path, source, origin_x, origin_y, width);
    if let Some(rect) = added_media_rect(out, items_before) {
        let radius = 8.0 * mc::z(ctx);
        let mut spec = MediaSpec::new(
            MediaKind::Mermaid,
            rect,
            Rect::new(origin_x, origin_y, width, media_h),
            radius,
        )
        .source(source.to_owned(), true, path.clone(), 0, origin_x, width);
        spec.zoomable = true;
        mc::register_media(ctx, out, spec);
    }
    media_h
}

/// 编辑态图片块（独占图片 / 链接单图段落）：与阅读态同排图片 + alt 题注 + 登记媒体槽。
#[allow(clippy::too_many_arguments)]
fn layout_image_editing(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    image: &ImageNode,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    align: Align,
) -> f32 {
    let items_before = out.items.len();
    let media_h = super::images::layout_image_block(
        ctx,
        out,
        &block.path,
        image,
        block.object_anchor,
        align,
        origin_x,
        origin_y,
        width,
        true,
    );
    let mut info: Option<(Rect, f32, bool)> = None;
    for item in &out.items[items_before..] {
        match item {
            Item::Image { rect, radius, .. } => info = Some((*rect, *radius, true)),
            Item::A11yImage { rect, .. } if info.is_none() => {
                info = Some((*rect, 8.0 * mc::z(ctx), false));
            }
            _ => {}
        }
    }
    if let Some((rect, radius, zoomable)) = info {
        let link = block
            .object_anchor
            .zip(mc::linked_url(image))
            .map(|(offset, url)| MediaLink {
                pos: DocPos {
                    block: out.id,
                    path: block.path.clone(),
                    offset,
                },
                index: 0,
                name: image.alt.clone(),
                url: url.to_owned(),
            });
        let mut spec = MediaSpec::new(MediaKind::Image, rect, rect, radius);
        spec.zoomable = zoomable;
        spec.link = link;
        if let Some(source) = &block.edit_source {
            spec = spec.source(source.clone(), true, block.path.clone(), 0, origin_x, width);
        }
        mc::register_media(ctx, out, spec);
    }
    media_h
}

/// 编辑显示态块分派（`editing=true`）：公式 / Mermaid / 图片默认折叠源码（媒体在上）；
/// 展开态在媒体下方追加统一源码卡；`Definition` 按原文位置显示可编辑源码框。
/// 其余块族返回 `None`，统一走阅读态唯一排版路径。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_editing_block(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    env: BlockEnv,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> Option<f32> {
    let path = &block.path;
    Some(match &block.family {
        LayoutFamily::CodeBlock { lang, source }
            if lang
                .as_deref()
                .is_some_and(|language| language.eq_ignore_ascii_case("mermaid")) =>
        {
            layout_mermaid_editing(ctx, out, path, source, origin_x, origin_y, width)
        }
        LayoutFamily::CodeBlock { .. } => return None,
        LayoutFamily::MathBlock { tex } => {
            layout_math_editing(ctx, out, path, tex, origin_x, origin_y, width, env)
        }
        LayoutFamily::Diagram {
            kind: crate::semantic::DiagramKind::Mermaid,
            source,
        } => layout_mermaid_editing(ctx, out, path, source, origin_x, origin_y, width),
        LayoutFamily::ImageBlock(image) => layout_image_editing(
            ctx,
            out,
            block,
            image,
            origin_x,
            origin_y,
            width,
            block.align.unwrap_or(env.align),
        ),
        LayoutFamily::Definition { raw } => {
            layout_editable_source(ctx, out, path, raw, origin_x, origin_y, width)
        }
        _ => return None,
    })
}
