//! 渐变近似：`linearGradient` / `radialGradient` 取首个 stop 作为代表色。
//!
//! 当前绘制项只支持纯色填充/描边；渐变按首个 stop（含 stop-opacity）近似为纯色，
//! 支持 `href`/`xlink:href` 继承另一渐变的 stop，`gradientUnits` 等属性忽略。

use std::collections::HashMap;

use crate::scene::Color;

use super::geom::parse_color;
use super::style::style_property;

type RawGradient = (Option<Color>, Option<String>);

pub(crate) fn collect_gradients(doc: &roxmltree::Document<'_>) -> HashMap<String, Color> {
    let mut raw: HashMap<String, RawGradient> = HashMap::new();
    for node in doc.descendants() {
        if !node.is_element()
            || !matches!(node.tag_name().name(), "linearGradient" | "radialGradient")
        {
            continue;
        }
        let Some(id) = node.attribute("id") else {
            continue;
        };
        let href = node
            .attribute("href")
            .or_else(|| node.attribute(("http://www.w3.org/1999/xlink", "href")))
            .and_then(|value| value.trim().strip_prefix('#'))
            .map(str::to_owned);
        raw.insert(id.to_owned(), (first_stop_color(&node), href));
    }
    let mut resolved = HashMap::new();
    for id in raw.keys() {
        let mut current = id.as_str();
        for _ in 0..8 {
            let Some((color, href)) = raw.get(current) else {
                break;
            };
            if let Some(color) = color {
                resolved.insert(id.clone(), *color);
                break;
            }
            let Some(next) = href.as_deref() else {
                break;
            };
            current = next;
        }
    }
    resolved
}

fn first_stop_color(node: &roxmltree::Node<'_, '_>) -> Option<Color> {
    let stop = node
        .descendants()
        .find(|child| child.is_element() && child.tag_name().name() == "stop")?;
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
    Some(color.alpha((color.a * opacity).clamp(0.0, 1.0)))
}
