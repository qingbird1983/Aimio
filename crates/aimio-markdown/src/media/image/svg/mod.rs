//! 本地 SVG 图片子集：`roxmltree` 解析 → 核心绘制项（零 UI，绘制由适配器完成）。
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

use crate::scene::Color;

pub use geom::Anchor;
pub use parse::parse;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SvgError {
    /// 坏 XML / 非 SVG / 尺寸非法 / 编码失败。
    Invalid(String),
    /// 子集外元素或特性（回退占位提示的 feature 名）。
    Unsupported(String),
}

#[derive(Clone, PartialEq)]
pub enum SvgItem {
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

#[derive(Clone)]
pub struct SvgDoc {
    pub width: f32,
    pub height: f32,
    pub items: Vec<SvgItem>,
}
