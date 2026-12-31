//! Mermaid 统一卡片（归代码块家族）：与代码块共用卡片骨架/顶栏/折叠/悬停焦点环；
//! 默认自动换行 = 按列宽缩放适配，横向滚动 = 自然宽度 + `ScrollRegion`；
//! 编辑态保留统一源码卡（媒体槽登记，按钮在顶栏）。

use std::rc::Rc;

use crate::document::PlacePath;
use crate::scene::{Align, Color, FontSpec as Font, Rect};

use super::code_card::{self, HeaderExtras};
use super::inline_flat::synthetic_text;
use super::layout::{BuiltBlock, Ctx, append_inline_at};
use super::media_card::{self, MediaSpec};
use super::types::{Item, MediaKind};

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_mermaid_card(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    fence: Option<std::ops::Range<usize>>,
) -> f32 {
    let expanded = ctx.display.is_expanded(out.id);
    let typo = &ctx.style.typo;
    let z = typo.z();
    let spec = &typo.code;
    let colors = ctx.style.colors;
    let ui = ctx.ui.of(out.id);
    let folded = ui.code_folded.min(1000);
    let collapsed = folded >= 1000;
    let open = 1.0 - folded as f32 / 1000.0;
    let header_h = spec.header_height;
    let background = if colors.is_dark {
        Color::hex(0x181818)
    } else {
        Color::hex(0xffffff)
    };
    let style = crate::render::diagram::DiagramStyle::new(colors, *typo);
    let pad = 18.0 * z;
    let wrap = !ui.code_unwrapped;
    let inner_w = (width - pad * 2.0).max(1.0);
    let available = if wrap { inner_w } else { 1_000_000.0 };
    let layout = match ctx.media.layout_mermaid(
        source,
        &style,
        available,
        background,
        ctx.engine,
        ctx.localizer,
    ) {
        Ok(layout) => layout,
        Err(message) => {
            return layout_mermaid_error(
                ctx, out, path, source, origin_x, origin_y, width, message,
            );
        }
    };
    let (canvas_w, canvas_h) = layout.canvas_size();
    let body_top = origin_y + header_h;
    let diag_y = body_top + pad;
    let body_h = pad * 2.0 + canvas_h;
    let diagram_open = folded == 0;
    let scrollable = !wrap && canvas_w > inner_w;
    let diag_x = if scrollable {
        origin_x + pad
    } else {
        origin_x + ((width - canvas_w) * 0.5).max(0.0)
    };
    let items_before = out.items.len();
    let base_h = header_h + body_h;
    let height = if collapsed {
        header_h
    } else if diagram_open {
        base_h
    } else {
        header_h + body_h * open
    };
    if diagram_open {
        out.items.push(Item::Mermaid {
            vector: Rc::new(crate::media::diagram::to_vector_asset(&layout, ctx.engine)),
            x: diag_x,
            y: diag_y,
            label: format!("mermaid: {}", super::quote::quoted_head(source)),
        });
        if scrollable {
            out.scrolls.push(super::types::ScrollRegion {
                rect: Rect::new(origin_x, body_top, width.max(1.0), body_h),
                content_w: pad + canvas_w + pad,
            });
        }
        let mut media = MediaSpec::new(
            MediaKind::Mermaid,
            Rect::new(diag_x, diag_y, canvas_w, canvas_h),
            Rect::new(origin_x, body_top, width, body_h),
            spec.radius,
        );
        media.zoomable = true;
        media = media.source(source.to_owned(), true, path.clone(), 0, origin_x, width);
        media_card::register_media(ctx, out, media);
    }
    code_card::push_background(
        ctx,
        out,
        items_before,
        origin_x,
        origin_y,
        width,
        height,
        header_h,
        spec,
        collapsed,
    );
    // 统一块级源码卡独立成框并有自己的激活态强调框；图表卡片外框保持常规灰色。
    code_card::push_border(
        out,
        origin_x,
        origin_y,
        width,
        height,
        spec,
        colors.code_border,
    );
    code_card::push_header(
        ctx,
        out,
        origin_x,
        origin_y,
        width,
        header_h,
        "Mermaid",
        Some("mermaid"),
        wrap,
        ui.copied,
        source,
        HeaderExtras {
            zoom: diagram_open,
            source: diagram_open.then_some(expanded),
        },
        fence,
    );
    code_card::set_hover_ring(ctx, out, origin_x, origin_y, width, height, spec);
    height
}

/// 解析失败：保持原「错误提示行 + 源码回退卡」路径（不生成卡片头/按钮/焦点环）。
#[allow(clippy::too_many_arguments)]
fn layout_mermaid_error(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    message: String,
) -> f32 {
    let typo = &ctx.style.typo;
    let z = typo.z();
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
    let card_h = super::blocks::layout_fallback_source(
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
