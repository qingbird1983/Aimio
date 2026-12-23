//! L4 场景生成：`LaidDoc + 视口 + UiState + Localizer → Scene`（零 UI/零 cpui）。
//!
//! 块外观统一映射为 `DrawOp`、交互区映射为 `HitRegion`、无障碍映射为 `A11yNode`；
//! 媒体项只以 `AssetId` 引用 `Scene.assets` 中的类型化核心资产，由适配器绘制。
use std::rc::Rc;

use crate::ports::Localizer;
use crate::scene::SceneAsset;
use crate::scene::{
    A11yNode, A11yRole, ActionKind, BorderSpec, CircleOp, Color, Corners, DiagramOp, DrawOp,
    HitPayload, HitRegion, IconOp, ImageOp, LinkUnderline, MathOp, PathCommand, Point, Rect,
    RectOp, Scene, ScrollAxis, TextOp, VectorOp,
};
use crate::semantic::image::{AssetId, MediaRequest};
use crate::typeset::types::{BlockUiState, Item, LaidDoc, UiState};
fn merge_media_requests(requests: &mut Vec<MediaRequest>, incoming: &[MediaRequest]) {
    for request in incoming {
        if let Some(existing) = requests
            .iter_mut()
            .find(|pending| pending.source == request.source && pending.origin == request.origin)
        {
            existing.target_px_width = match (existing.target_px_width, request.target_px_width) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (Some(a), None) => Some(a),
                (None, b) => b,
            };
            continue;
        }
        requests.push(request.clone());
    }
}
/// 覆盖层交互区/无障碍节点的视口外余量（与旧阅读覆盖层 240px 预声明口径一致）。
pub const VIEWPORT_OVERSCAN: f32 = 240.0;

fn abs_rect(rect: Rect, top: f32) -> Rect {
    Rect::new(rect.x, top + rect.y, rect.width, rect.height)
}

fn rect_culled(y: f32, height: f32, viewport: (f32, f32)) -> bool {
    y + height < viewport.0 || y > viewport.1
}
fn image_asset(content: &crate::media::image::ImageContent) -> SceneAsset {
    match content {
        crate::media::image::ImageContent::Bitmap(raster) => SceneAsset::Raster(raster.clone()),
        crate::media::image::ImageContent::Gif(animation) => SceneAsset::Gif(animation.clone()),
        crate::media::image::ImageContent::Svg(doc) => SceneAsset::Svg(doc.clone()),
    }
}
fn push_asset(assets: &mut Vec<SceneAsset>, asset: SceneAsset) -> AssetId {
    let id = AssetId(assets.len() as u64);
    assets.push(asset);
    id
}
fn action_label_key(kind: ActionKind, state: &BlockUiState) -> &'static str {
    match kind {
        ActionKind::CodeWrap => {
            if state.code_unwrapped {
                "preview-code-wrap"
            } else {
                "preview-code-scroll"
            }
        }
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
        ActionKind::CalloutEdit => "richtext-callout-edit",
    }
}

/// 生成唯一面向 UI 的场景。
///
/// `viewport` 为内容坐标纵向可视范围 `(top, bottom)`；`ops` 按旧绘制口径裁剪，
/// `hits`/`a11y` 按交互余量（`VIEWPORT_OVERSCAN`）覆盖视口附近块。
pub fn build(
    laid: &LaidDoc,
    viewport: (f32, f32),
    ui: &UiState,
    localizer: &dyn Localizer,
) -> Scene {
    let mut scene = Scene {
        ops: Vec::new(),
        hits: Vec::new(),
        a11y: Vec::new(),
        media_requests: Vec::new(),
        assets: Vec::new(),
    };
    let hit_vp = (
        viewport.0 - VIEWPORT_OVERSCAN,
        viewport.1 + VIEWPORT_OVERSCAN,
    );
    for (index, block) in laid.blocks.iter().enumerate() {
        let Some(&top) = laid.tops.get(index) else {
            continue;
        };
        let block_bottom = top + block.height;
        let hit_visible = block_bottom >= hit_vp.0 && top <= hit_vp.1;
        let paint_visible = block_bottom >= viewport.0 && top <= viewport.1;

        // 本块未就绪/失败媒体需求（可见块转发到场景，由适配器决定加载/下载）。
        if hit_visible {
            merge_media_requests(&mut scene.media_requests, &block.media_requests);
        }

        // 行内文本叶无障碍节点（旧覆盖层按可见块声明 Label/aria_value）。
        if hit_visible {
            for leaf in &block.leaves {
                if leaf.rect.width <= 0.5 || leaf.rect.height <= 0.5 {
                    continue;
                }
                scene.a11y.push(A11yNode {
                    role: A11yRole::Label,
                    name: leaf.text.clone(),
                    rect: abs_rect(leaf.rect, top),
                    children: Vec::new(),
                });
            }
        }

        for item in &block.items {
            match item {
                Item::Fill {
                    rect,
                    color,
                    radius,
                } => {
                    let y = top + rect.y;
                    if !paint_visible || rect_culled(y, rect.height, viewport) {
                        continue;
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
                        continue;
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
                        continue;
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
                Item::Text {
                    x,
                    baseline_y,
                    text,
                    font,
                    color,
                } => {
                    if !paint_visible {
                        continue;
                    }
                    let baseline = top + *baseline_y;
                    // 余量 24/48px 为固定值（审计 27·20）：按当前字号规格无症状；
                    // 字号上限放宽时须随字号缩放，否则成难排查的裁切 bug。
                    if baseline + 24.0 < viewport.0 || baseline - 48.0 > viewport.1 {
                        continue;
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
                Item::Math {
                    vector,
                    x,
                    baseline_y,
                    rect,
                    label,
                    anchor,
                } => {
                    let baseline = top + *baseline_y;
                    if paint_visible
                        && !(baseline + 24.0 < viewport.0 || baseline - 64.0 > viewport.1)
                    {
                        let asset =
                            push_asset(&mut scene.assets, SceneAsset::Vector(Rc::clone(vector)));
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
                        let asset =
                            push_asset(&mut scene.assets, SceneAsset::Vector(Rc::clone(vector)));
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
                Item::Image {
                    content,
                    rect,
                    radius,
                    alt,
                    source,
                    anchor,
                } => {
                    if !hit_visible {
                        continue;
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
                        },
                        a11y: Some(a11y),
                    });
                }
                Item::Checkbox {
                    rect,
                    checked,
                    radius,
                    stroke,
                    tick,
                    checked_fill,
                    border,
                } => {
                    let y = top + rect.y;
                    if !paint_visible || rect_culled(y, rect.height, viewport) {
                        continue;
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
                Item::Link {
                    rect,
                    url,
                    label,
                    underline_y,
                    thickness,
                    color,
                } => {
                    if !hit_visible {
                        continue;
                    }
                    let abs = abs_rect(*rect, top);
                    let a11y = scene.a11y.len();
                    scene.a11y.push(A11yNode {
                        role: A11yRole::Link,
                        name: label.clone(),
                        rect: abs,
                        children: Vec::new(),
                    });
                    scene.hits.push(HitRegion {
                        rect: abs,
                        payload: HitPayload::Link {
                            url: url.clone(),
                            title: None,
                            underline: Some(LinkUnderline {
                                offset_y: *underline_y,
                                thickness: *thickness,
                                color: *color,
                            }),
                        },
                        a11y: Some(a11y),
                    });
                }
                Item::Task {
                    rect,
                    checked,
                    block,
                    start,
                    label,
                } => {
                    if !hit_visible {
                        continue;
                    }
                    let Some(start) = *start else {
                        continue;
                    };
                    let abs = abs_rect(*rect, top);
                    let a11y = scene.a11y.len();
                    scene.a11y.push(A11yNode {
                        role: A11yRole::Checkbox,
                        name: localizer.text_with("preview-task-toggle", label),
                        rect: abs,
                        children: Vec::new(),
                    });
                    scene.hits.push(HitRegion {
                        rect: abs,
                        payload: HitPayload::Task {
                            scope: *block,
                            checked: *checked,
                            start: Some(start),
                        },
                        a11y: Some(a11y),
                    });
                }
                Item::Icon { name, rect, color } => {
                    let y = top + rect.y;
                    if !paint_visible || rect_culled(y, rect.height, viewport) {
                        continue;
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
                        continue;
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
                        continue;
                    }
                    let y = top + center.1;
                    if y + radius < viewport.0 || y - radius > viewport.1 {
                        continue;
                    }
                    scene.ops.push(DrawOp::Circle(CircleOp {
                        center: Point::new(center.0, y),
                        radius: *radius,
                        width: *width,
                        color: *color,
                    }));
                }
                Item::Label { rect, text } => {
                    if !hit_visible {
                        continue;
                    }
                    scene.a11y.push(A11yNode {
                        role: A11yRole::Label,
                        name: text.clone(),
                        rect: abs_rect(*rect, top),
                        children: Vec::new(),
                    });
                }
                Item::A11yImage {
                    rect,
                    label,
                    anchor,
                } => {
                    if !hit_visible {
                        continue;
                    }
                    let abs = abs_rect(*rect, top);
                    scene.a11y.push(A11yNode {
                        role: A11yRole::Image,
                        name: label.clone(),
                        rect: abs,
                        children: Vec::new(),
                    });
                    if let Some(pos) = anchor {
                        scene.hits.push(HitRegion {
                            rect: abs,
                            payload: HitPayload::InlineObject { pos: pos.clone() },
                            a11y: None,
                        });
                    }
                }
                Item::Action {
                    kind,
                    rect,
                    payload,
                } => {
                    if !hit_visible {
                        continue;
                    }
                    let state = ui.of(block.id);
                    let name = localizer.text(action_label_key(*kind, &state));
                    let abs = abs_rect(*rect, top);
                    let a11y = scene.a11y.len();
                    scene.a11y.push(A11yNode {
                        role: A11yRole::Button,
                        name,
                        rect: abs,
                        children: Vec::new(),
                    });
                    scene.hits.push(HitRegion {
                        rect: abs,
                        payload: HitPayload::Action {
                            kind: *kind,
                            scope: block.id,
                            payload: payload.clone(),
                        },
                        a11y: Some(a11y),
                    });
                }
            }
        }

        if hit_visible {
            for region in &block.scrolls {
                scene.hits.push(HitRegion {
                    rect: abs_rect(region.rect, top),
                    payload: HitPayload::ScrollRegion {
                        axis: ScrollAxis::Horizontal,
                        scope: block.id,
                        content_w: region.content_w,
                    },
                    a11y: None,
                });
            }
        }
    }
    scene
}
