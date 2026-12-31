//! 块内 Item 到 DrawOp/HitRegion/A11yNode 的逐项发射（自 build.rs 外移守 600 行
//! 门禁与 505 行主函数上限；审计 33.8）：几何类按视口剔除，命中类按交互余量声明。

use std::rc::Rc;

use crate::ports::Localizer;
use crate::scene::SceneAsset;
use crate::scene::{
    A11yNode, A11yRole, ActionKind, BorderSpec, CircleOp, Color, Corners, DiagramOp, DrawOp,
    HitPayload, HitRegion, IconOp, ImageOp, MathOp, PathCommand, Point, Rect, RectOp, Scene,
    TextOp, VectorOp,
};
use crate::semantic::image::AssetId;
use crate::typeset::types::{BlockUiState, Item, UiState};

pub(crate) fn abs_rect(rect: Rect, top: f32) -> Rect {
    Rect::new(rect.x, top + rect.y, rect.width, rect.height)
}

pub(crate) fn rect_culled(y: f32, height: f32, viewport: (f32, f32)) -> bool {
    y + height < viewport.0 || y > viewport.1
}
fn image_asset(content: &crate::media::image::ImageContent) -> SceneAsset {
    match content {
        crate::media::image::ImageContent::Bitmap(raster) => SceneAsset::Raster(raster.clone()),
        crate::media::image::ImageContent::Gif(animation) => SceneAsset::Gif(animation.clone()),
    }
}
fn push_asset(assets: &mut Vec<SceneAsset>, asset: SceneAsset) -> AssetId {
    let id = AssetId(assets.len() as u64);
    assets.push(asset);
    id
}
pub(super) fn action_label_key(
    kind: ActionKind,
    state: &BlockUiState,
    display_expanded: bool,
) -> &'static str {
    match kind {
        ActionKind::CodeWrap => {
            if state.code_unwrapped {
                "preview-code-scroll"
            } else {
                "preview-code-wrap"
            }
        }
        ActionKind::CodeFold => {
            if state.code_collapsed {
                "preview-code-unfold"
            } else {
                "preview-code-fold"
            }
        }
        ActionKind::CodeZoom => "preview-code-zoom",
        ActionKind::CodeCopy => {
            if state.copied {
                "preview-code-copied"
            } else {
                "preview-code-copy"
            }
        }
        ActionKind::CodeLanguage => "richtext-code-language-action",
        ActionKind::TableCopy => {
            if state.copied {
                "preview-table-copied"
            } else {
                "preview-table-copy"
            }
        }
        ActionKind::FrontmatterToggle => {
            if state.frontmatter_open {
                "richtext-frontmatter-fold"
            } else {
                "richtext-frontmatter-expand"
            }
        }
        ActionKind::CalloutFold => {
            if state.callout_toggled {
                "richtext-callout-fold"
            } else {
                "richtext-callout-expand"
            }
        }
        ActionKind::CalloutEdit => "richtext-callout-edit",
        ActionKind::MediaSourceToggle => {
            if display_expanded {
                "richtext-media-source-close"
            } else {
                "richtext-media-source-open"
            }
        }
        ActionKind::MediaSourceClose => "richtext-media-source-close",
        ActionKind::MediaSourceCopy => {
            if state.copied {
                "richtext-media-source-copied"
            } else {
                "richtext-media-source-copy"
            }
        }
        ActionKind::MediaZoom => "richtext-media-zoom",
    }
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_items(
    scene: &mut Scene,
    items: &[Item],
    block_id: crate::document::BlockId,
    top: f32,
    viewport: (f32, f32),
    paint_visible: bool,
    hit_visible: bool,
    ui: &UiState,
    localizer: &dyn Localizer,
    display_expanded: bool,
) {
    for item in items {
        match item {
            Item::Fill { .. } | Item::FillCorners { .. } | Item::Border { .. } => {
                emit_rect_items(scene, item, top, paint_visible, viewport)
            }
            Item::Text { .. } => emit_text_item(scene, item, top, paint_visible, viewport),
            Item::Math { .. } | Item::Mermaid { .. } => {
                emit_vector_items(scene, item, top, paint_visible, hit_visible, viewport)
            }
            Item::Image { .. } => emit_image_item(scene, item, top, hit_visible, viewport),
            Item::Checkbox { .. } => emit_checkbox_item(scene, item, top, paint_visible, viewport),
            Item::Link { .. } => super::build_hits::emit_hit_items(scene, item, top, hit_visible),
            Item::Icon { .. } | Item::NativeIcon { .. } | Item::Ring { .. } => {
                emit_paint_misc(scene, item, top, paint_visible, viewport)
            }
            Item::Task { .. }
            | Item::Label { .. }
            | Item::A11yImage { .. }
            | Item::Action { .. } => super::build_hits::emit_hit_a11y_items(
                scene,
                item,
                block_id,
                top,
                hit_visible,
                ui,
                localizer,
                display_expanded,
            ),
        }
    }
}

fn emit_rect_items(
    scene: &mut Scene,
    item: &Item,
    top: f32,
    paint_visible: bool,
    viewport: (f32, f32),
) {
    match item {
        Item::Fill {
            rect,
            color,
            radius,
        } => {
            let y = top + rect.y;
            if !paint_visible || rect_culled(y, rect.height, viewport) {
                return;
            }
            scene.ops.push(DrawOp::Rect(RectOp {
                rect: abs_rect(*rect, top),
                fill: Some(*color),
                border: None,
                corners: Corners::all(*radius),
            }));
        }
        Item::FillCorners {
            rect,
            color,
            corners,
        } => {
            let y = top + rect.y;
            if !paint_visible || rect_culled(y, rect.height, viewport) {
                return;
            }
            scene.ops.push(DrawOp::Rect(RectOp {
                rect: abs_rect(*rect, top),
                fill: Some(*color),
                border: None,
                corners: *corners,
            }));
        }
        Item::Border {
            rect,
            color,
            width,
            radius,
            inside,
        } => {
            let y = top + rect.y;
            if !paint_visible || rect_culled(y, rect.height, viewport) {
                return;
            }
            let abs = abs_rect(*rect, top);
            let (rect, radius) = if *inside {
                let x0 = abs.x.round();
                let y0 = abs.y.round();
                let x1 = (abs.x + abs.width).round();
                let y1 = (abs.y + abs.height).round();
                let inset = *width / 2.0;
                (
                    Rect::new(
                        x0 + inset,
                        y0 + inset,
                        (x1 - x0 - *width).max(0.0),
                        (y1 - y0 - *width).max(0.0),
                    ),
                    (*radius - inset).max(0.0),
                )
            } else {
                (abs, *radius)
            };
            scene.ops.push(DrawOp::Rect(RectOp {
                rect,
                fill: None,
                border: Some(BorderSpec {
                    color: *color,
                    width: *width,
                    round: false,
                }),
                corners: Corners::all(radius),
            }));
        }
        _ => {}
    }
}

fn emit_text_item(
    scene: &mut Scene,
    item: &Item,
    top: f32,
    paint_visible: bool,
    viewport: (f32, f32),
) {
    let Item::Text {
        x,
        baseline_y,
        text,
        font,
        color,
    } = item
    else {
        return;
    };
    if !paint_visible {
        return;
    }
    let baseline = top + *baseline_y;
    // 余量 24/48px 为固定值（审计 27·20）：按当前字号规格无症状；
    // 字号上限放宽时须随字号缩放，否则成难排查的裁切 bug。
    if baseline + 24.0 < viewport.0 || baseline - 48.0 > viewport.1 {
        return;
    }
    scene.ops.push(DrawOp::Text(TextOp {
        rect: Rect::new(*x, baseline, 0.0, 0.0),
        baseline,
        text: text.clone(),
        font: *font,
        color: *color,
        align: super::Align::Left,
    }));
}

fn emit_vector_items(
    scene: &mut Scene,
    item: &Item,
    top: f32,
    paint_visible: bool,
    hit_visible: bool,
    viewport: (f32, f32),
) {
    match item {
        Item::Math {
            vector,
            x,
            baseline_y,
            rect,
            label,
            anchor,
        } => {
            let baseline = top + *baseline_y;
            if paint_visible && !(baseline + 24.0 < viewport.0 || baseline - 64.0 > viewport.1) {
                let asset = push_asset(&mut scene.assets, SceneAsset::Vector(Rc::clone(vector)));
                scene.ops.push(DrawOp::Math(MathOp {
                    asset,
                    x: *x,
                    baseline,
                    rect: abs_rect(*rect, top),
                }));
            }
            if hit_visible {
                let abs = abs_rect(*rect, top);
                scene.a11y.push(A11yNode {
                    role: A11yRole::Image,
                    name: label.clone(),
                    rect: abs,
                    children: Vec::new(),
                });
                if let Some(pos) = anchor {
                    // a11y 不挂到命中区：阅读覆盖层据此仍按非交互节点声明图片角色。
                    scene.hits.push(HitRegion {
                        rect: abs,
                        payload: HitPayload::InlineObject { pos: pos.clone() },
                        a11y: None,
                    });
                }
            }
        }
        Item::Mermaid {
            vector,
            x,
            y,
            label,
        } => {
            let (layout_w, layout_h) = (vector.width, vector.height);
            let top_y = top + *y;
            let bottom_y = top_y + layout_h;
            if paint_visible && !(bottom_y < viewport.0 || top_y > viewport.1) {
                let asset = push_asset(&mut scene.assets, SceneAsset::Vector(Rc::clone(vector)));
                scene.ops.push(DrawOp::Diagram(DiagramOp {
                    asset,
                    rect: Rect::new(*x, top_y, layout_w, layout_h),
                }));
            }
            if hit_visible {
                scene.a11y.push(A11yNode {
                    role: A11yRole::Image,
                    name: label.clone(),
                    rect: Rect::new(*x, top_y, layout_w, layout_h),
                    children: Vec::new(),
                });
            }
        }
        _ => {}
    }
}

fn emit_image_item(
    scene: &mut Scene,
    item: &Item,
    top: f32,
    hit_visible: bool,
    viewport: (f32, f32),
) {
    let Item::Image {
        content,
        rect,
        radius,
        alt,
        source,
        anchor,
        url,
        raw_alt,
        title,
        link,
    } = item
    else {
        return;
    };
    if !hit_visible {
        return;
    }
    let asset = push_asset(&mut scene.assets, image_asset(content));

    let abs = abs_rect(*rect, top);
    // rect 级视口剔除（审计 27·9）：高图片流块只要一角在余量内，
    // 视口外的图不再逐帧入队 DrawOp（cpui absolute 元素）；
    // a11y/命中保留，与 Math/Mermaid 口径一致。
    if !rect_culled(abs.y, abs.height, viewport) {
        scene.ops.push(DrawOp::Image(ImageOp {
            rect: abs,
            asset,
            radius: *radius,
        }));
    }
    let a11y = scene.a11y.len();
    scene.a11y.push(A11yNode {
        role: A11yRole::Image,
        name: alt.clone(),
        rect: abs,
        children: Vec::new(),
    });
    scene.hits.push(HitRegion {
        rect: abs,
        payload: HitPayload::ImageLightbox {
            asset,
            alt: alt.clone(),
            source: source.clone(),
            anchor: anchor.clone(),
            url: url.clone(),
            raw_alt: raw_alt.clone(),
            title: title.clone(),
            link: link.clone(),
        },
        a11y: Some(a11y),
    });
}

fn emit_checkbox_item(
    scene: &mut Scene,
    item: &Item,
    top: f32,
    paint_visible: bool,
    viewport: (f32, f32),
) {
    let Item::Checkbox {
        rect,
        checked,
        radius,
        stroke,
        tick,
        checked_fill,
        border,
    } = item
    else {
        return;
    };
    let y = top + rect.y;
    if !paint_visible || rect_culled(y, rect.height, viewport) {
        return;
    }
    let abs = abs_rect(*rect, top);
    if *checked {
        scene.ops.push(DrawOp::Rect(RectOp {
            rect: abs,
            fill: Some(*checked_fill),
            border: None,
            corners: Corners::all(*radius),
        }));
        let commands = vec![
            PathCommand::MoveTo(Point::new(
                abs.x + abs.width * 0.26,
                abs.y + abs.height * 0.52,
            )),
            PathCommand::LineTo(Point::new(
                abs.x + abs.width * 0.43,
                abs.y + abs.height * 0.68,
            )),
            PathCommand::LineTo(Point::new(
                abs.x + abs.width * 0.74,
                abs.y + abs.height * 0.34,
            )),
        ];
        scene.ops.push(DrawOp::Vector(VectorOp {
            bounds: abs,
            commands,
            fill: None,
            stroke: Some(BorderSpec {
                color: Color::rgb(1.0, 1.0, 1.0),
                width: *tick,
                round: true,
            }),
        }));
    } else {
        let inset = *stroke / 2.0;
        scene.ops.push(DrawOp::Rect(RectOp {
            rect: Rect::new(
                abs.x + inset,
                abs.y + inset,
                (abs.width - *stroke).max(0.0),
                (abs.height - *stroke).max(0.0),
            ),
            fill: None,
            border: Some(BorderSpec {
                color: *border,
                width: *stroke,
                round: true,
            }),
            corners: Corners::all((*radius - inset).max(0.0)),
        }));
    }
}

fn emit_paint_misc(
    scene: &mut Scene,
    item: &Item,
    top: f32,
    paint_visible: bool,
    viewport: (f32, f32),
) {
    match item {
        Item::Icon { name, rect, color } => {
            let y = top + rect.y;
            if !paint_visible || rect_culled(y, rect.height, viewport) {
                return;
            }
            scene.ops.push(DrawOp::Icon(IconOp {
                rect: abs_rect(*rect, top),
                name: *name,
                color: *color,
                native: false,
            }));
        }
        Item::NativeIcon { name, rect, color } => {
            let y = top + rect.y;
            if !paint_visible || rect_culled(y, rect.height, viewport) {
                return;
            }
            scene.ops.push(DrawOp::Icon(IconOp {
                rect: abs_rect(*rect, top),
                name: *name,
                color: *color,
                native: true,
            }));
        }
        Item::Ring {
            center,
            radius,
            width,
            color,
        } => {
            if !paint_visible {
                return;
            }
            let y = top + center.1;
            if y + radius < viewport.0 || y - radius > viewport.1 {
                return;
            }
            scene.ops.push(DrawOp::Circle(CircleOp {
                center: Point::new(center.0, y),
                radius: *radius,
                width: *width,
                color: *color,
            }));
        }
        _ => {}
    }
}
