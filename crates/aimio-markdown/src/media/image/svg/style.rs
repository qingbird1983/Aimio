//! 样式模型与属性解析：表现属性 → CSS（class/id，按优先级与源顺序）→ 内联 style。

use std::collections::HashMap;

use crate::scene::Color;

use super::SvgError;
use super::css;
use super::geom::{Anchor, parse_color, parse_length};

#[derive(Clone)]
pub(crate) enum Paint {
    None,
    Color(Color),
    CurrentColor,
}

#[derive(Clone)]
pub(crate) struct Style {
    pub(crate) fill: Paint,
    pub(crate) stroke: Paint,
    pub(crate) stroke_width: f32,
    pub(crate) fill_opacity: f32,
    pub(crate) stroke_opacity: f32,
    pub(crate) opacity: f32,
    pub(crate) color: Color,
    pub(crate) font_size: f32,
    pub(crate) anchor: Anchor,
    pub(crate) marker_start: Option<String>,
    pub(crate) marker_mid: Option<String>,
    pub(crate) marker_end: Option<String>,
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
            marker_start: None,
            marker_mid: None,
            marker_end: None,
        }
    }
}

impl Style {
    pub(crate) fn resolved(&self, paint: &Paint, opacity: f32) -> Option<Color> {
        match paint {
            Paint::None => None,
            Paint::Color(color) => Some(color.alpha((color.a * opacity).clamp(0.0, 1.0))),
            Paint::CurrentColor => Some(self.color.alpha((self.color.a * opacity).clamp(0.0, 1.0))),
        }
    }
}

pub(crate) fn apply_attrs(
    node: &roxmltree::Node<'_, '_>,
    style: &mut Style,
    gradients: &HashMap<String, Color>,
    css_rules: &[css::CssRule],
) -> Result<(), SvgError> {
    for attribute in node.attributes() {
        let name = attribute.name();
        if matches!(name, "style" | "class" | "id") {
            continue;
        }
        apply_property(name, attribute.value().trim(), style, gradients)?;
    }
    for rule in css::matching(node, css_rules) {
        for (name, value) in &rule.declarations {
            apply_property(name, value, style, gradients)?;
        }
    }
    // 内联 style 优先于表现属性与 <style> 规则。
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
        // 无法识别的 paint 忽略（沿用继承值），不让单个怪色值导致整张 SVG 失败。
        "fill" => {
            if let Some(paint) = parse_paint(value, gradients) {
                style.fill = paint;
            }
        }
        "stroke" => {
            if let Some(paint) = parse_paint(value, gradients) {
                style.stroke = paint;
            }
        }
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
        "marker-start" => style.marker_start = parse_marker_ref(value),
        "marker-mid" => style.marker_mid = parse_marker_ref(value),
        "marker-end" => style.marker_end = parse_marker_ref(value),
        "marker" => {
            let marker = parse_marker_ref(value);
            style.marker_start = marker.clone();
            style.marker_mid = marker.clone();
            style.marker_end = marker;
        }
        _ => {}
    }
    Ok(())
}

fn parse_marker_ref(value: &str) -> Option<String> {
    let inner = value
        .trim()
        .strip_prefix("url(")
        .and_then(|rest| rest.strip_suffix(')'))?;
    let id = inner
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim_start_matches('#');
    if id.is_empty() {
        None
    } else {
        Some(id.to_owned())
    }
}

fn parse_paint(value: &str, gradients: &HashMap<String, Color>) -> Option<Paint> {
    let v = value.trim();
    if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") {
        return Some(Paint::None);
    }
    if v.eq_ignore_ascii_case("currentColor") {
        return Some(Paint::CurrentColor);
    }
    // 渐变/图案引用：找得到渐变定义就用代表色近似，找不到就当透明（不整图失败）。
    if let Some(inner) = v.strip_prefix("url(").and_then(|s| s.strip_suffix(')')) {
        let id = inner
            .trim()
            .trim_matches(|c| c == '"' || c == '\'')
            .trim_start_matches('#');
        return Some(
            gradients
                .get(id)
                .map_or(Paint::None, |color| Paint::Color(*color)),
        );
    }
    parse_color(v).map(|color| {
        if color.a <= 0.0 {
            Paint::None
        } else {
            Paint::Color(color)
        }
    })
}

/// 读取内联 `style` 中某个属性（供渐变/标记等定义节点复用）。
pub(crate) fn style_property(node: &roxmltree::Node<'_, '_>, key: &str) -> Option<String> {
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
