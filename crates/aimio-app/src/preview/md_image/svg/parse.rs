//! SVG 解析主流程（XML → 绘制项）：元素白名单、样式继承、变换与输出项。

use std::collections::HashMap;

use cpui::Color;

use super::geom::{
    Anchor, Mat, parse_color, parse_length, parse_numbers, parse_path, transform_of,
};
use super::{SvgDoc, SvgError, SvgItem};

const MAX_SVG_BYTES: usize = 4 * 1024 * 1024;
pub(super) const MAX_ELEMENTS: usize = 5000;
const MAX_POINTS: usize = 200_000;
const MAX_DIMENSION: f32 = 10_000.0;

#[derive(Clone)]
enum Paint {
    None,
    Color(Color),
    CurrentColor,
}

#[derive(Clone)]
struct Style {
    fill: Paint,
    stroke: Paint,
    stroke_width: f32,
    fill_opacity: f32,
    stroke_opacity: f32,
    opacity: f32,
    color: Color,
    font_size: f32,
    anchor: Anchor,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            fill: Paint::Color(Color::hex(0x000000)),
            stroke: Paint::None,
            stroke_width: 1.0,
            fill_opacity: 1.0,
            stroke_opacity: 1.0,
            opacity: 1.0,
            color: Color::hex(0x000000),
            font_size: 16.0,
            anchor: Anchor::Start,
        }
    }
}

impl Style {
    fn resolved(&self, paint: &Paint, opacity: f32) -> Option<Color> {
        match paint {
            Paint::None => None,
            Paint::Color(color) => Some(color.alpha((color.a * opacity).clamp(0.0, 1.0))),
            Paint::CurrentColor => Some(self.color.alpha((self.color.a * opacity).clamp(0.0, 1.0))),
        }
    }
}

/// 解析 SVG 字节为可绘制文档（限制见模块头）。
pub(crate) fn parse(bytes: &[u8]) -> Result<SvgDoc, SvgError> {
    if bytes.len() > MAX_SVG_BYTES {
        return Err(SvgError::Invalid("file too large".into()));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| SvgError::Invalid("not utf-8".into()))?
        .trim_start_matches('\u{feff}');
    let doc =
        roxmltree::Document::parse(text).map_err(|error| SvgError::Invalid(error.to_string()))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return Err(SvgError::Invalid("root is not <svg>".into()));
    }
    let (view_w, view_h, vb) = viewport(&root)?;
    let mut parser = Parser {
        items: Vec::new(),
        points: 0,
        elements: 0,
        gradients: collect_gradients(&doc),
    };
    let mut root_style = Style::default();
    apply_attrs(&root, &mut root_style, &parser.gradients)?;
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
    for child in root.children().filter(|node| node.is_element()) {
        parser.walk(child, &root_style, child_mat)?;
    }
    Ok(SvgDoc {
        width: view_w,
        height: view_h,
        items: parser.items,
    })
}

type ViewBox = (f32, f32, f32, f32);

fn viewport(root: &roxmltree::Node<'_, '_>) -> Result<(f32, f32, Option<ViewBox>), SvgError> {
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

struct Parser {
    items: Vec<SvgItem>,
    points: usize,
    elements: usize,
    /// 渐变 id → 代表色(取首个 stop;常见徽章 SVG 的叠加渐变近似为纯色/半透明色)。
    gradients: HashMap<String, Color>,
}

/// 收集 `<linearGradient>` / `<radialGradient>` 的首个 stop 颜色作为近似色。
fn collect_gradients(doc: &roxmltree::Document<'_>) -> HashMap<String, Color> {
    let mut map = HashMap::new();
    for node in doc.descendants() {
        if !node.is_element()
            || !matches!(node.tag_name().name(), "linearGradient" | "radialGradient")
        {
            continue;
        }
        let Some(id) = node.attribute("id") else {
            continue;
        };
        let stop = node
            .descendants()
            .find(|child| child.is_element() && child.tag_name().name() == "stop");
        let Some(stop) = stop else { continue };
        let color_raw = stop
            .attribute("stop-color")
            .map(str::to_owned)
            .or_else(|| style_property(&stop, "stop-color"));
        let color = color_raw
            .as_deref()
            .and_then(parse_color)
            .unwrap_or(Color::hex(0x000000));
        let opacity = stop
            .attribute("stop-opacity")
            .map(str::to_owned)
            .or_else(|| style_property(&stop, "stop-opacity"))
            .and_then(|value| value.trim().parse::<f32>().ok())
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);
        map.insert(
            id.to_owned(),
            color.alpha((color.a * opacity).clamp(0.0, 1.0)),
        );
    }
    map
}

fn style_property(node: &roxmltree::Node<'_, '_>, key: &str) -> Option<String> {
    let style = node.attribute("style")?;
    for declaration in style.split(';') {
        let Some((name, value)) = declaration.split_once(':') else {
            continue;
        };
        if name.trim() == key {
            return Some(value.trim().to_owned());
        }
    }
    None
}

impl Parser {
    fn charge(&mut self, points: usize) -> Result<(), SvgError> {
        self.points += points;
        if self.points > MAX_POINTS {
            return Err(SvgError::Unsupported("path complexity".into()));
        }
        Ok(())
    }

    fn walk(
        &mut self,
        node: roxmltree::Node<'_, '_>,
        parent: &Style,
        parent_mat: Mat,
    ) -> Result<(), SvgError> {
        self.elements += 1;
        if self.elements > MAX_ELEMENTS {
            return Err(SvgError::Unsupported("too many elements".into()));
        }
        let tag = node.tag_name().name();
        match tag {
            // 忽略且安全：元数据、脚本/CSS（不执行）、定义资源（不引用）。
            "title" | "desc" | "metadata" | "style" | "script" | "defs" | "linearGradient"
            | "radialGradient" | "stop" | "clipPath" | "mask" | "pattern" | "symbol" | "marker"
            | "filter" => return Ok(()),
            // 嵌入位图(如 shields 徽章的 logo)不加载，忽略后其余矢量/文字照常绘制；
            // 引用/外部内容仍回退占位。
            "image" => return Ok(()),
            "use" | "foreignObject" => {
                return Err(SvgError::Unsupported(format!("<{tag}>")));
            }
            _ => {}
        }
        let mut style = parent.clone();
        apply_attrs(&node, &mut style, &self.gradients)?;
        let local = transform_of(&node)?.unwrap_or(Mat::IDENTITY);
        let mat = parent_mat.mul(local);
        match tag {
            "svg" | "g" | "a" => {
                for child in node.children().filter(|child| child.is_element()) {
                    self.walk(child, &style, mat)?;
                }
            }
            "rect" => {
                let x = attr_len(&node, "x").unwrap_or(0.0);
                let y = attr_len(&node, "y").unwrap_or(0.0);
                let w = attr_len(&node, "width").unwrap_or(0.0);
                let h = attr_len(&node, "height").unwrap_or(0.0);
                if w > 0.0 && h > 0.0 {
                    let points = vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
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
                let nums = parse_numbers(raw)?;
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
                let subpaths = parse_path(raw)?;
                if !subpaths.is_empty() {
                    self.emit(&subpaths, false, &style, mat)?;
                }
            }
            "text" => self.text(&node, &style, mat)?,
            other => return Err(SvgError::Unsupported(format!("<{other}>"))),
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
        if let Some(color) = style.resolved(&style.fill, style.fill_opacity * style.opacity) {
            let world: Vec<Vec<(f32, f32)>> = subpaths
                .iter()
                .map(|points| points.iter().map(|&(x, y)| mat.apply(x, y)).collect())
                .collect();
            if world.iter().any(|points| points.len() >= 2) {
                self.items.push(SvgItem::Fill {
                    subpaths: world,
                    color,
                });
            }
        }
        let stroke_subpaths: Vec<(Vec<(f32, f32)>, bool)> = subpaths
            .iter()
            .filter(|points| points.len() >= 2)
            .map(|points| {
                (
                    points.iter().map(|&(x, y)| mat.apply(x, y)).collect(),
                    force_closed,
                )
            })
            .collect();
        self.push_stroke(stroke_subpaths, style, mat)?;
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
        let stroke_subpaths: Vec<(Vec<(f32, f32)>, bool)> = subpaths
            .iter()
            .map(|points| {
                (
                    points.iter().map(|&(x, y)| mat.apply(x, y)).collect(),
                    closed,
                )
            })
            .collect();
        self.push_stroke(stroke_subpaths, style, mat)?;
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

    fn text(
        &mut self,
        node: &roxmltree::Node<'_, '_>,
        style: &Style,
        mat: Mat,
    ) -> Result<(), SvgError> {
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

fn attr_len(node: &roxmltree::Node<'_, '_>, name: &str) -> Option<f32> {
    node.attribute(name).and_then(parse_length)
}

fn apply_attrs(
    node: &roxmltree::Node<'_, '_>,
    style: &mut Style,
    gradients: &HashMap<String, Color>,
) -> Result<(), SvgError> {
    for attribute in node.attributes() {
        let name = attribute.name();
        if name == "style" {
            continue;
        }
        apply_property(name, attribute.value().trim(), style, gradients)?;
    }
    // 内联 style 优先于表现属性（CSS 规则）。
    if let Some(inline) = node.attribute("style") {
        for declaration in inline.split(';') {
            let Some((key, value)) = declaration.split_once(':') else {
                continue;
            };
            apply_property(key.trim(), value.trim(), style, gradients)?;
        }
    }
    Ok(())
}

fn apply_property(
    name: &str,
    value: &str,
    style: &mut Style,
    gradients: &HashMap<String, Color>,
) -> Result<(), SvgError> {
    match name {
        "fill" => style.fill = parse_paint(value, gradients)?,
        "stroke" => style.stroke = parse_paint(value, gradients)?,
        "stroke-width" => {
            if let Some(width) = parse_length(value) {
                style.stroke_width = width.max(0.0);
            }
        }
        "fill-opacity" => {
            if let Ok(opacity) = value.parse::<f32>() {
                style.fill_opacity = opacity.clamp(0.0, 1.0);
            }
        }
        "stroke-opacity" => {
            if let Ok(opacity) = value.parse::<f32>() {
                style.stroke_opacity = opacity.clamp(0.0, 1.0);
            }
        }
        "opacity" => {
            if let Ok(opacity) = value.parse::<f32>() {
                style.opacity *= opacity.clamp(0.0, 1.0);
            }
        }
        "color" => {
            if let Some(color) = parse_color(value) {
                style.color = color;
            }
        }
        "font-size" => {
            if let Some(size) = parse_length(value) {
                style.font_size = size.max(1.0);
            }
        }
        "text-anchor" => {
            style.anchor = match value {
                "middle" => Anchor::Middle,
                "end" => Anchor::End,
                _ => Anchor::Start,
            };
        }
        _ => {}
    }
    Ok(())
}

fn parse_paint(value: &str, gradients: &HashMap<String, Color>) -> Result<Paint, SvgError> {
    let v = value.trim();
    if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") {
        return Ok(Paint::None);
    }
    if v.eq_ignore_ascii_case("currentColor") {
        return Ok(Paint::CurrentColor);
    }
    // 渐变/图案引用：找得到渐变定义就用代表色近似，找不到就当透明（不整图失败）。
    if let Some(inner) = v.strip_prefix("url(").and_then(|s| s.strip_suffix(')')) {
        let id = inner
            .trim()
            .trim_matches(|c| c == '"' || c == '\'')
            .trim_start_matches('#');
        return Ok(gradients
            .get(id)
            .map_or(Paint::None, |color| Paint::Color(*color)));
    }
    parse_color(v)
        .map(Paint::Color)
        .ok_or_else(|| SvgError::Unsupported(format!("color {v}")))
}
