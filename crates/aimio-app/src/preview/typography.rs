//! 排版规格门面 + `ReadingStyle` app 适配（Phase-12 M2a：规格表/推导单一真源已迁入
//! `aimio-markdown::render::typography`；`ReadingStyle` 因含 cpui Color/Align 字段暂留 app，
//! M2b/M2c 切换到核心场景消费时再收口）。

pub(crate) use aimio_markdown::render::typography::{CodeSpec, HeadingSpec, TableSpec, Typography};

use crate::preview::document_theme::{DocumentColors, colors};

/// 阅读区渲染上下文（颜色 + 按偏好推导的排版）：各渲染环节的统一入口参数（cpui 适配版）。
///
/// 实现 `Deref<Target = DocumentColors>`：既有 `style.text` 等取色写法照常可用；
/// 排版规格取 `style.typo`（核心 `aimio_markdown::render::Typography`）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReadingStyle {
    pub(crate) colors: DocumentColors,
    pub(crate) typo: Typography,
    /// 已完成任务列表项：整段套删除线（颜色由 `colors.text` 换为 `task_done`）。
    pub(crate) strike: bool,
    /// HTML `align` 跨顶层块传播（Phase-6 W4）；默认左对齐。
    pub(crate) block_align: cpui::Align,
    /// 静态缩略模式（Phase-7）：禁交互控件命中/选区/链接/图片 lightbox/GIF 播放/联网，
    /// 只做与正文同排版的视觉绘制（宫格卡片矢量缩略消费）。
    pub(crate) still: bool,
    /// 列表嵌套层级（0=顶层）；决定无序圆点/方块与有序数字/字母/罗马序号的循环样式。
    pub(crate) list_depth: usize,
    /// 当前块可用的内容宽度（阅读列/缩略图/嵌套缩进后；0 = 未定，调用方用 `available_width` 兜底）。
    /// 表格列宽与行内折行据此一次算对，不依赖新声明容器首 pass 的窗口宽回退。
    pub(crate) content_width: f32,
}

impl ReadingStyle {
    pub(crate) fn new(is_dark: bool, font_size: u8, line_height: f32) -> Self {
        Self {
            colors: colors(is_dark),
            typo: Typography::from_reading(font_size, line_height),
            strike: false,
            block_align: cpui::Align::Start,
            still: false,
            list_depth: 0,
            content_width: 0.0,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_defaults(is_dark: bool) -> Self {
        Self::new(
            is_dark,
            aimio_config::READING_FONT_SIZE_DEFAULT,
            aimio_config::READING_LINE_HEIGHT_DEFAULT,
        )
    }
}

impl std::ops::Deref for ReadingStyle {
    type Target = DocumentColors;

    fn deref(&self) -> &DocumentColors {
        &self.colors
    }
}

#[cfg(test)]
#[path = "typography_tests.rs"]
mod tests;
