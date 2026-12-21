//! 编辑场景绘制项/表格网格转换（Phase-12 M4b）：块内 `Item` → 内容坐标 `DrawOp`。

use crate::scene::{
    BorderSpec, Color, Corners, DiagramOp, DrawOp, IconOp, ImageOp, MathOp, PathCommand, Point,
    Rect, RectOp, Scene, TextOp, VectorOp,
};
use crate::typeset::text::TextEngineExt;
use crate::typeset::types::Item;

use super::EditEnv;
use super::scene::{clip_x, media_asset};

pub(super) fn push_table_grid(
    ops: &mut Vec<DrawOp>,
    table: &super::boxes::TableBox,
    env: &EditEnv<'_>,
    col_x: f32,
) {
    let colors = env.colors();
    if table.cols == 0 || table.row_heights.is_empty() {
        return;
    }
    let x = col_x + table.x;
    let y = table.y;
    let total_h = table.total_height();
    let offset = table.offset_x;
    let view_left = x;
    let view_right = x + table.viewport_w;
    let content_left = x - offset;
    let content_right = content_left + table.total;
    let clip_left = content_left.max(view_left);
    let clip_right = content_right.min(view_right);
    if clip_right <= clip_left {
        return;
    }
    let radius = table.radius;
    let left_seen = content_left >= view_left - 0.5;
    let right_seen = content_right <= view_right + 0.5;
    let header_corners = Corners {
        top_left: if left_seen { radius } else { 0.0 },
        top_right: if right_seen { radius } else { 0.0 },
        bottom_right: 0.0,
        bottom_left: 0.0,
    };
    ops.push(DrawOp::Rect(RectOp {
        rect: Rect::new(clip_left, y, clip_right - clip_left, table.row_heights[0]),
        fill: Some(colors.table_header),
        border: None,
        corners: header_corners,
    }));
    let mut widths_sum = 0.0f32;
    for col in 0..table.cols.saturating_sub(1) {
        widths_sum += table.widths.get(col).copied().unwrap_or(0.0);
        let dx = content_left + widths_sum + col as f32 * table.border;
        let left = dx.max(view_left);
        let right = (dx + table.border).min(view_right);
        if right > left {
            ops.push(DrawOp::Rect(RectOp {
                rect: Rect::new(left, y, right - left, total_h),
                fill: Some(colors.table_line),
                border: None,
                corners: Corners::default(),
            }));
        }
    }
    for row in 0..table.row_heights.len().saturating_sub(1) {
        let dy = table.row_tops[row] + table.row_heights[row];
        ops.push(DrawOp::Rect(RectOp {
            rect: Rect::new(clip_left, dy, clip_right - clip_left, table.border),
            fill: Some(colors.table_line),
            border: None,
            corners: Corners::default(),
        }));
    }
    if !table.scrollable {
        ops.push(DrawOp::Rect(RectOp {
            rect: Rect::new(x, y, table.total, total_h),
            fill: None,
            border: Some(BorderSpec {
                color: colors.table_line,
                width: table.border,
                round: false,
            }),
            corners: Corners::all(radius),
        }));
    } else {
        ops.push(DrawOp::Rect(RectOp {
            rect: Rect::new(clip_left, y, clip_right - clip_left, table.border),
            fill: Some(colors.table_line),
            border: None,
            corners: Corners::default(),
        }));
        ops.push(DrawOp::Rect(RectOp {
            rect: Rect::new(
                clip_left,
                y + total_h - table.border,
                clip_right - clip_left,
                table.border,
            ),
            fill: Some(colors.table_line),
            border: None,
            corners: Corners::default(),
        }));
    }
}

pub(super) fn push_item(
    scene: &mut Scene,
    env: &EditEnv<'_>,
    item: &Item,
    dx: f32,
    dy: f32,
    clip: Option<(f32, f32)>,
) {
    let colors = env.colors();
    match item {
        Item::Fill {
            rect,
            color,
            radius,
        } => {
            let rect = Rect::new(rect.x + dx, rect.y + dy, rect.width, rect.height);
            if let Some(rect) = clip_x(rect, clip) {
                scene.ops.push(DrawOp::Rect(RectOp {
                    rect,
                    fill: Some(*color),
                    border: None,
                    corners: Corners::all(*radius),
                }));
            }
        }
        Item::FillCorners {
            rect,
            color,
            corners,
        } => {
            let rect = Rect::new(rect.x + dx, rect.y + dy, rect.width, rect.height);
            if let Some(rect) = clip_x(rect, clip) {
                scene.ops.push(DrawOp::Rect(RectOp {
                    rect,
                    fill: Some(*color),
                    border: None,
                    corners: *corners,
                }));
            }
        }
        Item::Border {
            rect,
            color,
            width,
            radius,
            inside,
        } => {
            let rect = Rect::new(rect.x + dx, rect.y + dy, rect.width, rect.height);
            if let Some(rect) = clip_x(rect, clip) {
                let _ = inside;
                scene.ops.push(DrawOp::Rect(RectOp {
                    rect,
                    fill: None,
                    border: Some(BorderSpec {
                        color: *color,
                        width: *width,
                        round: false,
                    }),
                    corners: Corners::all(*radius),
                }));
            }
        }
        Item::Text {
            x,
            baseline_y,
            text,
            font,
            color,
        } => push_text(
            scene,
            env,
            text,
            *font,
            *color,
            x + dx,
            baseline_y + dy,
            clip,
        ),
        Item::Icon { name, rect, color } => {
            let rect = Rect::new(rect.x + dx, rect.y + dy, rect.width, rect.height);
            if let Some(rect) = clip_x(rect, clip) {
                scene.ops.push(DrawOp::Icon(IconOp {
                    rect,
                    name: *name,
                    color: *color,
                    native: false,
                }));
            }
        }
        Item::Ring {
            center,
            radius,
            width,
            color,
        } => {
            let cx = center.0 + dx;
            if clip.is_some_and(|(l, r)| cx < l || cx > r) {
                return;
            }
            scene.ops.push(DrawOp::Circle(crate::scene::CircleOp {
                center: Point::new(cx, center.1 + dy),
                radius: *radius,
                width: *width,
                color: *color,
            }));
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
            let abs = Rect::new(rect.x + dx, rect.y + dy, rect.width, rect.height);
            let Some(abs) = clip_x(abs, clip) else {
                return;
            };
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
                        color: Color::rgba(1.0, 1.0, 1.0, 1.0),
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
            let _ = colors;
        }
        Item::Image {
            content,
            rect,
            radius,
            ..
        } => {
            let rect = Rect::new(rect.x + dx, rect.y + dy, rect.width, rect.height);
            let Some(rect) = clip_x(rect, clip) else {
                return;
            };
            let asset = media_asset(&mut scene.assets, content);
            scene.ops.push(DrawOp::Image(ImageOp {
                rect,
                asset,
                radius: *radius,
                clip: None,
            }));
        }
        Item::Math {
            math,
            x,
            baseline_y,
            rect,
            ..
        } => {
            let asset = media_asset(&mut scene.assets, &math.handle);
            let x = *x + dx;
            let baseline = *baseline_y + dy;
            let rect = Rect::new(rect.x + dx, rect.y + dy, rect.width, rect.height);
            scene.ops.push(DrawOp::Math(MathOp {
                asset,
                x,
                baseline,
                rect,
            }));
        }
        Item::Mermaid { layout, x, y, .. } => {
            let asset = media_asset(&mut scene.assets, &layout.handle);
            let rect = Rect::new(x + dx, y + dy, layout.width, layout.height);
            scene.ops.push(DrawOp::Diagram(DiagramOp { asset, rect }));
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn push_text(
    scene: &mut Scene,
    env: &EditEnv<'_>,
    text: &str,
    font: crate::scene::FontSpec,
    color: Color,
    x: f32,
    baseline: f32,
    clip: Option<(f32, f32)>,
) {
    if text.is_empty() {
        return;
    }
    if let Some((cl, cr)) = clip {
        let width = env.engine.width(font, text);
        if x >= cr || x + width <= cl {
            return;
        }
        if x >= cl && x + width <= cr {
            push_text_op(scene, text, font, color, x, baseline);
            return;
        }
        let mut cursor = x;
        let mut chunk = String::new();
        let mut start = x;
        for (rel, ch) in text.char_indices() {
            let piece = &text[rel..rel + ch.len_utf8()];
            let w = env.engine.width(font, piece);
            if cursor >= cl && cursor + w <= cr + 0.01 {
                if chunk.is_empty() {
                    start = cursor;
                }
                chunk.push(ch);
            }
            cursor += w;
            if cursor >= cr + 0.01 {
                break;
            }
        }
        if !chunk.is_empty() {
            push_text_op(scene, &chunk, font, color, start, baseline);
        }
        return;
    }
    push_text_op(scene, text, font, color, x, baseline);
}

fn push_text_op(
    scene: &mut Scene,
    text: &str,
    font: crate::scene::FontSpec,
    color: Color,
    x: f32,
    baseline: f32,
) {
    scene.ops.push(DrawOp::Text(TextOp {
        rect: Rect::new(x, baseline, 0.0, 0.0),
        baseline,
        text: text.to_owned(),
        font,
        color,
        align: crate::scene::Align::Left,
    }));
}
