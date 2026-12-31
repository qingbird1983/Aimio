//! 源码框卡片与媒体槽（源码显示由 `SourceDisplay.expanded` 决定，不再依赖编辑布尔）。
//! 公式/图片排版同时登记统一 `MediaSlot`，供源码/放大按钮与命中消费。

use crate::document::{DocPos, PlacePath};
use crate::scene::{Align, FontSpec as Font, Rect};
use crate::semantic::image::ImageNode;
use crate::semantic::source::LayoutBlock;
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
        Font::source(spec.size),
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

/// 可定位模型文本的源码卡片（frontmatter 等共享源码显示）。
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

/// 公式块：公式排版 + 登记媒体槽（源码由行内公式浮层编辑；槽保留 `source_path` 定位）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_math_media(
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
        let mut spec = MediaSpec::new(
            MediaKind::Math,
            rect,
            Rect::new(origin_x, origin_y, width, media_h),
            radius,
        );
        spec.source_path = Some(path.clone());
        mc::register_media(ctx, out, spec);
    }
    media_h
}

/// 图片块：与阅读态同排图片 + alt 题注 + 统一媒体槽（链接/源码元数据两态一致）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_image_media(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    image: &ImageNode,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let items_before = out.items.len();
    let media_h = super::images::layout_image_block(
        ctx,
        out,
        &block.path,
        image,
        block.object_anchor,
        block.align.unwrap_or(env.align),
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
    if let Some((rect, radius, zoomable)) = info
        && !ctx.style.still
    {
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
