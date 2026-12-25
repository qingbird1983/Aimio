//! 编辑显示态源码框与预览（Phase-12 M4a/M4d；Phase-22 折叠源码与媒体悬停 chrome）：
//! 公式 / Mermaid / 独占图片默认只显示渲染结果；需要时在媒体下方展开统一源码卡。

use crate::document::{DocPos, PlacePath};
use crate::scene::{Align, FontSpec as Font, IconName, Rect};
use crate::semantic::image::ImageNode;
use crate::semantic::source::{LayoutBlock, LayoutFamily};
use crate::typeset::inline_flat::synthetic_text;
use crate::typeset::layout::{BlockEnv, BuiltBlock, Ctx, append_inline_at};
use crate::typeset::media_card as mc;
use crate::typeset::types::{ActionKind, Item};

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

/// 编辑态公式块：公式渲染（折叠态）＋ 下方统一源码卡（展开态）；悬停外框 + 源码图标。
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
    let index = mc::media_index(out);
    let media_h = super::blocks::layout_math(ctx, out, path, tex, origin_x, origin_y, width, env);
    let Some(rect) = added_media_rect(out, items_before) else {
        // 公式渲染失败：沿用错误 + 源码回退卡（不折叠）。
        return media_h;
    };
    let ui = ctx.ui.of(out.id);
    let reveal = ui.source_reveal;
    let hovered = ui.hover_media == Some(index);
    let active = hovered || reveal > 0;
    if active {
        mc::push_focus_ring(ctx, out, rect, 8.0 * mc::z(ctx));
        let z = mc::z(ctx);
        let btn = Rect::new(
            origin_x + width - 8.0 * z - mc::BTN,
            origin_y + 8.0 * z,
            mc::BTN,
            mc::BTN,
        );
        let icon = source_toggle_icon(reveal);
        mc::push_icon_button(
            ctx,
            out,
            &ui,
            btn,
            ActionKind::MediaSourceToggle,
            icon,
            String::new(),
            reveal == 0 || reveal >= 1000,
        );
    }
    if reveal > 0 {
        let gap = mc::source_gap(ctx);
        let vis = mc::layout_source_card(
            ctx,
            out,
            path,
            tex,
            origin_x,
            origin_y + media_h + gap,
            width,
            reveal,
            true,
            &ui,
        );
        return media_h + gap + vis;
    }
    media_h
}

fn source_toggle_icon(reveal: u16) -> IconName {
    if reveal == 0 {
        IconName::AngleBrackets
    } else {
        IconName::Close
    }
}

/// 编辑态 Mermaid：图表渲染（折叠态）＋ 下方统一源码卡（展开态）；悬停焦点环 + 放大 / 源码钮。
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
    let index = mc::media_index(out);
    let media_h = super::blocks::layout_mermaid(ctx, out, path, source, origin_x, origin_y, width);
    let Some(rect) = added_media_rect(out, items_before) else {
        // 解析失败：错误行 + 源码回退卡（不折叠、无 chrome）。
        return media_h;
    };
    let ui = ctx.ui.of(out.id);
    let reveal = ui.source_reveal;
    let hovered = ui.hover_media == Some(index);
    if hovered || reveal > 0 {
        let z = mc::z(ctx);
        mc::push_focus_ring(ctx, out, rect, 8.0 * z);
        let rects = mc::right_button_rects(rect, 2, 8.0 * z);
        let interactive = reveal == 0 || reveal >= 1000;
        mc::push_icon_button(
            ctx,
            out,
            &ui,
            rects[0],
            ActionKind::MediaZoom,
            IconName::Expand,
            String::new(),
            interactive,
        );
        mc::push_icon_button(
            ctx,
            out,
            &ui,
            rects[1],
            ActionKind::MediaSourceToggle,
            source_toggle_icon(reveal),
            String::new(),
            interactive,
        );
    }
    if reveal > 0 {
        let gap = mc::source_gap(ctx);
        let vis = mc::layout_source_card(
            ctx,
            out,
            path,
            source,
            origin_x,
            origin_y + media_h + gap,
            width,
            reveal,
            true,
            &ui,
        );
        return media_h + gap + vis;
    }
    media_h
}

/// 编辑态图片块（独占图片 / 链接单图段落）：图片渲染 + 悬停焦点环 / 放大 / 源码 / 链接钮。
#[allow(clippy::too_many_arguments)]
fn layout_image_editing(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    image: &ImageNode,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let items_before = out.items.len();
    let index = mc::media_index(out);
    let align = block.align.unwrap_or(Align::Center);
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
    );
    let mut media_rect: Option<(Rect, f32)> = None;
    let mut zoomable = false;
    for item in &out.items[items_before..] {
        match item {
            Item::Image { rect, radius, .. } => {
                media_rect = Some((*rect, *radius));
                zoomable = true;
            }
            Item::A11yImage { rect, .. } if media_rect.is_none() => {
                media_rect = Some((*rect, 8.0 * mc::z(ctx)));
            }
            _ => {}
        }
    }
    let ui = ctx.ui.of(out.id);
    let has_source = block.edit_source.is_some();
    let reveal = if has_source { ui.source_reveal } else { 0 };
    let hovered = ui.hover_media == Some(index);
    let link_url = mc::network_url(image).map(str::to_owned);
    let anchor = block.object_anchor.map(|offset| DocPos {
        block: out.id,
        path: block.path.clone(),
        offset,
    });
    if let Some((rect, radius)) = media_rect {
        let z = mc::z(ctx);
        let show = hovered || reveal > 0;
        if show {
            mc::push_focus_ring(ctx, out, rect, radius);
            let interactive = reveal == 0 || reveal >= 1000;
            let mut buttons: Vec<(ActionKind, IconName, bool)> = Vec::new();
            if zoomable {
                buttons.push((ActionKind::MediaZoom, IconName::Expand, interactive));
            }
            if has_source {
                buttons.push((
                    ActionKind::MediaSourceToggle,
                    source_toggle_icon(reveal),
                    interactive,
                ));
            }
            let show_link = link_url.is_some() && anchor.is_some();
            if show_link {
                buttons.push((ActionKind::MediaLinkEdit, IconName::Link, interactive));
            }
            let rects = mc::right_button_rects(rect, buttons.len(), 8.0 * z);
            for (slot, (kind, icon, interactive)) in buttons.into_iter().enumerate() {
                let b = rects[slot];
                if kind == ActionKind::MediaLinkEdit {
                    mc::paint_icon_button(ctx, out, &ui, b, kind, icon, false);
                    if interactive
                        && let (Some(pos), Some(url)) = (anchor.clone(), link_url.clone())
                    {
                        out.items.push(Item::ImageLinkAction {
                            rect: b,
                            pos,
                            name: image.alt.clone(),
                            url,
                        });
                    }
                } else {
                    mc::push_icon_button(ctx, out, &ui, b, kind, icon, String::new(), interactive);
                }
            }
        }
    }
    if has_source && reveal > 0 {
        let gap = mc::source_gap(ctx);
        let source = block.edit_source.as_deref().unwrap_or("");
        let vis = mc::layout_source_card(
            ctx,
            out,
            &block.path,
            source,
            origin_x,
            origin_y + media_h + gap,
            width,
            reveal,
            true,
            &ui,
        );
        return media_h + gap + vis;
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
        LayoutFamily::ImageBlock(image) => {
            layout_image_editing(ctx, out, block, image, origin_x, origin_y, width)
        }
        LayoutFamily::Definition { raw } => {
            layout_editable_source(ctx, out, path, raw, origin_x, origin_y, width)
        }
        _ => return None,
    })
}
