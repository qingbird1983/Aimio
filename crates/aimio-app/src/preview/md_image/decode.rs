//! 图片字节解码（Phase-3 W3）：PNG/JPEG/WebP（cpui Bitmap）、GIF 首帧（`gif`）、
//! SVG 子集（`svg::parse`）、data URL 与本地文件读取。

use std::path::Path;
use std::rc::Rc;

use cpui::Bitmap;

use super::gif::{GifAnimation, GifFrame};
use super::svg;
use super::{ImageContent, ImageError, Raster};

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

/// 解码缩放限制：`Width` 供正文/缩略图按显示宽度封顶，`Edge` 供 lightbox 按长边封顶。
#[derive(Clone, Copy)]
pub(crate) enum ScaleTo {
    Width(u32),
    Edge(u32),
}

/// 解码线程回传的中间结果：不含 `Rc`（`Send`），UI 线程经 [`Self::into_content`] 包装。
pub(crate) enum DecodedImage {
    Bitmap(Raster),
    Gif {
        width: u32,
        height: u32,
        frames: Vec<GifFrame>,
        total_bytes: usize,
    },
    Svg(svg::SvgDoc),
}

impl DecodedImage {
    pub(crate) fn into_content(self) -> ImageContent {
        match self {
            Self::Bitmap(raster) => ImageContent::Bitmap(raster),
            Self::Gif {
                width,
                height,
                frames,
                total_bytes,
            } => ImageContent::Gif(Rc::new(GifAnimation {
                width,
                height,
                frames,
                total_bytes,
            })),
            Self::Svg(doc) => ImageContent::Svg(Rc::new(doc)),
        }
    }
}

/// 解码后常驻位图的像素封顶（8M px = 32 MiB）：极端 DPI / 长图下防单张失控。
const MAX_DECODED_PIXELS: u64 = 8_000_000;

/// 计算目标像素尺寸：无需缩放返回 None。
fn target_dims(width: u32, height: u32, limit: Option<ScaleTo>) -> Option<(u32, u32)> {
    if width == 0 || height == 0 {
        return None;
    }
    let mut scale = 1.0f64;
    if let Some(limit) = limit {
        match limit {
            ScaleTo::Width(max_w) if width > max_w.max(1) => {
                scale = f64::from(max_w.max(1)) / f64::from(width);
            }
            ScaleTo::Edge(max_e) if width.max(height) > max_e.max(1) => {
                scale = f64::from(max_e.max(1)) / f64::from(width.max(height));
            }
            _ => {}
        }
    }
    let pixels = f64::from(width) * f64::from(height) * scale * scale;
    if pixels > MAX_DECODED_PIXELS as f64 {
        scale *= (MAX_DECODED_PIXELS as f64 / pixels).sqrt();
    }
    if scale >= 1.0 - f64::EPSILON {
        return None;
    }
    let tw = ((f64::from(width) * scale).round() as u64).clamp(1, u64::from(width)) as u32;
    let th = ((f64::from(height) * scale).round() as u64).clamp(1, u64::from(height)) as u32;
    Some((tw, th))
}

/// 面积均值缩小 RGBA（预乘 alpha 累加后还原）；`src` 须为 `width × height × 4`。
fn downscale_rgba(src: &[u8], width: usize, height: usize, tw: usize, th: usize) -> Vec<u8> {
    let mut out = vec![0u8; tw * th * 4];
    for dy in 0..th {
        let y0 = dy * height / th;
        let y1 = ((dy + 1) * height).div_ceil(th).max(y0 + 1).min(height);
        for dx in 0..tw {
            let x0 = dx * width / tw;
            let x1 = ((dx + 1) * width).div_ceil(tw).max(x0 + 1).min(width);
            let mut sum_a = 0u64;
            let mut sum_r = 0u64;
            let mut sum_g = 0u64;
            let mut sum_b = 0u64;
            let mut count = 0u64;
            for sy in y0..y1 {
                let row = sy * width * 4;
                for sx in x0..x1 {
                    let at = row + sx * 4;
                    let alpha = u64::from(src[at + 3]);
                    sum_r += u64::from(src[at]) * alpha;
                    sum_g += u64::from(src[at + 1]) * alpha;
                    sum_b += u64::from(src[at + 2]) * alpha;
                    sum_a += alpha;
                    count += 1;
                }
            }
            let to = (dy * tw + dx) * 4;
            if sum_a == 0 || count == 0 {
                continue;
            }
            out[to] = (sum_r / sum_a) as u8;
            out[to + 1] = (sum_g / sum_a) as u8;
            out[to + 2] = (sum_b / sum_a) as u8;
            out[to + 3] = (sum_a / count) as u8;
        }
    }
    out
}

/// 把已解码 `Bitmap` 按限制缩成 `Raster`（保留原图尺寸）。
fn raster_from_bitmap(bitmap: Bitmap, limit: Option<ScaleTo>) -> Raster {
    let (w, h) = bitmap.size();
    if let Some((tw, th)) = target_dims(w, h, limit)
        && let Some(scaled) = Bitmap::from_rgba(
            tw,
            th,
            downscale_rgba(
                bitmap.rgba(),
                w as usize,
                h as usize,
                tw as usize,
                th as usize,
            ),
        )
    {
        return Raster::from_parts(scaled, (w, h));
    }
    Raster::new(bitmap)
}

/// 按魔数分派解码并转为内容（测试/兼容入口；无缩放）。
#[cfg(test)]
pub(crate) fn decode_bytes(bytes: &[u8]) -> Result<ImageContent, ImageError> {
    decode_bytes_scaled_raw(bytes, None).map(DecodedImage::into_content)
}

/// 按魔数分派解码并可按目标尺寸缩小：PNG / JPEG / WebP / GIF / SVG 子集。
pub(crate) fn decode_bytes_scaled_raw(
    bytes: &[u8],
    limit: Option<ScaleTo>,
) -> Result<DecodedImage, ImageError> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Bitmap::from_png(bytes)
            .map(|bitmap| DecodedImage::Bitmap(raster_from_bitmap(bitmap, limit)))
            .map_err(|error| ImageError::Decode(error.to_string()));
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Bitmap::from_jpeg(bytes)
            .map(|bitmap| DecodedImage::Bitmap(raster_from_bitmap(bitmap, limit)))
            .map_err(|error| ImageError::Decode(error.to_string()));
    }
    if bytes.starts_with(b"GIF8") {
        return decode_gif(bytes, limit);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Bitmap::from_webp(bytes)
            .map(|bitmap| DecodedImage::Bitmap(raster_from_bitmap(bitmap, limit)))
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
            .map(DecodedImage::Svg)
            .map_err(ImageError::from_svg);
    }
    Err(ImageError::Decode("unknown image format".into()))
}

/// GIF 解码：单帧直接返回位图；多帧按整屏画布合成各帧（含 disposal），总字节封顶；
/// 帧按 `limit` 缩小后存储（`width/height` 仍保留原始画布尺寸供排版）。
fn decode_gif(bytes: &[u8], limit: Option<ScaleTo>) -> Result<DecodedImage, ImageError> {
    const MAX_RGBA_BYTES: usize = 64 * 1024 * 1024;
    const MAX_FRAMES: usize = 512;
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options
        .read_info(std::io::Cursor::new(bytes))
        .map_err(|error| ImageError::Decode(error.to_string()))?;
    let width = u32::from(decoder.width());
    let height = u32::from(decoder.height());
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| ImageError::Decode("GIF dimensions overflow".into()))?;
    if width == 0 || height == 0 || expected > MAX_RGBA_BYTES {
        return Err(ImageError::Decode("GIF frame is empty or too large".into()));
    }
    let width_usize = width as usize;
    let target = target_dims(width, height, limit);
    let mut canvas = vec![0u8; expected];
    let mut frames: Vec<GifFrame> = Vec::new();
    let mut previous: Option<Vec<u8>> = None;
    let mut pending: Option<(gif::DisposalMethod, usize, usize, usize, usize)> = None;
    loop {
        if let Some((dispose, left, top, fw, fh)) = pending.take() {
            match dispose {
                gif::DisposalMethod::Background => {
                    clear_rect(&mut canvas, width_usize, left, top, fw, fh);
                }
                gif::DisposalMethod::Previous => {
                    if let Some(saved) = previous.take() {
                        canvas = saved;
                    }
                }
                gif::DisposalMethod::Any | gif::DisposalMethod::Keep => {}
            }
        }
        let frame = decoder
            .read_next_frame()
            .map_err(|error| ImageError::Decode(error.to_string()))?;
        let Some(frame) = frame else { break };
        if frames.len() >= MAX_FRAMES
            || (frames.len() + 1).saturating_mul(expected) > MAX_RGBA_BYTES
        {
            break;
        }
        let left = usize::from(frame.left);
        let top = usize::from(frame.top);
        let fw = usize::from(frame.width);
        let fh = usize::from(frame.height);
        if frame.dispose == gif::DisposalMethod::Previous {
            previous = Some(canvas.clone());
        }
        let buffer = &frame.buffer;
        for row in 0..fh {
            for col in 0..fw {
                let source = (row * fw + col) * 4;
                let target = ((top + row) * width_usize + (left + col)) * 4;
                if source + 3 < buffer.len() && target + 3 < canvas.len() && buffer[source + 3] != 0
                {
                    canvas[target..target + 4].copy_from_slice(&buffer[source..source + 4]);
                }
            }
        }
        // GIF 延迟单位 1/100s；0 按浏览器惯例取 100ms，下限 20ms。
        let delay_ms = if frame.delay == 0 {
            100
        } else {
            frame.delay.saturating_mul(10).max(20)
        };
        let bitmap = match target {
            Some((tw, th)) => {
                let scaled = downscale_rgba(
                    &canvas,
                    width_usize,
                    height as usize,
                    tw as usize,
                    th as usize,
                );
                Bitmap::from_rgba(tw, th, scaled)
                    .ok_or_else(|| ImageError::Decode("GIF frame size mismatch".into()))?
            }
            None => Bitmap::from_rgba(width, height, canvas.clone())
                .ok_or_else(|| ImageError::Decode("GIF frame size mismatch".into()))?,
        };
        frames.push(GifFrame { bitmap, delay_ms });
        pending = Some((frame.dispose, left, top, fw, fh));
    }
    if frames.is_empty() {
        return Err(ImageError::Decode("GIF has no frames".into()));
    }
    if frames.len() == 1 {
        let frame = frames.pop().expect("one frame");
        return Ok(DecodedImage::Bitmap(Raster::from_parts(
            frame.bitmap,
            (width, height),
        )));
    }
    let frame_bytes = target.map_or(expected, |(tw, th)| tw as usize * th as usize * 4);
    let total_bytes = frames.len() * frame_bytes;
    Ok(DecodedImage::Gif {
        width,
        height,
        frames,
        total_bytes,
    })
}

fn clear_rect(canvas: &mut [u8], width: usize, left: usize, top: usize, fw: usize, fh: usize) {
    for row in top..top.saturating_add(fh) {
        let start = (row * width + left) * 4;
        let end = ((row * width + left + fw) * 4).min(canvas.len());
        if start < end {
            canvas[start..end].fill(0);
        }
    }
}

/// 解析 `data:` URL（base64 或 SVG 的非 base64 文本；测试用无缩放包装）。
#[cfg(test)]
pub(crate) fn decode_data_url(url: &str) -> Result<ImageContent, ImageError> {
    decode_data_url_scaled(url, None)
}

/// 同 [`decode_data_url`]，位图按 `limit` 缩小后返回。
pub(crate) fn decode_data_url_scaled(
    url: &str,
    limit: Option<ScaleTo>,
) -> Result<ImageContent, ImageError> {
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
    decode_bytes_scaled_raw(&bytes, limit).map(DecodedImage::into_content)
}

/// 本地图片文件的读入上限（字节）。远程图片有 20MB 闸门（`remote_image.rs`），
/// 本地路径此前无任何上限——误把视频/扫描件写成图片路径会全量读进内存（审计 13·23）。
const LOCAL_IMAGE_MAX_BYTES: u64 = 64 * 1024 * 1024;

/// 体积闸门（与读入分离，便于单测超限分支而不必真造 64MB 文件）。
fn size_within_limit(size: u64) -> bool {
    size <= LOCAL_IMAGE_MAX_BYTES
}

/// 后台线程入口：读入并按 `limit` 缩小，返回不含 `Rc`、可跨线程的中间结果。
pub(crate) fn load_file_scaled_raw(
    path: &Path,
    limit: Option<ScaleTo>,
) -> Result<DecodedImage, ImageError> {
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
    decode_bytes_scaled_raw(&bytes, limit)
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
            width > 0.0 && height > 0.0,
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
    fn bitmap_limit_shrinks_pixels_but_keeps_original_size() {
        // 4x2 纯红块：按宽 2 缩小后像素为 2x1，但布局尺寸仍为 4x2。
        let mut rgba = Vec::new();
        for _ in 0..8 {
            rgba.extend_from_slice(&[200, 100, 50, 255]);
        }
        let bitmap = Bitmap::from_rgba(4, 2, rgba).expect("bitmap");
        let raster = raster_from_bitmap(bitmap, Some(ScaleTo::Width(2)));
        assert_eq!(raster.size(), (4.0, 2.0));
        assert!(raster.is_downscaled());
        assert_eq!(raster.bitmap().size(), (2, 1));
        assert_eq!(
            raster.bitmap().rgba(),
            &[200, 100, 50, 255, 200, 100, 50, 255]
        );
    }

    #[test]
    fn edge_limit_and_pixel_cap_bound_target_dims() {
        assert_eq!(target_dims(40, 20, Some(ScaleTo::Edge(20))), Some((20, 10)));
        assert_eq!(target_dims(40, 20, Some(ScaleTo::Width(100))), None);
        // 即便没有宽度限制，超过 8M 像素也要缩到像素封顶以内。
        let (tw, th) = target_dims(4000, 3000, None).expect("pixel cap applies");
        assert!(u64::from(tw) * u64::from(th) <= MAX_DECODED_PIXELS);
        assert_eq!((tw, th), (3266, 2449));
    }

    #[test]
    fn gif_frames_shrink_and_keep_layout_size() {
        let bytes = {
            let mut bytes = Vec::new();
            {
                let mut encoder =
                    gif::Encoder::new(&mut bytes, 64, 64, &[255, 0, 0, 0, 255, 0]).expect("enc");
                for color in [0u8, 1u8] {
                    let frame = gif::Frame {
                        width: 64,
                        height: 64,
                        delay: 10,
                        buffer: std::borrow::Cow::Owned(vec![color; 64 * 64]),
                        ..Default::default()
                    };
                    encoder.write_frame(&frame).expect("frame");
                }
            }
            bytes
        };
        let content = decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(16)))
            .expect("decode")
            .into_content();
        assert_eq!(content.size(), (64.0, 64.0));
        let ImageContent::Gif(animation) = content else {
            panic!("expected animated gif");
        };
        assert_eq!(animation.frames.len(), 2);
        assert_eq!(animation.frames[0].bitmap.size(), (16, 16));
        assert_eq!(animation.total_bytes, 2 * 16 * 16 * 4);
        assert_eq!(animation.frames[0].bitmap.rgba()[..4], [255, 0, 0, 255]);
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
