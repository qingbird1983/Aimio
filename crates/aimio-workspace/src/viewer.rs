//! 多格式只读查看器规则（Phase-28，零 UI）：文档类型分派、读取上限、文本解码与错误分类。
//!
//! 图片解码仍在核心图片引擎（`aimio-markdown::media::image`）；这里只做打开前的大小上限校验。

use std::path::Path;

use aimio_config::ContentFormat;

/// 文本/代码只读查看的读取上限（字节）。
pub const TEXT_VIEW_MAX_BYTES: usize = 5 * 1024 * 1024;
/// 图片查看的源文件大小上限（字节，参照 Winc / plinth 的 256 MiB）。
pub const IMAGE_VIEW_MAX_BYTES: usize = 256 * 1024 * 1024;

/// 按内容格式派生的文档类型（决定走 Markdown 文档管线还是只读查看器）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    Markdown,
    Text,
    Image,
}

/// 按路径扩展名识别文档类型；未开放格式返回 `None`（拒绝打开）。
pub fn document_kind(path: &Path) -> Option<DocumentKind> {
    match ContentFormat::of_path(path)? {
        ContentFormat::Md => Some(DocumentKind::Markdown),
        ContentFormat::Txt | ContentFormat::Code => Some(DocumentKind::Text),
        ContentFormat::Image => Some(DocumentKind::Image),
    }
}

/// 只读查看器的失败原因（文案由 app 按类别本地化，不在这里存文案）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewerError {
    /// 文件超过该查看器的读取上限（字节）。
    TooLarge { limit: usize },
    /// 文本不是合法 UTF-8。
    NotUtf8,
    /// 读盘失败（含权限/路径消失）。
    Io(String),
    /// 图片解码失败（原因来自图片引擎）。
    Decode(String),
}

/// 读取文本/代码查看内容：5 MiB 上限、严格 UTF-8、去 UTF-8 BOM。
///
/// 读盘与解码都在后台线程调用（不占 UI 动作帧）。
pub fn load_text_view(path: &Path) -> Result<String, ViewerError> {
    let meta = std::fs::metadata(path).map_err(|error| ViewerError::Io(error.to_string()))?;
    if meta.len() > TEXT_VIEW_MAX_BYTES as u64 {
        return Err(ViewerError::TooLarge {
            limit: TEXT_VIEW_MAX_BYTES,
        });
    }
    let bytes = std::fs::read(path).map_err(|error| ViewerError::Io(error.to_string()))?;
    if bytes.len() > TEXT_VIEW_MAX_BYTES {
        return Err(ViewerError::TooLarge {
            limit: TEXT_VIEW_MAX_BYTES,
        });
    }
    let text = String::from_utf8(bytes).map_err(|_| ViewerError::NotUtf8)?;
    Ok(text
        .strip_prefix('\u{feff}')
        .map(str::to_owned)
        .unwrap_or(text))
}

/// 读取图片查看字节（256 MiB 上限）；解码由调用方在后台线程经核心图片引擎完成。
pub fn load_image_view_bytes(path: &Path) -> Result<Vec<u8>, ViewerError> {
    let meta = std::fs::metadata(path).map_err(|error| ViewerError::Io(error.to_string()))?;
    if meta.len() > IMAGE_VIEW_MAX_BYTES as u64 {
        return Err(ViewerError::TooLarge {
            limit: IMAGE_VIEW_MAX_BYTES,
        });
    }
    let bytes = std::fs::read(path).map_err(|error| ViewerError::Io(error.to_string()))?;
    if bytes.len() > IMAGE_VIEW_MAX_BYTES {
        return Err(ViewerError::TooLarge {
            limit: IMAGE_VIEW_MAX_BYTES,
        });
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aimio-viewer-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn document_kind_maps_open_formats_and_rejects_others() {
        for (name, kind) in [
            ("a.md", DocumentKind::Markdown),
            ("a.markdown", DocumentKind::Markdown),
            ("notes.txt", DocumentKind::Text),
            ("main.rs", DocumentKind::Text),
            ("config.toml", DocumentKind::Text),
            ("cover.png", DocumentKind::Image),
            ("photo.jpeg", DocumentKind::Image),
            ("anim.gif", DocumentKind::Image),
            ("icon.svg", DocumentKind::Image),
        ] {
            assert_eq!(document_kind(Path::new(name)), Some(kind), "{name}");
        }
        for name in ["a.pdf", "a.bmp", "a.mdx", "a.mp3", "a.zip", "md"] {
            assert_eq!(document_kind(Path::new(name)), None, "{name}");
        }
    }

    #[test]
    fn load_text_view_strips_bom_and_rejects_bad_utf8_and_oversized() {
        let dir = scratch("text");
        let ok = dir.join("ok.txt");
        std::fs::write(&ok, b"\xEF\xBB\xBFhello\r\nworld").unwrap();
        assert_eq!(load_text_view(&ok).unwrap(), "hello\r\nworld");

        let bad = dir.join("bad.txt");
        std::fs::write(&bad, [0x66, 0xFF, 0xFE, 0x67]).unwrap();
        assert_eq!(load_text_view(&bad), Err(ViewerError::NotUtf8));

        let big = dir.join("big.txt");
        std::fs::write(&big, vec![b'a'; TEXT_VIEW_MAX_BYTES + 1]).unwrap();
        assert_eq!(
            load_text_view(&big),
            Err(ViewerError::TooLarge {
                limit: TEXT_VIEW_MAX_BYTES
            })
        );

        let missing = dir.join("missing.txt");
        assert!(matches!(load_text_view(&missing), Err(ViewerError::Io(_))));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn image_bytes_loader_reads_small_files_and_reports_missing() {
        let dir = scratch("image");
        let small = dir.join("small.png");
        std::fs::write(&small, b"xyz").unwrap();
        assert_eq!(load_image_view_bytes(&small).unwrap(), b"xyz");
        assert!(matches!(
            load_image_view_bytes(&dir.join("missing.png")),
            Err(ViewerError::Io(_))
        ));
        std::fs::remove_dir_all(&dir).ok();
    }
}
