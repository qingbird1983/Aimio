//! L3 渲染上下文（核心自有）：调色板 + 排版规格 + 阅读/缩略显示开关。

use crate::render::colors::DocumentColors;
use crate::render::typography::Typography;
use crate::scene::Color;

#[derive(Clone, Debug)]
pub struct RenderStyle {
    pub colors: DocumentColors,
    pub typo: Typography,
    /// 已完成任务列表项：整段套删除线（颜色由 `colors.text` 换为 `task_done`）。
    pub strike: bool,
    /// 静态缩略模式：禁交互控件命中，只做与正文同排版的视觉绘制。
    pub still: bool,
    /// 文档区界面前景色（frontmatter 折叠按钮图标等；由 app 主题映射而来，核心不读主题）。
    pub ui_foreground: Color,
    /// 全局焦点环色（app 主题 `accent`，1px 发丝线；媒体块悬停焦点环用）。
    pub ui_accent: Color,
}

impl RenderStyle {
    pub fn new(is_dark: bool, font_size: u8, line_height: f32, ui_foreground: Color) -> Self {
        Self {
            colors: crate::render::colors::colors(is_dark),
            typo: Typography::from_reading(font_size, line_height),
            strike: false,
            still: false,
            ui_foreground,
            ui_accent: ui_foreground,
        }
    }

    /// 段落间距版（0–24，乘字号缩放）：CLI 无头渲染与 app 预览同一口径（审计 40·7）。
    pub fn new_with_paragraph_spacing(
        is_dark: bool,
        font_size: u8,
        line_height: f32,
        paragraph_spacing: f32,
        ui_foreground: Color,
    ) -> Self {
        Self {
            colors: crate::render::colors::colors(is_dark),
            typo: Typography::from_reading_with_spacing(font_size, line_height, paragraph_spacing),
            strike: false,
            still: false,
            ui_foreground,
            ui_accent: ui_foreground,
        }
    }
}
