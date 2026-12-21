//! 图片路径解析、圆角与统一无障碍/占位文案纯函数（原 app `preview/md_image` / `preview/md_inline`）。

use std::path::{Path, PathBuf};

use crate::semantic::ImageNode;

/// 相对路径 → 文档目录下的绝对路径（本地图片解析；已是绝对路径则原样）。
pub fn resolve_image(base: &Path, url: &str) -> Option<PathBuf> {
    let url = url.trim();
    if url.is_empty()
        || url.starts_with("http://")
        || url.starts_with("https://")
        || url.starts_with("//")
    {
        return None;
    }
    let path = PathBuf::from(url);
    if path.is_absolute() {
        Some(path)
    } else {
        Some(base.join(path))
    }
}

/// 图片圆角半径：8z 为基准，小图（徽章）按短边 20% 封顶，避免被裁成胶囊。
pub fn image_corner_radius(z: f32, width: f32, height: f32) -> f32 {
    (8. * z).min(width.min(height) * 0.2).max(0.0)
}

/// 图片无障碍名（统一规则）：alt 非空取 alt，否则回退源 URL，再为空取 "image"。
pub fn image_a11y_name(image: &ImageNode) -> String {
    let alt = image.alt.trim();
    if !alt.is_empty() {
        return alt.to_owned();
    }
    let source = image.source.trim();
    if !source.is_empty() {
        return source.to_owned();
    }
    "image".to_owned()
}

/// 紧凑占位（徽标/行内/表格单元）展示文本：alt 优先，缺省回退源 URL。
pub fn image_compact_label(image: &ImageNode) -> String {
    let alt = image.alt.trim();
    if !alt.is_empty() {
        return alt.to_owned();
    }
    let source = image.source.trim();
    if !source.is_empty() {
        return source.to_owned();
    }
    "图片".to_owned()
}

/// 统一尺寸约束值：`Px` 随缩略布局比缩放，`Pct` 基于当前容器可用宽。
pub fn image_sizing_width(
    sizing: crate::semantic::ImageSizing,
    available: f32,
    still_z: f32,
) -> Option<f32> {
    match sizing {
        crate::semantic::ImageSizing::Px(px) => Some(px * still_z),
        crate::semantic::ImageSizing::Percent(fraction) => Some(available * fraction),
        crate::semantic::ImageSizing::Natural => None,
    }
}
