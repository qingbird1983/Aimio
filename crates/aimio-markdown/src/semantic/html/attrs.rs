//! HTML 属性纯解析：对齐、宽度、图片属性（迁自 app `preview/html/build.rs` 的纯逻辑）。

use super::parse::Element;
use crate::semantic::Align;
use crate::semantic::image::ImageSizing;

/// 容器的块级对齐：`<center>` 固定居中；否则看 `align` 属性或内联 `text-align`。
pub(super) fn element_align(element: &Element) -> Option<Align> {
    if element.name == "center" {
        return Some(Align::Center);
    }
    if let Some(align) = element.attr("align").and_then(parse_align) {
        return Some(align);
    }
    let style = element.attr("style")?;
    for declaration in style.split(';') {
        let Some((key, value)) = declaration.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("text-align") {
            return parse_align(value);
        }
    }
    None
}

fn parse_align(raw: &str) -> Option<Align> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "center" => Some(Align::Center),
        "right" => Some(Align::Right),
        "left" | "justify" => Some(Align::Left),
        _ => None,
    }
}

/// 行内 `style` 属性的文字颜色（`color: <value>`）→ `0xRRGGBB`。
///
/// 支持：`#rgb` / `#rrggbb`、`rgb(r, g, b)`（0~255）、CSS 基本命名色小集合；
/// 其余值（`rgba`、`hsl`、`currentColor` 等）返回 `None` 保持默认色。
pub(crate) fn style_color_from_pairs(attrs: &[(String, String)]) -> Option<u32> {
    let style = attr(attrs, "style")?;
    for declaration in style.split(';') {
        let Some((key, value)) = declaration.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("color") {
            return parse_color(value);
        }
    }
    None
}

pub(super) fn style_color(element: &Element) -> Option<u32> {
    style_color_from_pairs(&element.attrs)
}

/// 颜色值解析（`#hex` / `rgb()` / CSS 基本命名色）→ `0xRRGGBB`。
fn parse_color(raw: &str) -> Option<u32> {
    let value = raw.trim().trim_end_matches("!important").trim();
    if let Some(hex) = value.strip_prefix('#') {
        let digits = hex.chars().filter(|c| c.is_ascii_hexdigit()).count();
        if digits != hex.len() {
            return None;
        }
        return match hex.len() {
            3 => {
                let mut rgb = 0u32;
                for ch in hex.chars() {
                    let v = ch.to_digit(16)?;
                    // 半字节扩成两位（`a` → 0xaa）逐字符推进。
                    rgb = (rgb << 8) | (v << 4) | v;
                }
                Some(rgb)
            }
            6 => u32::from_str_radix(hex, 16).ok(),
            _ => None,
        };
    }
    if let Some(inner) = value
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'))
        .or_else(|| {
            value
                .strip_prefix("RGB(")
                .and_then(|rest| rest.strip_suffix(')'))
        })
    {
        let mut channels = [0u32; 3];
        for (slot, part) in inner.split(',').take(3).enumerate() {
            channels[slot] = part.trim().parse::<u32>().ok().filter(|v| *v <= 255)?;
        }
        let all = inner.split(',').count() == 3;
        return all.then(|| channels[0] << 16 | channels[1] << 8 | channels[2]);
    }
    let named = match value.to_ascii_lowercase().as_str() {
        "black" => 0x000000,
        "white" => 0xffffff,
        "red" => 0xff0000,
        "green" => 0x008000,
        "lime" => 0x00ff00,
        "blue" => 0x0000ff,
        "yellow" => 0xffff00,
        "cyan" | "aqua" => 0x00ffff,
        "magenta" | "fuchsia" => 0xff00ff,
        "orange" => 0xffa500,
        "purple" => 0x800080,
        "pink" => 0xffc0cb,
        "brown" => 0xa52a2a,
        "gray" | "grey" => 0x808080,
        "silver" => 0xc0c0c0,
        "gold" => 0xffd700,
        _ => return None,
    };
    Some(named)
}

/// 单元格显式 `width` 属性 / 内联 `style=width`（px 或百分比）。
pub(super) fn width_from_pairs(attrs: &[(String, String)]) -> Option<ImageSizing> {
    if let Some(raw) = attr(attrs, "width")
        && let Some(spec) = parse_width(raw)
    {
        return Some(spec);
    }
    let style = attr(attrs, "style")?;
    for declaration in style.split(';') {
        let Some((key, value)) = declaration.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("width")
            && let Some(spec) = parse_width(value)
        {
            return Some(spec);
        }
    }
    None
}

pub(super) fn parse_width(raw: &str) -> Option<ImageSizing> {
    let value = raw.trim().trim_end_matches("!important").trim();
    if let Some(percent) = value.strip_suffix('%').or_else(|| value.strip_suffix("％")) {
        let percent = percent.trim().parse::<f32>().ok()?;
        if !percent.is_finite() || percent <= 0.0 {
            return None;
        }
        return Some(ImageSizing::Percent((percent / 100.0).min(1.0)));
    }
    let number = value
        .strip_suffix("px")
        .or_else(|| value.strip_suffix("PX"))
        .unwrap_or(value)
        .trim();
    let px = number.parse::<f32>().ok()?;
    if !px.is_finite() || px <= 0.0 {
        return None;
    }
    Some(ImageSizing::Px(px.min(4096.0)))
}

pub(crate) fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

/// `<img>` 有效属性（`src` 缺失/空白时不是有效图片）。
pub(crate) struct ImageAttrs {
    pub(crate) src: String,
    pub(crate) alt: String,
    pub(crate) title: Option<String>,
    pub(crate) width: Option<ImageSizing>,
}

pub(crate) fn image_attrs_from_pairs(attrs: &[(String, String)]) -> Option<ImageAttrs> {
    let src = attr(attrs, "src")
        .map(str::trim)
        .filter(|v| !v.is_empty())?;
    Some(ImageAttrs {
        src: src.to_owned(),
        alt: attr(attrs, "alt").unwrap_or("").to_owned(),
        title: attr(attrs, "title").map(str::to_owned),
        width: width_from_pairs(attrs),
    })
}

pub(super) fn image_attrs(element: &Element) -> Option<ImageAttrs> {
    image_attrs_from_pairs(&element.attrs)
}

pub(super) fn find_descendant<'a>(element: &'a Element, name: &str) -> Option<&'a Element> {
    for child in &element.children {
        if let super::parse::Node::Element(el) = child {
            if el.name == name {
                return Some(el);
            }
            if let Some(found) = find_descendant(el, name) {
                return Some(found);
            }
        }
    }
    None
}
