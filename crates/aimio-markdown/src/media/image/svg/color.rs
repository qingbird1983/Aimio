//! SVG 颜色解析：十六进制（含 4/8 位 alpha）、`rgb()`/`rgba()`（逗号或空白分隔、百分比）
//! 与常用 CSS 命名色。

use crate::scene::Color;

pub(crate) fn parse_color(raw: &str) -> Option<Color> {
    let v = raw.trim().to_ascii_lowercase();
    if let Some(hex) = v.strip_prefix('#') {
        return parse_hex(hex);
    }
    if let Some(inner) = v
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
        .or_else(|| v.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')))
    {
        return parse_rgb(inner);
    }
    named(&v).map(Color::hex)
}

fn parse_hex(hex: &str) -> Option<Color> {
    let digits: Vec<u8> = hex
        .bytes()
        .map(|byte| (byte as char).to_digit(16).map(|digit| digit as u8))
        .collect::<Option<Vec<_>>>()?;
    let (value, alpha) = match digits.len() {
        3 | 4 => {
            let value = u32::from(digits[0]) * 0x11_0000
                + u32::from(digits[1]) * 0x11_00
                + u32::from(digits[2]) * 0x11;
            let alpha = digits
                .get(3)
                .map_or(1.0, |digit| f32::from(*digit * 17) / 255.0);
            (value, alpha)
        }
        6 | 8 => {
            let value = digits[..6]
                .iter()
                .fold(0u32, |acc, digit| (acc << 4) | u32::from(*digit));
            let alpha = digits.get(6).map_or(1.0, |hi| {
                f32::from(*hi << 4 | *digits.get(7).unwrap_or(&0)) / 255.0
            });
            (value, alpha)
        }
        _ => return None,
    };
    Some(Color::hex(value).alpha(alpha))
}

fn parse_rgb(inner: &str) -> Option<Color> {
    let parts: Vec<&str> = inner
        .split([' ', ',', '/', '\t', '\n'])
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let channel = |raw: &str| -> Option<u32> {
        let value = match raw.strip_suffix('%') {
            Some(percent) => percent.parse::<f32>().ok()? * 2.55,
            None => raw.parse::<f32>().ok()?,
        };
        Some(value.round().clamp(0.0, 255.0) as u32)
    };
    let r = channel(parts[0])?;
    let g = channel(parts[1])?;
    let b = channel(parts[2])?;
    let alpha = match parts.get(3) {
        Some(raw) => match raw.strip_suffix('%') {
            Some(percent) => percent.parse::<f32>().ok()? / 100.0,
            None => raw.parse::<f32>().ok()?,
        },
        None => 1.0,
    };
    Some(Color::hex((r << 16) | (g << 8) | b).alpha(alpha.clamp(0.0, 1.0)))
}

fn named(name: &str) -> Option<u32> {
    Some(match name {
        "black" => 0x000000,
        "white" => 0xffffff,
        "red" => 0xff0000,
        "green" => 0x008000,
        "blue" => 0x0000ff,
        "yellow" => 0xffff00,
        "orange" => 0xffa500,
        "purple" => 0x800080,
        "gray" | "grey" => 0x808080,
        "silver" => 0xc0c0c0,
        "lightgray" | "lightgrey" => 0xd3d3d3,
        "darkgray" | "darkgrey" => 0xa9a9a9,
        "dimgray" | "dimgrey" => 0x696969,
        "slategray" | "slategrey" => 0x708090,
        "cyan" | "aqua" => 0x00ffff,
        "magenta" | "fuchsia" => 0xff00ff,
        "lime" => 0x00ff00,
        "maroon" => 0x800000,
        "olive" => 0x808000,
        "navy" => 0x000080,
        "teal" => 0x008080,
        "brown" => 0xa52a2a,
        "pink" => 0xffc0cb,
        "gold" => 0xffd700,
        "coral" => 0xff7f50,
        "salmon" => 0xfa8072,
        "tomato" => 0xff6347,
        "violet" => 0xee82ee,
        "indigo" => 0x4b0082,
        "crimson" => 0xdc143c,
        "khaki" => 0xf0e68c,
        "tan" => 0xd2b48c,
        "beige" => 0xf5f5dc,
        "ivory" => 0xfffff0,
        "linen" => 0xfaf0e6,
        "snow" => 0xfffafa,
        "whitesmoke" => 0xf5f5f5,
        "gainsboro" => 0xdcdcdc,
        "steelblue" => 0x4682b4,
        "skyblue" => 0x87ceeb,
        "royalblue" => 0x4169e1,
        "dodgerblue" => 0x1e90ff,
        "midnightblue" => 0x191970,
        "darkblue" => 0x00008b,
        "lightblue" => 0xadd8e6,
        "darkgreen" => 0x006400,
        "lightgreen" => 0x90ee90,
        "forestgreen" => 0x228b22,
        "limegreen" => 0x32cd32,
        "seagreen" => 0x2e8b57,
        "darkred" => 0x8b0000,
        "firebrick" => 0xb22222,
        "indianred" => 0xcd5c5c,
        "darkorange" => 0xff8c00,
        "goldenrod" => 0xdaa520,
        _ => return None,
    })
}
