//! 图片字节解码（Phase-18 从 app `preview/md_image/decode.rs` 迁入）：PNG/JPEG/WebP 经
//! `RasterCodec`（UI 适配器实现）、GIF 首帧/多帧（`gif`）、SVG 完整光栅（`resvg`）、
//! data URL 与本地文件读取。零 UI/零 cpui。

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use crate::ports::RasterCodec;

use super::RasterFormat;
mod scaled;
use super::gif::{GifAnimation, GifFrame};
use super::svg;
use super::{ImageContent, ImageError, RasterImage};
use scaled::{decode_large_jpeg_scaled, decode_large_png_scaled};

/// base64 解码（忽略空白；缺省补 `=`；遇到非法字符返回 None）。
pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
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
pub enum ScaleTo {
    Width(u32),
    Edge(u32),
}

/// 解码线程回传的中间结果：不含 `Rc`（`Send`），UI 线程经 [`Self::into_content`] 包装。
/// Clone 廉价（位图缓冲为 `Arc` 共享；双宿主注入同一结果时用，审计 35·20）。
#[derive(Clone)]
pub enum DecodedImage {
    Bitmap(RasterImage),
    Gif {
        width: u32,
        height: u32,
        frames: Vec<GifFrame>,
        total_bytes: usize,
    },
}

impl DecodedImage {
    pub fn into_content(self) -> ImageContent {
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
        }
    }
}

/// 解码后常驻位图的像素封顶（8M px = 32 MiB）：极端 DPI / 长图下防单张失控。
const MAX_DECODED_PIXELS: u64 = 8_000_000;

/// 计算目标像素尺寸：无需缩放返回 None。
pub(super) fn target_dims(width: u32, height: u32, limit: Option<ScaleTo>) -> Option<(u32, u32)> {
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
pub(super) fn downscale_rgba(
    src: &[u8],
    width: usize,
    height: usize,
    tw: usize,
    th: usize,
) -> Vec<u8> {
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

/// 把已解码 `RasterImage` 按限制缩小（保留原图逻辑尺寸）。
fn raster_from_image(image: RasterImage, limit: Option<ScaleTo>) -> RasterImage {
    let (w, h) = image.pixel_size();
    if let Some((tw, th)) = target_dims(w, h, limit) {
        let scaled = downscale_rgba(
            image.pixels(),
            w as usize,
            h as usize,
            tw as usize,
            th as usize,
        );
        let (lw, lh) = image.size();
        if let Some(scaled) = RasterImage::from_parts(
            Arc::<[u8]>::from(scaled),
            tw,
            th,
            lw.round() as u32,
            lh.round() as u32,
        ) {
            return scaled;
        }
    }
    image
}

/// 按魔数分派解码并可按目标尺寸缩小：PNG / JPEG / WebP / GIF / SVG 子集。
pub fn decode_bytes_scaled_raw(
    bytes: &[u8],
    limit: Option<ScaleTo>,
    codec: &dyn RasterCodec,
) -> Result<DecodedImage, ImageError> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        if let Some(result) = decode_large_png_scaled(bytes, limit) {
            return result.map(DecodedImage::Bitmap).map_err(ImageError::Decode);
        }
        return codec
            .decode(bytes, RasterFormat::Png)
            .map(|image| DecodedImage::Bitmap(raster_from_image(image, limit)))
            .map_err(ImageError::Decode);
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        if let Some(result) = decode_large_jpeg_scaled(bytes, limit) {
            return result.map(DecodedImage::Bitmap).map_err(ImageError::Decode);
        }
        return codec
            .decode(bytes, RasterFormat::Jpeg)
            .map(|image| {
                // 审计 40·4：cpui 的 JPEG 解码不应用 EXIF orientation（zune_jpeg 明文），
                // 手机竖拍照片需在缩放前转正——`ScaleTo` 目标尺寸按转正后的宽高算。
                let orientation = super::orientation::exif_orientation(bytes).unwrap_or(1);
                let upright = super::orientation::apply_orientation(image, orientation);
                DecodedImage::Bitmap(raster_from_image(upright, limit))
            })
            .map_err(ImageError::Decode);
    }
    if bytes.starts_with(b"GIF8") {
        return decode_gif(bytes, limit);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return codec
            .decode(bytes, RasterFormat::Webp)
            .map(|image| DecodedImage::Bitmap(raster_from_image(image, limit)))
            .map_err(ImageError::Decode);
    }
    let head = &bytes[..bytes.len().min(1024)];
    let head_text = String::from_utf8_lossy(head);
    let trimmed = head_text.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with("<svg")
        || trimmed.starts_with("<?xml")
        || trimmed.starts_with("<!--")
        || trimmed.starts_with("<!DOCTYPE svg")
    {
        return svg::render(bytes, limit)
            .map(DecodedImage::Bitmap)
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
        // 帧矩形钳到逻辑屏幕（审计 33·5）：损坏/构造文件可声明超界矩形，钳后
        // disposal 清除与合成写入都落在画布内；`frame_w` 保留原始行宽作 buffer
        // 源步长（钳制只影响绘制范围，不改变帧数据的行组织）。
        let frame_w = usize::from(frame.width);
        let left = usize::from(frame.left).min(width_usize);
        let top = usize::from(frame.top).min(height as usize);
        let fw = frame_w.min(width_usize.saturating_sub(left));
        let fh = usize::from(frame.height).min(height as usize - top);
        if frame.dispose == gif::DisposalMethod::Previous {
            previous = Some(canvas.clone());
        }
        let buffer = &frame.buffer;
        for row in 0..fh {
            for col in 0..fw {
                let source = (row * frame_w + col) * 4;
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
        let pixels: RasterImage = match target {
            Some((tw, th)) => {
                let scaled = downscale_rgba(
                    &canvas,
                    width_usize,
                    height as usize,
                    tw as usize,
                    th as usize,
                );
                RasterImage::from_parts(Arc::<[u8]>::from(scaled), tw, th, width, height)
                    .ok_or_else(|| ImageError::Decode("GIF frame size mismatch".into()))?
            }
            None => RasterImage::from_rgba(width, height, Arc::<[u8]>::from(canvas.clone()))
                .ok_or_else(|| ImageError::Decode("GIF frame size mismatch".into()))?,
        };
        frames.push(GifFrame { pixels, delay_ms });
        pending = Some((frame.dispose, left, top, fw, fh));
    }
    if frames.is_empty() {
        return Err(ImageError::Decode("GIF has no frames".into()));
    }
    if frames.len() == 1 {
        let frame = frames.pop().expect("one frame");
        return Ok(DecodedImage::Bitmap(frame.pixels));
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

/// 帧矩形清透明（Background disposal）。列范围钳到画布行内：损坏/构造的 GIF 可
/// 声明越出逻辑屏幕的帧矩形，不钳的话 `end` 会跨过行边界，把下一行开头一并清掉
/// （审计 33·5）；行范围同样钳到画布高。
fn clear_rect(canvas: &mut [u8], width: usize, left: usize, top: usize, fw: usize, fh: usize) {
    let x0 = left.min(width);
    let x1 = left.saturating_add(fw).min(width);
    if x0 >= x1 {
        return;
    }
    let rows = canvas.len() / (width * 4);
    for row in top.min(rows)..top.saturating_add(fh).min(rows) {
        let start = (row * width + x0) * 4;
        let end = (row * width + x1) * 4;
        canvas[start..end].fill(0);
    }
}

/// 解析 `data:` URL 并解码为可跨线程传递的原始结果（位图/SVG/GIF）。
pub fn decode_data_url_scaled_raw(
    url: &str,
    limit: Option<ScaleTo>,
    codec: &dyn RasterCodec,
) -> Result<DecodedImage, ImageError> {
    let trimmed = url.trim();
    let rest = if trimmed
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("data:"))
    {
        &trimmed[5..]
    } else {
        return Err(ImageError::Decode("not a data url".into()));
    };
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
    decode_bytes_scaled_raw(&bytes, limit, codec)
}

/// 解析 `data:` URL（base64 或 SVG 的非 base64 文本；位图按 `limit` 缩小）。
pub fn decode_data_url_scaled(
    url: &str,
    limit: Option<ScaleTo>,
    codec: &dyn RasterCodec,
) -> Result<ImageContent, ImageError> {
    decode_data_url_scaled_raw(url, limit, codec).map(DecodedImage::into_content)
}

/// 本地图片文件的读入上限（字节）；缩略图解码共用同一口径（审计 45·15）。
pub const LOCAL_IMAGE_MAX_BYTES: u64 = 64 * 1024 * 1024;

/// 体积闸门（与读入分离，便于单测超限分支而不必真造 64MB 文件）。
fn size_within_limit(size: u64) -> bool {
    size <= LOCAL_IMAGE_MAX_BYTES
}

/// 后台线程入口：读入并按 `limit` 缩小，返回不含 `Rc`、可跨线程的中间结果。
pub fn load_file_scaled_raw(
    path: &Path,
    limit: Option<ScaleTo>,
    codec: &dyn RasterCodec,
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
    decode_bytes_scaled_raw(&bytes, limit, codec)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ports::RasterCodec;

    /// 恒定失败的解码器：SVG 路径不经 codec,可测 data URL/缓存逻辑；位图路径
    /// 用来制造「解码失败」(供 cache.rs 错误负缓存测试引用)。
    pub(crate) struct NoCodec;
    impl RasterCodec for NoCodec {
        fn decode(&self, _bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
            Err("no codec".into())
        }
    }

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
    fn svg_data_url_decodes_into_raster_bitmap() {
        let base64 = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyMCIgaGVpZ2h0PSIxMCI+PHJlY3Qgd2lkdGg9IjEwIiBoZWlnaHQ9IjUiIGZpbGw9InJlZCIvPjwvc3ZnPg==";
        let url = format!("data:image/svg+xml;base64,{base64}");
        let content = decode_data_url_scaled(&url, None, &NoCodec).expect("svg");
        match content {
            ImageContent::Bitmap(raster) => {
                assert_eq!(raster.size(), (20.0, 10.0));
                assert!(raster.is_downscaled() || raster.pixel_size().0 >= 20);
            }
            _ => panic!("SVG should decode into a raster bitmap"),
        }
    }

    #[test]
    fn downscale_keeps_logical_size() {
        let pixels = [200u8, 100, 50, 255].repeat(8);
        let image = RasterImage::from_rgba(4, 2, Arc::<[u8]>::from(pixels)).expect("image");
        let scaled = raster_from_image(image, Some(ScaleTo::Width(2)));
        assert_eq!(scaled.size(), (4.0, 2.0));
        assert!(scaled.is_downscaled());
        assert_eq!(scaled.pixel_size(), (2, 1));
        assert_eq!(scaled.pixels(), &[200, 100, 50, 255, 200, 100, 50, 255]);
    }

    #[test]
    fn gif_data_url_decodes_first_frame() {
        let url = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
        let content = decode_data_url_scaled(url, None, &NoCodec).expect("gif");
        let ImageContent::Bitmap(bitmap) = content else {
            panic!("expected bitmap");
        };
        let (width, height) = bitmap.size();
        assert!(
            width > 0.0 && height > 0.0,
            "decoded gif size: {width}x{height}"
        );
    }

    /// 审计 33·5：帧矩形声明超出逻辑屏幕（left=2 + width=4 > 画布 4）时必须钳到
    /// 画布内——旧代码的合成把越界列绕写到下一行开头（帧 1 的 (row,0) 出现红色），
    /// disposal 清除也会污染下一行。钳后越界列被丢弃，行首保持透明。
    #[test]
    fn gif_frames_declared_past_the_canvas_are_clamped() {
        let mut data = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut data, 4, 4, &[]).expect("encoder");
            encoder.set_repeat(gif::Repeat::Infinite).ok();
            let mut red = vec![0u8; 64];
            for px in red.as_chunks_mut::<4>().0 {
                px.copy_from_slice(&[255, 0, 0, 255]);
            }
            let mut blue = vec![0u8; 64];
            for px in blue.as_chunks_mut::<4>().0 {
                px.copy_from_slice(&[0, 0, 255, 255]);
            }
            let mut first = gif::Frame::from_rgba_speed(4, 4, &mut red, 1);
            first.left = 2;
            first.dispose = gif::DisposalMethod::Keep;
            encoder.write_frame(&first).expect("frame 1");
            let mut second = gif::Frame::from_rgba_speed(4, 4, &mut blue, 1);
            second.left = 2;
            second.dispose = gif::DisposalMethod::Keep;
            encoder.write_frame(&second).expect("frame 2");
        }
        let DecodedImage::Gif { frames, .. } = decode_gif(&data, None).expect("gif") else {
            panic!("expected animation");
        };
        assert_eq!(frames.len(), 2);
        let at = |frame: &GifFrame, x: u32, y: u32| -> [u8; 4] {
            let (w, _) = frame.pixels.pixel_size();
            let offset = ((y * w + x) * 4) as usize;
            frame.pixels.pixels()[offset..offset + 4]
                .try_into()
                .expect("rgba")
        };
        // 帧 1：像素只落在钳制后的列 2、3；行首列 0 不得被越界列绕写污染。
        assert_eq!(at(&frames[0], 0, 1)[3], 0, "row start stays transparent");
        assert_eq!(
            at(&frames[0], 2, 1),
            [255, 0, 0, 255],
            "in-range column painted"
        );
        // 帧 2：Keep disposal 保住帧 1 画布，蓝色覆盖钳制后的列 2、3。
        assert_eq!(
            at(&frames[1], 2, 1),
            [0, 0, 255, 255],
            "frame 2 paints in range"
        );
        assert_eq!(
            at(&frames[1], 0, 1)[3],
            0,
            "row start stays transparent in frame 2"
        );
    }
}
