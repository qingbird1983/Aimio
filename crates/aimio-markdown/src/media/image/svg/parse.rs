//! SVG 解析主流程（XML → 绘制项）：元素白名单、样式继承、变换与输出项。

use std::collections::HashMap;

use crate::scene::Color;
use roxmltree::{Document, Node, NodeId};

use super::css::{self, CssRule};
use super::geom::{
    Mat, parse_length, parse_numbers, parse_numbers_bounded, parse_path, rounded_rect_points,
};
use super::gradient::collect_gradients;
use super::marker::{MarkerDef, collect_markers};
use super::style::{Style, apply_attrs};
use super::transform::transform_of;
use super::{SvgDoc, SvgError, SvgItem};

const MAX_SVG_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const MAX_ELEMENTS: usize = 5000;
const MAX_POINTS: usize = 200_000;
const MAX_SVG_DEPTH: usize = 64;
const MAX_DIMENSION: f32 = 10_000.0;

/// 解析 SVG 字节为可绘制文档（限制见模块头）。
pub fn parse(bytes: &[u8]) -> Result<SvgDoc, SvgError> {
    if bytes.len() > MAX_SVG_BYTES {
        return Err(SvgError::Invalid("file too large".into()));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| SvgError::Invalid("not utf-8".into()))?
        .trim_start_matches('\u{feff}');
    let doc = Document::parse(text).map_err(|error| SvgError::Invalid(error.to_string()))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return Err(SvgError::Invalid("root is not <svg>".into()));
    }
    let (view_w, view_h, vb) = viewport(&root)?;
    let gradients = collect_gradients(&doc);
    let css_rules = css::collect(&doc);
    let mut root_style = Style::default();
    apply_attrs(&root, &mut root_style, &gradients, &css_rules)?;
    let root_mat = transform_of(&root)?.unwrap_or(Mat::IDENTITY);
    let child_mat = if let Some((min_x, min_y, _, _)) = vb {
        Mat {
            e: -min_x,
            f: -min_y,
            ..root_mat
        }
    } else {
        root_mat
    };
    let mut parser = Parser {
        doc: &doc,
        items: Vec::new(),
        points: 0,
        elements: 0,
        gradients,
        css: css_rules,
        markers: collect_markers(&doc),
        defs: collect_defs(&doc),
        base_style: root_style.clone(),
        use_stack: Vec::new(),
        marker_depth: 0,
    };
    for child in root.children().filter(|node| node.is_element()) {
        parser.walk(child, &root_style, child_mat, 1)?;
    }
    Ok(SvgDoc {
        width: view_w,
        height: view_h,
        items: parser.items,
    })
}

type ViewBox = (f32, f32, f32, f32);

fn viewport(root: &Node<'_, '_>) -> Result<(f32, f32, Option<ViewBox>), SvgError> {
    let mut vb = None;
    if let Some(raw) = root.attribute("viewBox") {
        let nums = parse_numbers(raw)?;
        if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
            let values = (nums[0], nums[1], nums[2], nums[3]);
            check_dim(values.2, values.3)?;
            vb = Some(values);
        } else {
            return Err(SvgError::Invalid("bad viewBox".into()));
        }
    }
    let width = root.attribute("width").and_then(parse_length);
    let height = root.attribute("height").and_then(parse_length);
    let (w, h) = match vb {
        Some((_, _, vw, vh)) => (width.unwrap_or(vw), height.unwrap_or(vh)),
        None => (width.unwrap_or(300.0), height.unwrap_or(150.0)),
    };
    check_dim(w, h)?;
    Ok((w, h, vb))
}

fn check_dim(w: f32, h: f32) -> Result<(), SvgError> {
    if w.is_finite()
        && h.is_finite()
        && w > 0.0
        && h > 0.0
        && w <= MAX_DIMENSION
        && h <= MAX_DIMENSION
    {
        Ok(())
    } else {
        Err(SvgError::Invalid("bad size".into()))
    }
}

fn collect_defs(doc: &Document<'_>) -> HashMap<String, NodeId> {
    let mut defs = HashMap::new();
    for node in doc.descendants() {
        if node.is_element()
            && let Some(id) = node.attribute("id")
        {
            defs.entry(id.to_owned()).or_insert_with(|| node.id());
        }
    }
    defs
}

fn parse_view_box(raw: &str) -> Option<ViewBox> {
    let nums = parse_numbers(raw).ok()?;
    (nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0)
        .then_some((nums[0], nums[1], nums[2], nums[3]))
}

pub(crate) struct Parser<'a, 'input> {
    pub(crate) doc: &'a Document<'input>,
    items: Vec<SvgItem>,
    points: usize,
    elements: usize,
    /// 渐变 id → 代表色(取首个 stop;按纯色/半透明色近似)。
    pub(crate) gradients: HashMap<String, Color>,
    pub(crate) css: Vec<CssRule>,
    pub(crate) markers: HashMap<String, MarkerDef>,
    pub(crate) defs: HashMap<String, NodeId>,
    pub(crate) base_style: Style,
    use_stack: Vec<String>,
    pub(crate) marker_depth: u8,
}

impl Parser<'_, '_> {
    fn charge(&mut self, points: usize) -> Result<(), SvgError> {
        self.points += points;
        if self.points > MAX_POINTS {
            return Err(SvgError::Unsupported("path complexity".into()));
        }
        Ok(())
    }

    pub(crate) fn walk(
        &mut self,
        node: Node<'_, '_>,
        parent: &Style,
        parent_mat: Mat,
        depth: usize,
    ) -> Result<(), SvgError> {
        self.elements += 1;
        if self.elements > MAX_ELEMENTS {
            return Err(SvgError::Unsupported("too many elements".into()));
        }
        if depth > MAX_SVG_DEPTH {
            return Err(SvgError::Unsupported("nesting depth".into()));
        }
        let tag = node.tag_name().name();
        match tag {
            // 忽略且安全：元数据、脚本/CSS（不执行）、定义资源（按需引用）。
            "title" | "desc" | "metadata" | "style" | "script" | "defs" | "linearGradient"
            | "radialGradient" | "stop" | "clipPath" | "mask" | "pattern" | "symbol" | "marker"
            | "filter" => return Ok(()),
            // 嵌入位图(如 shields 徽章的 logo)不加载，忽略后其余矢量/文字照常绘制；
            // 引用/外部内容仍回退占位。
            "image" => return Ok(()),
            "foreignObject" => return Err(SvgError::Unsupported(format!("<{tag}>"))),
            _ => {}
        }
        let mut style = parent.clone();
        apply_attrs(&node, &mut style, &self.gradients, &self.css)?;
        let local = transform_of(&node)?.unwrap_or(Mat::IDENTITY);
        let mat = parent_mat.mul(local);
        match tag {
            "svg" | "g" | "a" => {
                for child in node.children().filter(|child| child.is_element()) {
                    self.walk(child, &style, mat, depth + 1)?;
                }
            }
            "use" => self.walk_use(&node, &style, mat, depth + 1)?,
            "rect" => {
                let x = attr_len(&node, "x").unwrap_or(0.0);
                let y = attr_len(&node, "y").unwrap_or(0.0);
                let w = attr_len(&node, "width").unwrap_or(0.0);
                let h = attr_len(&node, "height").unwrap_or(0.0);
                if w > 0.0 && h > 0.0 {
                    let rx_attr = attr_len(&node, "rx");
                    let ry_attr = attr_len(&node, "ry");
                    let rx = rx_attr.or(ry_attr).unwrap_or(0.0);
                    let ry = ry_attr.or(rx_attr).unwrap_or(0.0);
                    let points = rounded_rect_points(x, y, w, h, rx, ry);
                    self.emit(&[points], true, &style, mat)?;
                }
            }
            "circle" | "ellipse" => {
                let cx = attr_len(&node, "cx").unwrap_or(0.0);
                let cy = attr_len(&node, "cy").unwrap_or(0.0);
                let (rx, ry) = if tag == "circle" {
                    let r = attr_len(&node, "r").unwrap_or(0.0);
                    (r, r)
                } else {
                    (
                        attr_len(&node, "rx").unwrap_or(0.0),
                        attr_len(&node, "ry").unwrap_or(0.0),
                    )
                };
                if rx > 0.0 && ry > 0.0 {
                    let mut points = Vec::with_capacity(32);
                    for i in 0..32 {
                        let angle = std::f32::consts::TAU * i as f32 / 32.0;
                        points.push((cx + rx * angle.cos(), cy + ry * angle.sin()));
                    }
                    self.emit(&[points], true, &style, mat)?;
                }
            }
            "line" => {
                let x1 = attr_len(&node, "x1").unwrap_or(0.0);
                let y1 = attr_len(&node, "y1").unwrap_or(0.0);
                let x2 = attr_len(&node, "x2").unwrap_or(0.0);
                let y2 = attr_len(&node, "y2").unwrap_or(0.0);
                self.stroke_only(&[vec![(x1, y1), (x2, y2)]], false, &style, mat)?;
            }
            "polyline" | "polygon" => {
                let raw = node.attribute("points").unwrap_or("");
                let nums = parse_numbers_bounded(raw, MAX_POINTS.saturating_sub(self.points) * 2)?;
                if nums.len() >= 4 {
                    let points: Vec<(f32, f32)> = nums
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|pair| (pair[0], pair[1]))
                        .collect();
                    self.emit(&[points], tag == "polygon", &style, mat)?;
                }
            }
            "path" => {
                let raw = node.attribute("d").unwrap_or("");
                let remaining = MAX_POINTS.saturating_sub(self.points);
                let subpaths = parse_path(raw, remaining)?;
                if !subpaths.is_empty() {
                    self.emit(&subpaths, false, &style, mat)?;
                }
            }
            "text" => self.text(&node, &style, mat)?,
            other => return Err(SvgError::Unsupported(format!("<{other}>"))),
        }
        Ok(())
    }

    fn walk_use(
        &mut self,
        node: &Node<'_, '_>,
        style: &Style,
        mat: Mat,
        depth: usize,
    ) -> Result<(), SvgError> {
        let href = node
            .attribute("href")
            .or_else(|| node.attribute(("http://www.w3.org/1999/xlink", "href")))
            .ok_or_else(|| SvgError::Unsupported("<use>".into()))?;
        let Some(id) = href.trim().strip_prefix('#') else {
            return Err(SvgError::Unsupported("<use>".into()));
        };
        if id.is_empty()
            || self.use_stack.iter().any(|active| active == id)
            || self.use_stack.len() >= 16
        {
            return Err(SvgError::Unsupported("use cycle".into()));
        }
        let Some(node_id) = self.defs.get(id).copied() else {
            return Err(SvgError::Unsupported("<use>".into()));
        };
        let doc = self.doc;
        let Some(target) = doc.get_node(node_id) else {
            return Err(SvgError::Unsupported("<use>".into()));
        };
        let x = attr_len(node, "x").unwrap_or(0.0);
        let y = attr_len(node, "y").unwrap_or(0.0);
        let use_mat = mat.mul(Mat {
            e: x,
            f: y,
            ..Mat::IDENTITY
        });
        self.use_stack.push(id.to_owned());
        let result = if target.tag_name().name() == "symbol" {
            self.walk_symbol(&target, style, use_mat, node, depth)
        } else {
            self.walk(target, style, use_mat, depth)
        };
        self.use_stack.pop();
        result
    }

    fn walk_symbol(
        &mut self,
        symbol: &Node<'_, '_>,
        use_style: &Style,
        use_mat: Mat,
        use_node: &Node<'_, '_>,
        depth: usize,
    ) -> Result<(), SvgError> {
        let mut style = use_style.clone();
        apply_attrs(symbol, &mut style, &self.gradients, &self.css)?;
        let symbol_local = transform_of(symbol)?.unwrap_or(Mat::IDENTITY);
        let mut sym_mat = use_mat.mul(symbol_local);
        let vb = symbol.attribute("viewBox").and_then(parse_view_box);
        let width = attr_len(use_node, "width")
            .or_else(|| attr_len(symbol, "width"))
            .or(vb.map(|v| v.2));
        let height = attr_len(use_node, "height")
            .or_else(|| attr_len(symbol, "height"))
            .or(vb.map(|v| v.3));
        if let (Some((vx, vy, vw, vh)), Some(w), Some(h)) = (vb, width, height)
            && w > 0.0
            && h > 0.0
        {
            let scale = (w / vw).min(h / vh);
            let fit = Mat {
                a: scale,
                b: 0.0,
                c: 0.0,
                d: scale,
                e: (w - vw * scale) / 2.0 - vx * scale,
                f: (h - vh * scale) / 2.0 - vy * scale,
            };
            sym_mat = sym_mat.mul(fit);
        }
        for child in symbol.children().filter(|child| child.is_element()) {
            self.walk(child, &style, sym_mat, depth + 1)?;
        }
        Ok(())
    }

    fn emit(
        &mut self,
        subpaths: &[Vec<(f32, f32)>],
        force_closed: bool,
        style: &Style,
        mat: Mat,
    ) -> Result<(), SvgError> {
        let count: usize = subpaths.iter().map(Vec::len).sum();
        self.charge(count)?;
        let world: Vec<Vec<(f32, f32)>> = subpaths
            .iter()
            .map(|points| points.iter().map(|&(x, y)| mat.apply(x, y)).collect())
            .collect();
        if let Some(color) = style.resolved(&style.fill, style.fill_opacity * style.opacity)
            && world.iter().any(|points| points.len() >= 2)
        {
            self.items.push(SvgItem::Fill {
                subpaths: world.clone(),
                color,
            });
        }
        let stroke_subpaths: Vec<(Vec<(f32, f32)>, bool)> = world
            .iter()
            .filter(|points| points.len() >= 2)
            .map(|points| (points.clone(), force_closed))
            .collect();
        self.push_stroke(stroke_subpaths, style, mat)?;
        self.draw_markers(&world, force_closed, style, mat)?;
        Ok(())
    }

    fn stroke_only(
        &mut self,
        subpaths: &[Vec<(f32, f32)>],
        closed: bool,
        style: &Style,
        mat: Mat,
    ) -> Result<(), SvgError> {
        let count: usize = subpaths.iter().map(Vec::len).sum();
        self.charge(count)?;
        let world: Vec<Vec<(f32, f32)>> = subpaths
            .iter()
            .map(|points| points.iter().map(|&(x, y)| mat.apply(x, y)).collect())
            .collect();
        let stroke_subpaths: Vec<(Vec<(f32, f32)>, bool)> = world
            .iter()
            .map(|points| (points.clone(), closed))
            .collect();
        self.push_stroke(stroke_subpaths, style, mat)?;
        self.draw_markers(&world, closed, style, mat)?;
        Ok(())
    }

    fn push_stroke(
        &mut self,
        subpaths: Vec<(Vec<(f32, f32)>, bool)>,
        style: &Style,
        mat: Mat,
    ) -> Result<(), SvgError> {
        if let Some(color) = style.resolved(&style.stroke, style.stroke_opacity * style.opacity) {
            let width = (style.stroke_width * mat.scale_factor()).max(0.2);
            if !subpaths.is_empty() {
                self.items.push(SvgItem::Stroke {
                    subpaths,
                    width,
                    color,
                });
            }
        }
        Ok(())
    }

    fn text(&mut self, node: &Node<'_, '_>, style: &Style, mat: Mat) -> Result<(), SvgError> {
        let raw: String = node
            .descendants()
            .filter(|node| node.is_text())
            .filter_map(|node| node.text())
            .collect();
        let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return Ok(());
        }
        let x = attr_len(node, "x").unwrap_or(0.0);
        let y = attr_len(node, "y").unwrap_or(0.0);
        let (tx, ty) = mat.apply(x, y);
        let Some(color) = style.resolved(&style.fill, style.fill_opacity * style.opacity) else {
            return Ok(());
        };
        self.items.push(SvgItem::Text {
            x: tx,
            y: ty,
            size: style.font_size * mat.scale_factor(),
            text,
            color,
            anchor: style.anchor,
        });
        Ok(())
    }
}

fn attr_len(node: &Node<'_, '_>, name: &str) -> Option<f32> {
    node.attribute(name).and_then(parse_length)
}
