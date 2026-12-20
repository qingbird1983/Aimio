//! 本地 SVG 图片子集：`roxmltree` 解析 → cpui canvas 基础绘制项。
//!
//! 支持元素：`svg` / `g` / `a`（仅分组）/ `rect` / `circle` / `ellipse` / `line` /
//! `polyline` / `polygon` / `path`（M/L/H/V/C/S/Q/T/A/Z）/ `text`（含 tspan 拼接）/
//! `<use>` + `<symbol>`（防循环/深度限制）/ `<marker>` 端点与中点标记。
//! 样式：`fill` / `stroke` / `stroke-width` / `fill-opacity` / `stroke-opacity` /
//! `opacity` / `font-size` / `text-anchor` / `marker-*`，内联 `style`、`<style>` 内的
//! 标签 / `.class` / `#id` 规则；变换：translate/scale/rotate/matrix。
//! 渐变（`linearGradient` / `radialGradient`）按首个 stop 颜色近似为纯色。
//! 外链/脚本忽略（不执行）；子集外元素/未知颜色/坏 XML → 占位回退提示。

mod color;
mod css;
mod geom;
mod gradient;
mod marker;
mod parse;
mod style;
mod transform;

use cpui::Color;

pub(crate) use geom::Anchor;
pub(crate) use parse::parse;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SvgError {
    /// 坏 XML / 非 SVG / 尺寸非法 / 编码失败。
    Invalid(String),
    /// 子集外元素或特性（回退占位提示的 feature 名）。
    Unsupported(String),
}

#[derive(Clone, PartialEq)]
pub(crate) enum SvgItem {
    /// 填充路径（可含多个子路径，NonZero 规则）。
    Fill {
        subpaths: Vec<Vec<(f32, f32)>>,
        color: Color,
    },
    /// 描边折线（每段带是否闭合）。
    Stroke {
        subpaths: Vec<(Vec<(f32, f32)>, bool)>,
        width: f32,
        color: Color,
    },
    /// 文字（y 为基线；anchor 对齐按测量宽度在绘制时处理）。
    Text {
        x: f32,
        y: f32,
        size: f32,
        text: String,
        color: Color,
        anchor: Anchor,
    },
}

pub(crate) struct SvgDoc {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) items: Vec<SvgItem>,
}

/// 绘制 SVG 文档到 `Painter`（`origin` 为画布左上，`scale` 为文档→画布缩放）。
pub(crate) fn paint(
    painter: &mut cpui::Painter<'_>,
    doc: &SvgDoc,
    origin: (f32, f32),
    scale: f32,
    system: &cpui::FontSystem,
) {
    use cpui::{FillRule, Font, Path, StrokeStyle};
    let point = |p: &(f32, f32)| (origin.0 + p.0 * scale, origin.1 + p.1 * scale);
    for item in &doc.items {
        match item {
            SvgItem::Fill { subpaths, color } => {
                let mut path = Path::new();
                for sub in subpaths {
                    if let Some(first) = sub.first() {
                        let (x, y) = point(first);
                        path.move_to(x, y);
                        for p in &sub[1..] {
                            let (x, y) = point(p);
                            path.line_to(x, y);
                        }
                        path.close();
                    }
                }
                painter.fill_path(&path, FillRule::NonZero, *color);
            }
            SvgItem::Stroke {
                subpaths,
                width,
                color,
            } => {
                let mut path = Path::new();
                let mut any = false;
                for (sub, closed) in subpaths {
                    if let Some(first) = sub.first() {
                        let (x, y) = point(first);
                        path.move_to(x, y);
                        for p in &sub[1..] {
                            let (x, y) = point(p);
                            path.line_to(x, y);
                        }
                        if *closed {
                            path.close();
                        }
                        any = true;
                    }
                }
                if any {
                    painter.stroke_path(&path, StrokeStyle::new((width * scale).max(0.2)), *color);
                }
            }
            SvgItem::Text {
                x,
                y,
                size,
                text,
                color,
                anchor,
            } => {
                let font = Font::ui((size * scale).max(1.0));
                let metrics = system.metrics(font);
                let width = system.measure(font, text);
                let left = match anchor {
                    Anchor::Start => origin.0 + x * scale,
                    Anchor::Middle => origin.0 + x * scale - width / 2.0,
                    Anchor::End => origin.0 + x * scale - width,
                };
                let top = origin.1 + y * scale - metrics.ascent;
                painter.text(font, (left, top), text.as_str(), *color);
            }
        }
    }
}

#[cfg(test)]
mod tests;
