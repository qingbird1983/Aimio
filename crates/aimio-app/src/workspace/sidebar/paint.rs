//! 侧栏自研行的共享绘制原语：截断文本与折叠箭头。

use cpui::{Color, Font, Painter};

/// 单行尾部省略截断：按实测宽度二分字符数，避免半个字溢出。
pub(crate) fn truncate_text(p: &Painter<'_>, font: Font, text: &str, max_width: f32) -> String {
    if text.is_empty() || max_width <= 0. {
        return String::new();
    }
    if p.measure(font, text) <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let ellipsis = "…";
    if p.measure(font, ellipsis) > max_width {
        return String::new();
    }
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let mid = (low + high).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        if p.measure(font, &candidate) <= max_width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut out: String = chars[..low].iter().collect();
    out.push('…');
    out
}

/// 折叠箭头：收起朝右（turn=0），展开转过 90° 朝下（turn=1）。
pub(crate) fn paint_chevron(p: &mut Painter<'_>, center: (f32, f32), turn: f32, color: Color) {
    let (sin, cos) = (turn * std::f32::consts::FRAC_PI_2).sin_cos();
    let at = |x: f32, y: f32| (center.0 + x * cos - y * sin, center.1 + x * sin + y * cos);
    let scaled = |x: f32, y: f32| at(x * 0.85, y * 0.85);
    let top = scaled(-1.7, -3.2);
    let tip = scaled(1.7, 0.0);
    let bottom = scaled(-1.7, 3.2);
    p.line(top, tip, 1.25, color);
    p.line(tip, bottom, 1.25, color);
}
