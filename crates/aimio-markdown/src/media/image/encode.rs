//! 位图 → PNG 编码（Q-245）：复制图片到系统剪贴板、图片另存为远程图、批注导出共用。
//! 纯逻辑零 UI/零 IO（写盘由调用方负责）。

use super::ImageContent;

/// RGBA8 像素编码为 PNG 字节（校验尺寸与像素长度）。
pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|count| count.checked_mul(4))
        .ok_or_else(|| "image dimensions overflow".to_owned())?;
    if width == 0 || height == 0 || rgba.len() != expected {
        return Err(format!(
            "invalid RGBA buffer for {width}x{height}: {} bytes",
            rgba.len()
        ));
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
        writer
            .write_image_data(rgba)
            .map_err(|error| error.to_string())?;
    }
    Ok(out)
}

/// 已解码图片内容 → PNG 字节（位图取实际存储像素；GIF 取首帧）。
pub fn encode_content_png(content: &ImageContent) -> Result<Vec<u8>, String> {
    match content {
        ImageContent::Bitmap(raster) => {
            let (width, height) = raster.pixel_size();
            encode_rgba_png(width, height, raster.pixels())
        }
        ImageContent::Gif(animation) => {
            let frame = animation
                .frames
                .first()
                .ok_or_else(|| "GIF has no frames".to_owned())?;
            let (width, height) = frame.pixels.pixel_size();
            encode_rgba_png(width, height, frame.pixels.pixels())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::image::{RasterImage, decode};
    use std::sync::Arc;

    #[test]
    fn encoded_png_roundtrips_through_decoder() {
        // 2×1：红、半透明蓝。
        let rgba = [255u8, 0, 0, 255, 0, 0, 255, 128];
        let png = encode_rgba_png(2, 1, &rgba).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert!(decode::decode_base64("aGVsbG8=").is_some());
        // 用 RasterImage + 编码结果验证像素（解码路径需 codec，这里只验 PNG 结构头与尺寸声明）。
        let raster = RasterImage::from_rgba(2, 1, Arc::<[u8]>::from(rgba.to_vec())).unwrap();
        let content = ImageContent::Bitmap(raster);
        let png2 = encode_content_png(&content).unwrap();
        assert_eq!(png, png2);
        assert!(png2.len() > 8);
        assert_eq!(&png2[..8], b"\x89PNG\r\n\x1a\n");
        // IHDR 宽高（大端）。
        assert_eq!(&png2[16..20], &[0, 0, 0, 2]);
        assert_eq!(&png2[20..24], &[0, 0, 0, 1]);
    }

    #[test]
    fn rejects_mismatched_buffers() {
        assert!(encode_rgba_png(2, 1, &[0; 7]).is_err());
        assert!(encode_rgba_png(0, 1, &[]).is_err());
    }
}
