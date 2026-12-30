//! 大图（>16MP）目标尺寸缩放解码：PNG 流式逐行降采样 / JPEG DCT scale-to-fit
//! （审计 45·15；自 `decode.rs` 拆出守单文件 600 行门禁）。

use std::sync::Arc;

use super::{RasterImage, ScaleTo, raster_from_image, target_dims};

/// 大 PNG（解码像素超过 cpui PNG 64MB 上限 / 16MP）按目标尺寸流式降采样解码：
/// 逐行读取 + 面积均值累加到目标缓冲，避免整张全尺寸解码（审计 45·15）。
/// 小图返回 None，继续走 `RasterCodec` 原路径（保持测试桩与既有行为）。
pub(super) fn decode_large_png_scaled(
    bytes: &[u8],
    limit: Option<ScaleTo>,
) -> Option<Result<RasterImage, String>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = {
        let info = reader.info();
        (info.width as usize, info.height as usize)
    };
    if width == 0 || height == 0 || reader.info().interlaced {
        return None;
    }
    // cpui PNG 解码上限为 64MB 像素（16MP）；仅超过时走流式路径。
    if (width as u64) * (height as u64) * 4 <= 64 * 1024 * 1024 {
        return None;
    }
    let (tw, th) = target_dims(width as u32, height as u32, limit)?;
    let (tw, th) = (tw as usize, th as usize);
    let (color, depth) = reader.output_color_type();
    if depth != png::BitDepth::Eight {
        return None;
    }
    let channels = match color {
        png::ColorType::Grayscale => 1usize,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return None,
    };
    let mut x_ranges = Vec::with_capacity(tw);
    for tx in 0..tw {
        let x0 = tx * width / tw;
        let x1 = (((tx + 1) * width).div_ceil(tw)).max(x0 + 1).min(width);
        x_ranges.push((x0, x1));
    }
    let mut out = vec![0u8; tw * th * 4];
    // 每目标像素累计 [r*a, g*a, b*a, a, count]（与 downscale_rgba 预乘 alpha 同口径）。
    let mut acc = vec![[0u64; 5]; tw];
    let mut current_ty = 0usize;
    let mut rows_in_ty = 0u64;
    let mut row_index = 0usize;
    loop {
        let row = match reader.next_row() {
            Ok(Some(row)) => row,
            Ok(None) => break,
            Err(error) => return Some(Err(error.to_string())),
        };
        let data = row.data();
        if data.len() < width * channels {
            return Some(Err("PNG row truncated".into()));
        }
        let ty = row_index * th / height;
        if ty != current_ty {
            flush_scaled_row(&mut out, &acc, rows_in_ty, current_ty, tw);
            acc.fill([0; 5]);
            rows_in_ty = 0;
            current_ty = ty;
        }
        for (tx, &(x0, x1)) in x_ranges.iter().enumerate() {
            let sum = &mut acc[tx];
            for x in x0..x1 {
                let at = x * channels;
                let (r, g, b, a) = match channels {
                    1 => {
                        let gray = u64::from(data[at]);
                        (gray, gray, gray, 255)
                    }
                    2 => {
                        let gray = u64::from(data[at]);
                        (gray, gray, gray, u64::from(data[at + 1]))
                    }
                    3 => (
                        u64::from(data[at]),
                        u64::from(data[at + 1]),
                        u64::from(data[at + 2]),
                        255,
                    ),
                    _ => (
                        u64::from(data[at]),
                        u64::from(data[at + 1]),
                        u64::from(data[at + 2]),
                        u64::from(data[at + 3]),
                    ),
                };
                sum[0] += r * a;
                sum[1] += g * a;
                sum[2] += b * a;
                sum[3] += a;
                sum[4] += 1;
            }
        }
        rows_in_ty += 1;
        row_index += 1;
    }
    if row_index != height {
        return Some(Err("PNG rows missing".into()));
    }
    if rows_in_ty > 0 {
        flush_scaled_row(&mut out, &acc, rows_in_ty, current_ty, tw);
    }
    let raster = RasterImage::from_parts(
        Arc::<[u8]>::from(out),
        tw as u32,
        th as u32,
        width as u32,
        height as u32,
    )?;
    Some(Ok(raster))
}

fn flush_scaled_row(out: &mut [u8], acc: &[[u64; 5]], rows: u64, ty: usize, tw: usize) {
    if rows == 0 {
        return;
    }
    for (tx, sums) in acc.iter().take(tw).enumerate() {
        let sum_a = sums[3];
        let count = sums[4];
        if sum_a == 0 || count == 0 {
            continue;
        }
        let to = (ty * tw + tx) * 4;
        out[to] = (sums[0] / sum_a) as u8;
        out[to + 1] = (sums[1] / sum_a) as u8;
        out[to + 2] = (sums[2] / sum_a) as u8;
        out[to + 3] = (sum_a / count) as u8;
    }
}

/// 从候选 DCT 缩放档位中选面积最小且输出尺寸仍不小于目标的档位（粗→细）。
fn choose_jpeg_scale(
    coded: (usize, usize),
    target: (usize, usize),
) -> Option<zune_jpeg::JpegScale> {
    use zune_jpeg::JpegScale;
    const SCALES: [JpegScale; 7] = [
        JpegScale::Eighth,
        JpegScale::Quarter,
        JpegScale::ThreeEighths,
        JpegScale::Half,
        JpegScale::FiveEighths,
        JpegScale::ThreeQuarters,
        JpegScale::SevenEighths,
    ];
    for scale in SCALES {
        let num = scale.numerator() as u64;
        let den = scale.denominator() as u64;
        let sw = ((coded.0 as u64) * num).div_ceil(den);
        let sh = ((coded.1 as u64) * num).div_ceil(den);
        if sw >= target.0 as u64 && sh >= target.1 as u64 {
            return Some(scale);
        }
    }
    None
}

/// 大 JPEG（全尺寸解码超过 64MB 像素）按目标尺寸用 DCT scale-to-fit 解码，
/// 不再先全尺寸解码（审计 45·15：12000×8000 超过 cpui 256MB 上限直接失败）。
pub(super) fn decode_large_jpeg_scaled(
    bytes: &[u8],
    limit: Option<ScaleTo>,
) -> Option<Result<RasterImage, String>> {
    use zune_jpeg::JpegDecoder;
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let mut probe = JpegDecoder::new_with_options(ZCursor::new(bytes), DecoderOptions::default());
    if probe.decode_headers().is_err() {
        return None;
    }
    let info = probe.info()?;
    let coded_w = usize::from(info.width);
    let coded_h = usize::from(info.height);
    if coded_w == 0 || coded_h == 0 {
        return None;
    }
    // 全尺寸解码 ≤ 64MB（16MP）保持走 RasterCodec 原路径。
    if (coded_w as u64) * (coded_h as u64) * 4 <= 64 * 1024 * 1024 {
        return None;
    }
    let orientation = crate::media::image::orientation::exif_orientation(bytes).unwrap_or(1);
    let transpose = matches!(orientation, 6 | 8);
    let (upright_w, upright_h) = if transpose {
        (coded_h, coded_w)
    } else {
        (coded_w, coded_h)
    };
    let (tw, th) = target_dims(upright_w as u32, upright_h as u32, limit)?;
    let (coded_tw, coded_th) = if transpose {
        (th as usize, tw as usize)
    } else {
        (tw as usize, th as usize)
    };
    let scale = choose_jpeg_scale((coded_w, coded_h), (coded_tw, coded_th))?;
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .jpeg_set_scale(scale);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let rgba = match decoder.decode() {
        Ok(rgba) => rgba,
        Err(error) => return Some(Err(error.to_string())),
    };
    let num = scale.numerator() as u64;
    let den = scale.denominator() as u64;
    let sw = ((coded_w as u64) * num).div_ceil(den) as u32;
    let sh = ((coded_h as u64) * num).div_ceil(den) as u32;
    if rgba.len() != sw as usize * sh as usize * 4 {
        return Some(Err("JPEG scaled data does not match its size".into()));
    }
    let image = RasterImage::from_parts(
        Arc::<[u8]>::from(rgba),
        sw,
        sh,
        coded_w as u32,
        coded_h as u32,
    )?;
    let oriented = crate::media::image::orientation::apply_orientation(image, orientation);
    let (ow, oh) = oriented.pixel_size();
    let oriented = if orientation > 1 {
        // apply_orientation 经 `from_rgba` 重建会丢原逻辑尺寸：重置为转正后的原图逻辑尺寸。
        RasterImage::from_parts(
            oriented.pixel_arc(),
            ow,
            oh,
            upright_w as u32,
            upright_h as u32,
        )?
    } else {
        oriented
    };
    Some(Ok(raster_from_image(oriented, limit)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::image::DecodedImage;
    use crate::media::image::decode::decode_bytes_scaled_raw;
    use crate::media::image::decode::tests::NoCodec;

    #[test]
    fn large_png_streams_scaled_without_full_decode() {
        // 审计 45·15：超过 cpui PNG 64MB 像素上限的大图走逐行降采样（绕过 codec 也能解）。
        use std::io::Write;
        let (w, h) = (4096u32, 4100u32);
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, w, h);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("header");
            let mut stream = writer.stream_writer().expect("stream");
            let row = vec![200u8; w as usize * 4];
            for _ in 0..h {
                stream.write_all(&row).expect("row");
            }
            stream.finish().expect("finish");
        }
        let decoded = decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(64)), &NoCodec)
            .expect("large png decodes via streaming");
        let DecodedImage::Bitmap(raster) = decoded else {
            panic!("expected bitmap");
        };
        assert_eq!(raster.size(), (w as f32, h as f32), "logical size kept");
        assert_eq!(raster.pixel_size(), (64, 64));
        assert!(
            raster
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| *px == [200, 200, 200, 200]),
            "streamed rows average to the solid color"
        );
    }

    #[test]
    fn jpeg_scale_choice_uses_dct_steps_that_still_cover_target() {
        use zune_jpeg::JpegScale;
        // 12000×8000 按正文 820 宽：1/8 输出 1500×1000 已覆盖目标 → 选 1/8。
        assert_eq!(
            choose_jpeg_scale((12000, 8000), (820, 547)),
            Some(JpegScale::Eighth)
        );
        // lightbox 2000 长边：1/8 小于目标，1/4 的 3000×2000 覆盖。
        assert_eq!(
            choose_jpeg_scale((12000, 8000), (2000, 1333)),
            Some(JpegScale::Quarter)
        );
        // 目标与原图同大：没有缩减档位可用（退回 codec 全尺寸路径）。
        assert_eq!(choose_jpeg_scale((12000, 8000), (11990, 7993)), None);
    }
}
