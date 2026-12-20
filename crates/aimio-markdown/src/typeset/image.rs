//! 图片路径解析与圆角纯函数（原 app `preview/md_image` / `preview/md_inline`）。

use std::path::{Path, PathBuf};

/// 相对路径 → 文档目录下的绝对路径（本地图片解析；已是绝对路径则原样）。
pub fn resolve_image(base: &Path, url: &str) -> Option<PathBuf> {
    let url = url.trim();
    if url.is_empty() || url.starts_with("http://") || url.starts_with("https://") {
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

/// HTML 图片宽度：`Px` 是正文 CSS px，随缩略布局比 `still_z` 缩；`Pct` 已基于当前可用列宽。
pub fn html_image_width(
    spec: crate::typeset::html::WidthSpec,
    available: f32,
    still_z: f32,
) -> f32 {
    match spec {
        crate::typeset::html::WidthSpec::Px(px) => px * still_z,
        crate::typeset::html::WidthSpec::Pct(fraction) => available * fraction,
    }
}
