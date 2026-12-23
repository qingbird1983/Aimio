//! `<marker>` 箭头/端标：定义收集与按切线方向展开成绘制项。

use std::collections::HashMap;

use super::SvgError;
use super::geom::{Mat, parse_length, parse_numbers};
use super::parse::Parser;
use super::style::{Style, apply_attrs};

#[derive(Clone, Copy)]
enum Orient {
    Fixed(f32),
    Auto,
    AutoStartReverse,
}

#[derive(Clone, Copy)]
pub(crate) struct MarkerDef {
    width: f32,
    height: f32,
    ref_x: f32,
    ref_y: f32,
    orient: Orient,
    view_box: Option<(f32, f32, f32, f32)>,
    user_space: bool,
}

pub(crate) fn collect_markers(doc: &roxmltree::Document<'_>) -> HashMap<String, MarkerDef> {
    let mut map = HashMap::new();
    for node in doc.descendants() {
        if !node.is_element() || node.tag_name().name() != "marker" {
            continue;
        }
        let Some(id) = node.attribute("id") else {
            continue;
        };
        let view_box = node
            .attribute("viewBox")
            .and_then(|raw| parse_numbers(raw).ok())
            .and_then(|nums| {
                (nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0)
                    .then_some((nums[0], nums[1], nums[2], nums[3]))
            });
        let orient = match node.attribute("orient").map(str::trim) {
            Some("auto") => Orient::Auto,
            Some("auto-start-reverse") => Orient::AutoStartReverse,
            Some(raw) => raw
                .trim_end_matches("deg")
                .parse::<f32>()
                .map(Orient::Fixed)
                .unwrap_or(Orient::Fixed(0.0)),
            None => Orient::Fixed(0.0),
        };
        map.insert(
            id.to_owned(),
            MarkerDef {
                width: node
                    .attribute("markerWidth")
                    .and_then(parse_length)
                    .unwrap_or(3.0),
                height: node
                    .attribute("markerHeight")
                    .and_then(parse_length)
                    .unwrap_or(3.0),
                ref_x: node.attribute("refX").and_then(parse_length).unwrap_or(0.0),
                ref_y: node.attribute("refY").and_then(parse_length).unwrap_or(0.0),
                orient,
                view_box,
                user_space: node
                    .attribute("markerUnits")
                    .is_some_and(|units| units.eq_ignore_ascii_case("userSpaceOnUse")),
            },
        );
    }
    map
}

fn translate(x: f32, y: f32) -> Mat {
    Mat {
        e: x,
        f: y,
        ..Mat::IDENTITY
    }
}

impl Parser<'_, '_> {
    pub(crate) fn draw_markers(
        &mut self,
        subpaths: &[Vec<(f32, f32)>],
        closed: bool,
        style: &Style,
        mat: Mat,
    ) -> Result<(), SvgError> {
        if self.marker_depth > 0
            || (style.marker_start.is_none()
                && style.marker_mid.is_none()
                && style.marker_end.is_none())
        {
            return Ok(());
        }
        for points in subpaths {
            let n = points.len();
            if n < 2 {
                continue;
            }
            if let Some(id) = style.marker_start.clone() {
                let tangent = (points[1].0 - points[0].0, points[1].1 - points[0].1);
                self.draw_marker(&id, points[0], tangent, true, style, mat)?;
            }
            if let Some(id) = style.marker_end.clone() {
                let (at, tangent) = if closed {
                    let last = points[n - 1];
                    let tangent = (points[0].0 - last.0, points[0].1 - last.1);
                    (points[0], tangent)
                } else {
                    let last = points[n - 1];
                    let prev = points[n - 2];
                    (last, (last.0 - prev.0, last.1 - prev.1))
                };
                self.draw_marker(&id, at, tangent, false, style, mat)?;
            }
            if let Some(id) = style.marker_mid.clone() {
                let end = if closed { n } else { n - 1 };
                for i in 1..end {
                    let prev = points[i - 1];
                    let next = if closed {
                        points[(i + 1) % n]
                    } else {
                        points[i + 1]
                    };
                    let at = points[i];
                    let tangent = (next.0 - prev.0, next.1 - prev.1);
                    self.draw_marker(&id, at, tangent, false, style, mat)?;
                }
            }
        }
        Ok(())
    }

    fn draw_marker(
        &mut self,
        id: &str,
        at: (f32, f32),
        tangent: (f32, f32),
        is_start: bool,
        style: &Style,
        mat: Mat,
    ) -> Result<(), SvgError> {
        let Some(def) = self.markers.get(id).copied() else {
            return Ok(());
        };
        let Some(node_id) = self.defs.get(id).copied() else {
            return Ok(());
        };
        let doc = self.doc;
        let Some(node) = doc.get_node(node_id) else {
            return Ok(());
        };
        if def.width <= 0.0 || def.height <= 0.0 {
            return Ok(());
        }
        let unit = if def.user_space {
            mat.scale_factor()
        } else {
            mat.scale_factor() * style.stroke_width
        };
        if !unit.is_finite() || unit <= 0.0 {
            return Ok(());
        }
        let (sx, sy, ox, oy, ref_x, ref_y) = if let Some((vx, vy, vw, vh)) = def.view_box {
            let scale = (def.width / vw).min(def.height / vh);
            let ox = (def.width - vw * scale) / 2.0 - vx * scale;
            let oy = (def.height - vh * scale) / 2.0 - vy * scale;
            (
                scale,
                scale,
                ox,
                oy,
                def.ref_x * scale + ox,
                def.ref_y * scale + oy,
            )
        } else {
            (1.0, 1.0, 0.0, 0.0, def.ref_x, def.ref_y)
        };
        let tangent_angle = tangent.1.atan2(tangent.0);
        let angle = match def.orient {
            Orient::Fixed(deg) => deg.to_radians(),
            Orient::Auto => tangent_angle,
            Orient::AutoStartReverse => {
                if is_start {
                    tangent_angle + std::f32::consts::PI
                } else {
                    tangent_angle
                }
            }
        };
        let (sin, cos) = (angle.sin(), angle.cos());
        let rotate = Mat {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            ..Mat::IDENTITY
        };
        let view_map = Mat {
            a: sx,
            b: 0.0,
            c: 0.0,
            d: sy,
            e: ox,
            f: oy,
        };
        let unit_scale = Mat {
            a: unit,
            b: 0.0,
            c: 0.0,
            d: unit,
            ..Mat::IDENTITY
        };
        let marker_mat = translate(at.0, at.1)
            .mul(rotate)
            .mul(unit_scale)
            .mul(translate(-ref_x, -ref_y))
            .mul(view_map);
        let mut marker_style = self.base_style.clone();
        apply_attrs(&node, &mut marker_style, &self.gradients, &self.css)?;
        self.marker_depth += 1;
        let mut result = Ok(());
        for child in node.children().filter(|child| child.is_element()) {
            if let Err(error) = self.walk(child, &marker_style, marker_mat, 1) {
                result = Err(error);
                break;
            }
        }
        self.marker_depth -= 1;
        result
    }
}
