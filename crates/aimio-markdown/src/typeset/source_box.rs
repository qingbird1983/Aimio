//! 源码框卡片与媒体槽（源码显示由 `SourceDisplay.expanded` 决定，不再依赖编辑布尔）。
//! 公式/图片排版同时登记统一 `MediaSlot`，供源码/放大按钮与命中消费。

use crate::document::{DocPos, PlacePath};
use crate::scene::Rect;
use crate::semantic::image::ImageNode;
use crate::semantic::source::{LayoutBlock, LayoutFamily, LayoutGroup};
use crate::typeset::layout::{BlockEnv, BuiltBlock, Ctx};
use crate::typeset::media_card as mc;
use crate::typeset::media_card::MediaSpec;
use crate::typeset::types::{Item, MediaKind, MediaLink, SourceCardMap};

/// 统一块级源码展开层：共享 `SourceDisplay.expanded` 指向当前顶层块时，
/// 在其下追加唯一一张与源码页同源（同文本/同行号）的可编辑块源码卡。
/// 媒体/HTML/Mermaid/公式/图片/表格等全部顶层块共用此路径，不再渲染专门源码卡。
pub(super) fn layout_block_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    group: &LayoutGroup,
    height: f32,
) -> f32 {
    let ui = ctx.ui.of(out.id);
    // 动画帧按 `BlockUiState.source_fold` 过渡；无需动画的调用按共享 `SourceDisplay` 直接开合。
    let open = match ui.source_fold {
        Some(progress) => progress.min(1000),
        None if ctx.display.is_expanded(out.id) => 1000,
        None => 0,
    };
    if open == 0 {
        return height;
    }
    let family = group.blocks.first().map(|block| &block.family);
    if matches!(family, Some(LayoutFamily::RawFallback { .. })) {
        return height;
    }
    let Some(source) = ctx.source.get(group.source.clone()) else {
        return height;
    };
    if source.is_empty() {
        return height;
    }
    let ratio = open as f32 / 1000.0;
    let card_y = height + mc::source_gap(ctx) * ratio;
    let language = match family {
        Some(LayoutFamily::Frontmatter { .. }) => crate::render::highlight::resolve_fence("yaml"),
        Some(LayoutFamily::MathBlock { .. }) => crate::render::highlight::resolve_fence("latex"),
        Some(LayoutFamily::Diagram { .. }) => crate::render::highlight::resolve_fence("mermaid"),
        _ if group.from_html => crate::render::highlight::resolve_fence("html"),
        _ => crate::render::highlight::resolve_fence("markdown"),
    };
    let first_line = Some(super::source_card::line_number_at(
        ctx.source,
        group.source.start,
    ));
    let text_base = out.text.len() + usize::from(!out.text.is_empty());
    let visible = mc::layout_source_card(
        ctx,
        out,
        &PlacePath::Text,
        source,
        language,
        0,
        0.0,
        card_y,
        ctx.width,
        &ui,
        first_line,
        open,
    );
    if visible > 0.0 {
        if open >= 1000 {
            let text_end = text_base + source.len();
            if out.text.len() >= text_end && &out.text[text_base..text_end] == source {
                out.source_card = Some(SourceCardMap {
                    text_range: text_base..text_end,
                    source_range: group.source.clone(),
                });
            }
        }
        card_y + visible
    } else {
        height
    }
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
