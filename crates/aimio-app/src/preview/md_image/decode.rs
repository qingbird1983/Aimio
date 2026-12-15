//! 图片字节解码（Phase-3 W3）：PNG/JPEG/WebP（cpui Bitmap）、GIF 首帧（`gif`）、
//! SVG 子集（`svg::parse`）、data URL 与本地文件读取。

use std::path::Path;
use std::rc::Rc;

use cpui::Bitmap;

use super::svg;
use super::{ImageContent, ImageError};

/// base64 解码（忽略空白；缺省补 `=`；遇到非法字符返回 None）。
pub(crate) fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u8> {
        match byte {
            b'A'..=b'Z' => Some(byte - b'A'),
            b'a'..=b'z' => Some(byte - b'a' + 26),
            b'0'..=b'9' => Some(byte - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        if byte.is_ascii_whitespace() {
            continue;
        }
        let digit = value(byte)?;
        buffer = (buffer << 6) | digit as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

/// `%XX` 解码（data URL 非 base64 的 SVG 用；`+` 保持原样）。
fn percent_decode(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(value) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// 按魔数分派解码：PNG / JPEG / GIF 首帧 / WebP / SVG 子集。
pub(crate) fn decode_bytes(bytes: &[u8]) -> Result<ImageContent, ImageError> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Bitmap::from_png(bytes)
            .map(ImageContent::Bitmap)
            .map_err(|error| ImageError::Decode(error.to_string()));
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Bitmap::from_jpeg(bytes)
            .map(ImageContent::Bitmap)
            .map_err(|error| ImageError::Decode(error.to_string()));
    }
    if bytes.starts_with(b"GIF8") {
        return decode_gif(bytes).map(ImageContent::Bitmap);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Bitmap::from_webp(bytes)
            .map(ImageContent::Bitmap)
            .map_err(|error| ImageError::Decode(error.to_string()));
    }
    let head = &bytes[..bytes.len().min(1024)];
    let head_text = String::from_utf8_lossy(head);
    let trimmed = head_text.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with("<svg")
        || trimmed.starts_with("<?xml")
        || trimmed.starts_with("<!--")
        || trimmed.starts_with("<!DOCTYPE svg")
    {
        return svg::parse(bytes)
            .map(|doc| ImageContent::Svg(Rc::new(doc)))
            .map_err(ImageError::from_svg);
    }
    Err(ImageError::Decode("unknown image format".into()))
}

/// GIF 首帧：`gif::DecodeOptions` → RGBA → `Bitmap::from_rgba`（不播放动画）。
fn decode_gif(bytes: &[u8]) -> Result<Bitmap, ImageError> {
    const MAX_RGBA_BYTES: usize = 64 * 1024 * 1024;
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options
        .read_info(std::io::Cursor::new(bytes))
        .map_err(|error| ImageError::Decode(error.to_string()))?;
    let (width, height, rgba) = {
        let frame = decoder
            .read_next_frame()
            .map_err(|error| ImageError::Decode(error.to_string()))?
            .ok_or_else(|| ImageError::Decode("GIF has no frames".into()))?;
        (
            u32::from(frame.width),
            u32::from(frame.height),
            frame.buffer.to_vec(),
        )
    };
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| ImageError::Decode("GIF dimensions overflow".into()))?;
    if width == 0 || height == 0 || expected > MAX_RGBA_BYTES || rgba.len() != expected {
        return Err(ImageError::Decode("GIF frame is empty or too large".into()));
    }
    Bitmap::from_rgba(width, height, rgba)
        .ok_or_else(|| ImageError::Decode("GIF frame size mismatch".into()))
}

/// 解析 `data:` URL（base64 或 SVG 的非 base64 文本）。
pub(crate) fn decode_data_url(url: &str) -> Result<ImageContent, ImageError> {
    let rest = url
        .strip_prefix("data:")
        .ok_or_else(|| ImageError::Decode("not a data url".into()))?;
    let (meta, payload) = rest
        .split_once(',')
        .ok_or_else(|| ImageError::Decode("data url missing payload".into()))?;
    let mime = meta.split(';').next().unwrap_or("").trim();
    let bytes = if meta.to_ascii_lowercase().contains(";base64") {
        decode_base64(payload).ok_or_else(|| ImageError::Decode("invalid base64".into()))?
    } else if mime.eq_ignore_ascii_case("image/svg+xml") {
        percent_decode(payload)
    } else {
        return Err(ImageError::Decode("unsupported data url".into()));
    };
    decode_bytes(&bytes)
}

/// 本地图片文件的读入上限（字节）。远程图片有 20MB 闸门（`remote_image.rs`），
/// 本地路径此前无任何上限——误把视频/扫描件写成图片路径会全量读进内存（审计 13·23）。
const LOCAL_IMAGE_MAX_BYTES: u64 = 64 * 1024 * 1024;

/// 体积闸门（与读入分离，便于单测超限分支而不必真造 64MB 文件）。
fn size_within_limit(size: u64) -> bool {
    size <= LOCAL_IMAGE_MAX_BYTES
}

/// 读本地图片文件并按魔数解码（含 .gif / .svg；不依赖扩展名）。
/// 先查文件体积再读入：超限直接拒绝，不把大文件拖进内存。
pub(crate) fn load_file(path: &Path) -> Result<ImageContent, ImageError> {
    let size = std::fs::metadata(path)
        .map_err(|error| ImageError::Decode(error.to_string()))?
        .len();
    if !size_within_limit(size) {
        return Err(ImageError::Decode(format!(
            "local image exceeds the {}MB limit",
            LOCAL_IMAGE_MAX_BYTES / (1024 * 1024)
        )));
    }
    let bytes = std::fs::read(path).map_err(|error| ImageError::Decode(error.to_string()))?;
    decode_bytes(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::md_image::svg::SvgError;

    // 1x1 透明 GIF（与 xtask 样本同款）。
    const GIF_DATA_URL: &str =
        "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";

    #[test]
    fn base64_decodes_padded_and_unpadded_input() {
        assert_eq!(
            decode_base64("aGVsbG8=").as_deref(),
            Some(b"hello".as_slice())
        );
        assert_eq!(
            decode_base64("aGVsbG8").as_deref(),
            Some(b"hello".as_slice())
        );
        assert_eq!(decode_base64("8J+RjQ==").as_deref(), Some("👍".as_bytes()));
        assert!(decode_base64("not base64!").is_none());
    }

    #[test]
    fn gif_data_url_decodes_first_frame_to_bitmap() {
        let content = decode_data_url(GIF_DATA_URL).expect("gif");
        let ImageContent::Bitmap(bitmap) = content else {
            panic!("expected bitmap");
        };
        let (width, height) = bitmap.size();
        assert!(
            width >= 1 && height >= 1,
            "decoded gif size: {width}x{height}"
        );
    }

    #[test]
    fn svg_data_url_parses_into_svg_doc() {
        let base64 = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyMCIgaGVpZ2h0PSIxMCI+PHJlY3Qgd2lkdGg9IjEwIiBoZWlnaHQ9IjUiIGZpbGw9InJlZCIvPjwvc3ZnPg==";
        let url = format!("data:image/svg+xml;base64,{base64}");
        let content = decode_data_url(&url).expect("svg");
        assert!(matches!(content, ImageContent::Svg(_)));

        // 非 base64 的 SVG data URL（URL 编码）。
        let plain = "data:image/svg+xml,%3Csvg%20viewBox%3D%220%200%2010%2010%22%3E%3Crect%20width%3D%225%22%20height%3D%225%22/%3E%3C/svg%3E";
        let content = decode_data_url(plain).expect("plain svg");
        assert!(matches!(content, ImageContent::Svg(_)));
    }

    #[test]
    fn local_file_size_gate_rejects_over_limit() {
        // 审计 13·23:本地读入上限与远程 20MB 闸门同口径(此处 64MB)。与读入分离,
        // 不必真造 64MB 文件即可测超限分支。
        assert!(size_within_limit(0));
        assert!(size_within_limit(LOCAL_IMAGE_MAX_BYTES));
        assert!(!size_within_limit(LOCAL_IMAGE_MAX_BYTES + 1));
    }

    #[test]
    fn invalid_or_unsupported_data_urls_fail_with_reason() {
        // 非 base64 的 PNG data URL 不解码。
        assert!(matches!(
            decode_data_url("data:image/png,%89PNG"),
            Err(ImageError::Decode(_))
        ));
        // 子集外 SVG（<use>）带上特性原因。
        let svg = "data:image/svg+xml,%3Csvg%20viewBox%3D%220%200%2010%2010%22%3E%3Cuse%20href%3D%22%23a%22/%3E%3C/svg%3E";
        match decode_data_url(svg) {
            Err(ImageError::SvgUnsupported(feature)) => assert_eq!(feature, "<use>"),
            Err(other) => panic!("expected svg unsupported, got {other:?}"),
            Ok(_) => panic!("expected svg unsupported, got ok"),
        }
        assert!(matches!(
            decode_bytes(b"not an image"),
            Err(ImageError::Decode(_))
        ));
        // 直接验证 SvgError 到 ImageError 的转换。
        let error = ImageError::from_svg(SvgError::Unsupported("<use>".into()));
        assert!(matches!(error, ImageError::SvgUnsupported(feature) if feature == "<use>"));
    }
}
