//! 缩略图缩放规格（Q-244 统一缩略图部门）：缩略位图**固定低清档**，与卡片显示尺寸/窗口/DPI 解耦。
//!
//! 所有卡片缩略内容统一压成固定像素档的小位图；窗口/侧栏缩放只缩放位图，不重解码/不重排版。

use std::hash::{Hash, Hasher};

use cpui::Rect;

use crate::preview::document_theme::ReadingStyle;

/// 文档缩略位图固定像素尺寸（低清档；约 288 KiB/张）。
pub(crate) const THUMB_W: u32 = 256;
pub(crate) const THUMB_H: u32 = 288;
/// 文件夹前纸缩略位图固定像素尺寸：竖版文档条带（宽 256、高 160 逻辑）；
/// 显示时按前纸可见条带宽度等比缩放、顶对齐裁切，条带高随悬停露出更多行。
pub(crate) const FOLDER_THUMB_W: u32 = 256;
pub(crate) const FOLDER_THUMB_H: u32 = 160;

/// 文档缩略字体配置键（文档字体, 代码字体）；变化时离屏 target 重建、缩略缓存作废。
pub(crate) type FontsKey = (Option<String>, Option<String>);

/// 文档缩略离屏排版用固定逻辑区域（1x 光栅，物理 = 逻辑）。
pub(crate) fn doc_area() -> Rect {
    Rect::new(0., 0., THUMB_W as f32, THUMB_H as f32)
}

/// 文件夹前纸缩略离屏排版区域（横版条带）。
pub(crate) fn folder_area() -> Rect {
    Rect::new(0., 0., FOLDER_THUMB_W as f32, FOLDER_THUMB_H as f32)
}

/// 缩略位图形状：文档卡竖版 256×288；文件夹前纸横版条带 256×100（各自匹配卡片缩略区比例）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ThumbVariant {
    Doc,
    FolderFront,
}

impl ThumbVariant {
    pub(crate) fn size(self) -> (u32, u32) {
        match self {
            Self::Doc => (THUMB_W, THUMB_H),
            Self::FolderFront => (FOLDER_THUMB_W, FOLDER_THUMB_H),
        }
    }

    pub(crate) fn area(self) -> Rect {
        match self {
            Self::Doc => doc_area(),
            Self::FolderFront => folder_area(),
        }
    }

    pub(crate) fn scale(self, params: &ThumbParams) -> ThumbScale {
        params.at(self.area())
    }
}

/// 每帧由宫格从当前阅读偏好与主题推导的缩略渲染参数。
#[derive(Clone, Copy)]
pub(crate) struct ThumbParams {
    pub(crate) style: ReadingStyle,
    /// 当前正文列宽（全宽档按标准 820；`body_width::column_width`）。
    pub(crate) column: f32,
}

impl ThumbParams {
    pub(crate) fn page_width(&self) -> f32 {
        self.column + 2. * self.style.typo.page.margin_x
    }

    /// 卡片缩略区 `area` 对应的渲染缩放与派生布局参数（旧矢量路径口径；保留供规格测试）。
    pub(crate) fn at(&self, area: Rect) -> ThumbScale {
        let ratio = aimio_gallery::thumb_ratio(self.page_width(), area.w);
        let typo = self.style.typo.scaled(ratio);
        let margin = typo.page.margin_x;
        let content_w = aimio_gallery::thumb_content_width(area.w, margin);
        let style = ReadingStyle {
            typo,
            still: true,
            content_width: content_w,
            ..self.style
        };
        ThumbScale {
            style,
            margin,
            top: typo.page.top,
            content_w,
            view_h: area.h.max(1.),
        }
    }

    /// 文档缩略位图的固定排版参数（256×288 低清档；保留给旧调用/测试）。
    #[cfg(test)]
    pub(crate) fn doc_scale(&self) -> ThumbScale {
        self.at(doc_area())
    }

    /// 缩略缓存渲染键：主题明暗 / 字号 / 行距 / 段距 / 正文列宽 / 文档与代码字体偏好。
    /// 键变化 → 已缓存的缩略位图整批作废重栅格化（渲染外观依赖这些参数）。
    pub(crate) fn render_key(&self, doc_font: Option<&str>, code_font: Option<&str>) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.style.colors.is_dark.hash(&mut hasher);
        self.column.to_bits().hash(&mut hasher);
        self.style.typo.body.size.to_bits().hash(&mut hasher);
        self.style.typo.body.line_height.to_bits().hash(&mut hasher);
        self.style.typo.block_gap.to_bits().hash(&mut hasher);
        doc_font.hash(&mut hasher);
        code_font.hash(&mut hasher);
        hasher.finish()
    }
}

/// 单个缩略区的最终渲染参数（缩略专用缩放的唯一产物）。
#[derive(Clone, Copy)]
pub(crate) struct ThumbScale {
    /// 已缩放排版 + 只读静态模式的阅读样式。
    pub(crate) style: ReadingStyle,
    pub(crate) margin: f32,
    pub(crate) top: f32,
    pub(crate) content_w: f32,
    pub(crate) view_h: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_applies_one_ratio_to_all_typography_tokens() {
        let style = ReadingStyle::new(false, 15, 1.4);
        assert_eq!(style.typo.list.marker_size, 16.);
        let params = ThumbParams {
            style,
            column: 820.,
        };
        let area = Rect::new(0., 0., 868., 240.);
        let scale = params.at(area);
        assert!(scale.style.still, "thumbnails render in static mode");
        assert!((scale.style.typo.body.size - 15.).abs() < 0.01);
        assert!((scale.style.typo.list.marker_size - 16.).abs() < 0.01);
        assert!((scale.content_w - 820.).abs() < 0.01);
    }

    #[test]
    fn doc_scale_is_fixed_low_res_band_and_key_tracks_prefs() {
        let base = ThumbParams {
            style: ReadingStyle::new(false, 15, 1.5),
            column: 820.,
        };
        let scale = base.doc_scale();
        assert!(scale.view_h > 200., "fixed 256×288 document thumb");
        assert!(scale.content_w < THUMB_W as f32);
        let key = base.render_key(None, None);
        assert_ne!(key, base.render_key(Some("Arial"), None));
        let dark = ThumbParams {
            style: ReadingStyle::new(true, 15, 1.5),
            column: 820.,
        };
        assert_ne!(key, dark.render_key(None, None));
        let larger = ThumbParams {
            style: ReadingStyle::new(false, 20, 1.5),
            column: 820.,
        };
        assert_ne!(key, larger.render_key(None, None));
    }
}
