//! 树行图标：按扩展名选图标与颜色。
//!
//! 目前只区分 Markdown（蓝 M↓，图标随应用内嵌）；新格式加一个 match 分支即可。

use std::path::Path;

use gpui_kit::assets::IconName;
use gpui_kit::gpui::{Hsla, SharedString, rgb};

/// 树行图标：路径 + 可选固定色。
///
/// 固定色用于按文件类型着色；没有固定色的行跟随选中 / 悬停取色。
#[derive(Clone)]
pub(crate) struct RowIcon {
    pub(crate) path: SharedString,
    pub(crate) tint: Option<Hsla>,
}

impl From<IconName> for RowIcon {
    fn from(name: IconName) -> Self {
        Self {
            path: name.path(),
            tint: None,
        }
    }
}

/// 按扩展名取文件图标与颜色。
pub(crate) fn file_icon(path: &Path) -> RowIcon {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        // GPUI 用 text_color 单色描画 SVG，颜色取 Material Icon Theme 的官方蓝。
        "md" | "markdown" => RowIcon {
            path: "icons/markdown.svg".into(),
            tint: Some(Hsla::from(rgb(0x42A5F5))),
        },
        _ => IconName::FileText.into(),
    }
}
