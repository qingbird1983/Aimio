//! 缩略专用图片解码（Q-244 统一缩略图部门）：按目标宽封顶缩放，GIF 只取首帧。
//! 常规解码（动画全帧）仍在 `decode::decode_bytes_scaled_raw`，阅读/查看器不受影响。

use std::sync::Arc;

use crate::ports::RasterCodec;

use super::decode::{ScaleTo, decode_bytes_scaled_raw, downscale_rgba, target_dims};
use super::{DecodedImage, ImageError, RasterImage};

/// 缩略专用解码：按 `width` 封顶缩放；GIF 只取首帧（不合成/不保留全部帧，缩略只展示静态首帧）。
/// 其余格式与 [`decode_bytes_scaled_raw`] 同口径。
pub fn decode_thumb_scaled_raw(
    bytes: &[u8],
    width: u32,
    codec: &dyn RasterCodec,
) -> Result<RasterImage, ImageError> {
    if bytes.starts_with(b"GIF8") {
        return decode_gif_first_frame(bytes, Some(ScaleTo::Width(width)));
    }
    match decode_bytes_scaled_raw(bytes, Some(ScaleTo::Width(width)), codec)? {
        DecodedImage::Bitmap(raster) => Ok(raster),
        DecodedImage::Gif { frames, .. } => frames
            .into_iter()
            .next()
            .map(|frame| frame.pixels)
            .ok_or_else(|| ImageError::Decode("GIF has no frames".into())),
    }
}

/// 只解 GIF 首帧并合到逻辑画布（越界帧矩形钳到画布内，口径同 `decode_gif`）。
fn decode_gif_first_frame(bytes: &[u8], limit: Option<ScaleTo>) -> Result<RasterImage, ImageError> {
    const MAX_RGBA_BYTES: usize = 64 * 1024 * 1024;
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
    let Some(frame) = decoder
        .read_next_frame()
        .map_err(|error| ImageError::Decode(error.to_string()))?
    else {
        return Err(ImageError::Decode("GIF has no frames".into()));
    };
    let width_usize = width as usize;
    let frame_w = usize::from(frame.width);
    let left = usize::from(frame.left).min(width_usize);
    let top = usize::from(frame.top).min(height as usize);
    let fw = frame_w.min(width_usize.saturating_sub(left));
    let fh = usize::from(frame.height).min(height as usize - top);
    let mut canvas = vec![0u8; expected];
    for row in 0..fh {
        for col in 0..fw {
            let source = (row * frame_w + col) * 4;
            let target = ((top + row) * width_usize + (left + col)) * 4;
            if source + 3 < frame.buffer.len()
                && target + 3 < canvas.len()
                && frame.buffer[source + 3] != 0
            {
                canvas[target..target + 4].copy_from_slice(&frame.buffer[source..source + 4]);
            }
        }
    }
    match target_dims(width, height, limit) {
        Some((tw, th)) => {
            let scaled = downscale_rgba(
                &canvas,
                width_usize,
                height as usize,
                tw as usize,
                th as usize,
            );
            RasterImage::from_parts(Arc::<[u8]>::from(scaled), tw, th, width, height)
                .ok_or_else(|| ImageError::Decode("GIF frame size mismatch".into()))
        }
        None => RasterImage::from_rgba(width, height, Arc::<[u8]>::from(canvas))
            .ok_or_else(|| ImageError::Decode("GIF frame size mismatch".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 恒定失败的解码器：GIF 路径不经 codec（够测缩略首帧）。
    struct NoCodec;
    impl RasterCodec for NoCodec {
        fn decode(
            &self,
            _bytes: &[u8],
            _format: super::super::RasterFormat,
        ) -> Result<RasterImage, String> {
            Err("no codec".into())
        }
    }

    #[test]
    fn thumb_decode_gif_takes_first_frame_only_and_scales() {
        let mut data = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut data, 16, 16, &[]).expect("encoder");
            let mut red = vec![0u8; 16 * 16 * 4];
            for px in red.as_chunks_mut::<4>().0 {
                px.copy_from_slice(&[255, 0, 0, 255]);
            }
            let first = gif::Frame::from_rgba_speed(16, 16, &mut red, 1);
            encoder.write_frame(&first).expect("frame 1");
            let mut blue = vec![0u8; 16 * 16 * 4];
            for px in blue.as_chunks_mut::<4>().0 {
                px.copy_from_slice(&[0, 0, 255, 255]);
            }
            let second = gif::Frame::from_rgba_speed(16, 16, &mut blue, 1);
            encoder.write_frame(&second).expect("frame 2");
        }
        let image = decode_thumb_scaled_raw(&data, 8, &NoCodec).expect("gif thumb");
        assert_eq!(image.size(), (16.0, 16.0), "logical size kept");
        assert_eq!(image.pixel_size(), (8, 8), "scaled to thumb width");
        let px = &image.pixels()[..4];
        assert!(
            px[0] > 200 && px[2] < 60,
            "thumbnail takes the first frame (red): {px:?}"
        );
        // 常规解码仍返回多帧动画（阅读/查看器动画不受影响）。
        assert!(matches!(
            decode_bytes_scaled_raw(&data, None, &NoCodec),
            Ok(DecodedImage::Gif { frames, .. }) if frames.len() == 2
        ));
    }
}
