//! 图片与媒体分类轴、状态模型（Phase-12 覆盖矩阵 §4；L1 归一与媒体策略共用，零 IO）。
//!
//! 徽标不是单独格式：它是图片节点在上下文中得到 `presentation = BadgeChain`
//! 后叠加 `origin`/`format`/`link`/`sizing`/`state` 的产物。

use super::LinkTarget;

/// 来源轴：本地相对/绝对、data URL、远程 http(s)、未解析/引用缺失。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageOrigin {
    LocalRelative,
    LocalAbsolute,
    DataUrl,
    Remote,
    Unresolved,
}

/// 格式轴：位图 / SVG 矢量 / GIF 动图 / 未知（扩展名或 data URL 媒体类型判定）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Bitmap,
    Svg,
    Gif,
    Unknown,
}

/// 尺寸约束轴：自然尺寸 / px / 百分比（百分比参照容器可用宽）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImageSizing {
    Natural,
    Px(f32),
    Percent(f32),
}

/// 呈现角色轴：由块上下文与连续关系派生，不是解析分支。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImagePresentation {
    /// 独占块图（可题注、块级边距）。
    Block,
    /// 行内普通图片（参与行内流，无题注）。
    Inline,
    /// 连续行内小图流（徽标行等）。
    BadgeChain,
    /// 表格单元格图片槽。
    TableCell,
}

/// 媒体资产句柄（不透明；由 `MediaProvider` 分配、`PaintBackend` 解释）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AssetId(pub u64);

/// 就绪后的固有尺寸（逻辑像素）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediaAsset {
    pub asset: AssetId,
    pub width: f32,
    pub height: f32,
}

/// 失败原因码（占位文案键与无障碍按此映射）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaFailure {
    Io,
    Decode,
    Svg,
    Remote,
    Unsupported,
}

/// 媒体状态轴：待加载 / 就绪 / 失败 / 缺源 / 未定义引用。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaState {
    Pending,
    Ready(MediaAsset),
    Failed(MediaFailure),
    Missing,
    UnresolvedRef,
}

/// 归一后的图片语义节点（全部图片写法的唯一目标形态）。
#[derive(Clone, Debug, PartialEq)]
pub struct ImageNode {
    pub alt: String,
    pub title: Option<String>,
    /// 原始 URL；`UnresolvedRef` 时为引用标识符。
    pub source: String,
    pub origin: ImageOrigin,
    pub format: ImageFormat,
    pub link: Option<LinkTarget>,
    pub presentation: ImagePresentation,
    pub sizing: ImageSizing,
    pub state: MediaState,
}

impl ImageNode {
    /// 由 URL 构造待解析图片节点（origin/format/state 由 L1 分类）。
    pub fn pending(
        url: &str,
        alt: &str,
        title: Option<String>,
        presentation: ImagePresentation,
        sizing: ImageSizing,
        link: Option<LinkTarget>,
    ) -> Self {
        let origin = classify_origin(url);
        let format = classify_format(url);
        let state = if origin == ImageOrigin::Unresolved {
            MediaState::Missing
        } else {
            MediaState::Pending
        };
        Self {
            alt: alt.to_owned(),
            title,
            source: url.to_owned(),
            origin,
            format,
            link,
            presentation,
            sizing,
            state,
        }
    }

    /// 引用式图片定义缺失 → 未解析占位槽。
    pub fn unresolved_ref(identifier: &str, alt: &str, presentation: ImagePresentation) -> Self {
        Self {
            alt: alt.to_owned(),
            title: None,
            source: identifier.to_owned(),
            origin: ImageOrigin::Unresolved,
            format: ImageFormat::Unknown,
            link: None,
            presentation,
            sizing: ImageSizing::Natural,
            state: MediaState::UnresolvedRef,
        }
    }
}

/// 媒体需求登记（L3 对未就绪项发出；`MediaProvider` 按此取字节/解码）。
#[derive(Clone, Debug, PartialEq)]
pub struct MediaRequest {
    pub source: String,
    pub origin: ImageOrigin,
    pub format: ImageFormat,
    /// 期望像素宽；`None` 表示按固有尺寸。
    pub target_px_width: Option<f32>,
}

/// URL 来源分类（L1 唯一实现）。
pub fn classify_origin(url: &str) -> ImageOrigin {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return ImageOrigin::Unresolved;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("data:") {
        return ImageOrigin::DataUrl;
    }
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("//") {
        return ImageOrigin::Remote;
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return ImageOrigin::LocalAbsolute;
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        return ImageOrigin::LocalAbsolute;
    }
    ImageOrigin::LocalRelative
}

/// URL 格式分类（按 data URL 媒体类型或路径扩展名；查询串/锚点忽略）。
pub fn classify_format(url: &str) -> ImageFormat {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return ImageFormat::Unknown;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("data:") {
        if lower.starts_with("data:image/svg+xml") {
            return ImageFormat::Svg;
        }
        if lower.starts_with("data:image/gif") {
            return ImageFormat::Gif;
        }
        if lower.starts_with("data:image/") {
            return ImageFormat::Bitmap;
        }
        return ImageFormat::Unknown;
    }
    let path = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    let last_segment = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let ext = last_segment
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    match ext.as_deref() {
        Some("svg") => ImageFormat::Svg,
        Some("gif") => ImageFormat::Gif,
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp" | "ico" | "avif" | "tif" | "tiff") => {
            ImageFormat::Bitmap
        }
        _ => ImageFormat::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_classification_covers_all_axis_values() {
        assert_eq!(classify_origin("img/a.png"), ImageOrigin::LocalRelative);
        assert_eq!(classify_origin("./a.png"), ImageOrigin::LocalRelative);
        assert_eq!(classify_origin("/abs/a.png"), ImageOrigin::LocalAbsolute);
        assert_eq!(
            classify_origin(r"C:\pics\a.png"),
            ImageOrigin::LocalAbsolute
        );
        assert_eq!(classify_origin("https://x/a.png"), ImageOrigin::Remote);
        assert_eq!(classify_origin("//cdn.example/a.png"), ImageOrigin::Remote);
        assert_eq!(
            classify_origin("data:image/png;base64,AAAA"),
            ImageOrigin::DataUrl
        );
        assert_eq!(classify_origin("  "), ImageOrigin::Unresolved);
    }

    #[test]
    fn format_classification_uses_media_type_and_extension() {
        assert_eq!(classify_format("a/b.PNG?x=1#f"), ImageFormat::Bitmap);
        assert_eq!(classify_format("a/logo.svg"), ImageFormat::Svg);
        assert_eq!(classify_format("anim.gif"), ImageFormat::Gif);
        assert_eq!(
            classify_format("data:image/svg+xml;utf8,<svg/>"),
            ImageFormat::Svg
        );
        assert_eq!(
            classify_format("data:image/gif;base64,R0l"),
            ImageFormat::Gif
        );
        assert_eq!(
            classify_format("data:image/png;base64,AAAA"),
            ImageFormat::Bitmap
        );
        assert_eq!(classify_format("https://x/a.bin"), ImageFormat::Unknown);
        assert_eq!(classify_format("no-extension"), ImageFormat::Unknown);
    }

    #[test]
    fn pending_image_classifies_axis_and_state() {
        let image = ImageNode::pending(
            "https://x/b.svg",
            "alt",
            None,
            ImagePresentation::Inline,
            ImageSizing::Natural,
            None,
        );
        assert_eq!(image.origin, ImageOrigin::Remote);
        assert_eq!(image.format, ImageFormat::Svg);
        assert_eq!(image.state, MediaState::Pending);
        let missing = ImageNode::pending(
            "",
            "alt",
            None,
            ImagePresentation::Inline,
            ImageSizing::Natural,
            None,
        );
        assert_eq!(missing.state, MediaState::Missing);
        let unresolved = ImageNode::unresolved_ref("missing", "alt", ImagePresentation::Block);
        assert_eq!(unresolved.origin, ImageOrigin::Unresolved);
        assert_eq!(unresolved.state, MediaState::UnresolvedRef);
    }
}
