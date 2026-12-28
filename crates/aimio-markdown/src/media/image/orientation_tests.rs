//! EXIF 方向读取与像素旋转测试（审计 40·4）。

use super::*;

fn jpeg_with_exif(tiff: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
    let size = 6 + tiff.len() + 2; // 段长度含自身 2 字节
    out.push((size >> 8) as u8);
    out.push((size & 0xFF) as u8);
    out.extend_from_slice(b"Exif\0\0");
    out.extend_from_slice(tiff);
    out.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02]); // SOS 结束段结构
    out
}

fn tiff(little: bool, orientation: Option<u16>) -> Vec<u8> {
    let u16_at = |value: u16| -> [u8; 2] {
        if little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    };
    let u32_at = |value: u32| -> [u8; 4] {
        if little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    };
    let mut out = Vec::new();
    out.extend_from_slice(if little { b"II" } else { b"MM" });
    out.extend_from_slice(&u16_at(42));
    out.extend_from_slice(&u32_at(8)); // IFD0 偏移
    match orientation {
        Some(value) => {
            out.extend_from_slice(&u16_at(1)); // 条目数
            out.extend_from_slice(&u16_at(0x0112)); // tag
            out.extend_from_slice(&u16_at(3)); // SHORT
            out.extend_from_slice(&u32_at(1)); // count
            out.extend_from_slice(&u16_at(value)); // 值内嵌
            out.extend_from_slice(&[0, 0]); // 值字段后 2 字节
            out.extend_from_slice(&u32_at(0)); // 下一 IFD = 0
        }
        None => {
            out.extend_from_slice(&u16_at(0));
            out.extend_from_slice(&u32_at(0));
        }
    }
    out
}

#[test]
fn exif_orientation_reads_embedded_short_value() {
    let bytes = jpeg_with_exif(&tiff(true, Some(6)));
    assert_eq!(exif_orientation(&bytes), Some(6));
    let bytes = jpeg_with_exif(&tiff(false, Some(8)));
    assert_eq!(exif_orientation(&bytes), Some(8));
}

#[test]
fn exif_orientation_handles_non_exif_or_missing() {
    assert_eq!(exif_orientation(&jpeg_with_exif(&tiff(true, None))), None);
    assert_eq!(exif_orientation(b"\xFF\xD8\xFF\xE0broken"), None);
    assert_eq!(exif_orientation(b"not jpeg"), None);
    assert_eq!(exif_orientation(&[]), None);
}

#[test]
fn exif_orientation_walks_past_other_segments() {
    let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46]; // APP0 JFIF 头两字节
    bytes.extend_from_slice(&jpeg_with_exif(&tiff(true, Some(3)))[2..]);
    assert_eq!(exif_orientation(&bytes), Some(3));
}

/// 2×1 位图：左红右蓝。各 orientation 的转正结果。
fn two_pixels() -> RasterImage {
    let mut px = Vec::new();
    px.extend_from_slice(&[255, 0, 0, 255]); // (0,0) 红
    px.extend_from_slice(&[0, 0, 255, 255]); // (1,0) 蓝
    RasterImage::from_rgba(2, 1, std::sync::Arc::<[u8]>::from(px)).expect("raster")
}

fn pixel_at(image: &RasterImage, x: u32, y: u32) -> [u8; 4] {
    let (w, _) = image.pixel_size();
    let at = ((y * w + x) * 4) as usize;
    image.pixels()[at..at + 4].try_into().expect("rgba")
}

#[test]
fn orientation_1_and_unknown_return_image_unchanged() {
    let src = two_pixels();
    let out = apply_orientation(src.clone(), 1);
    assert_eq!(out.pixel_size(), (2, 1));
    let out = apply_orientation(src.clone(), 7); // transpose 类不支持，原样
    assert_eq!(out.pixel_size(), (2, 1));
    assert_eq!(pixel_at(&out, 0, 0), [255, 0, 0, 255]);
}

#[test]
fn orientation_6_rotates_90_clockwise_swapping_dimensions() {
    // 手机竖拍最常见：EXIF 6 = 原图左列是视觉顶部。左红右蓝 → 上红下蓝（宽 1 高 2）。
    let out = apply_orientation(two_pixels(), 6);
    assert_eq!(out.pixel_size(), (1, 2));
    assert_eq!(pixel_at(&out, 0, 0), [255, 0, 0, 255], "red on top");
    assert_eq!(pixel_at(&out, 0, 1), [0, 0, 255, 255], "blue below");
}

#[test]
fn orientation_8_rotates_90_counter_clockwise() {
    // EXIF 8 = 原图右列是视觉顶部。左红右蓝 → 上蓝下红。
    let out = apply_orientation(two_pixels(), 8);
    assert_eq!(out.pixel_size(), (1, 2));
    assert_eq!(pixel_at(&out, 0, 0), [0, 0, 255, 255], "blue on top");
    assert_eq!(pixel_at(&out, 0, 1), [255, 0, 0, 255], "red below");
}

#[test]
fn orientation_3_rotates_180() {
    let out = apply_orientation(two_pixels(), 3);
    assert_eq!(out.pixel_size(), (2, 1));
    assert_eq!(pixel_at(&out, 0, 0), [0, 0, 255, 255]);
    assert_eq!(pixel_at(&out, 1, 0), [255, 0, 0, 255]);
}

#[test]
fn orientation_2_mirrors_horizontally_and_4_vertically() {
    let out = apply_orientation(two_pixels(), 2);
    assert_eq!(pixel_at(&out, 0, 0), [0, 0, 255, 255], "blue left");
    let out = apply_orientation(two_pixels(), 4);
    assert_eq!(
        pixel_at(&out, 0, 0),
        [255, 0, 0, 255],
        "flip v keeps left pixel"
    );
}

/// 2×2 网格字母位图验证旋转保像素：a b / c d。
fn grid() -> RasterImage {
    let mut px = Vec::new();
    for ch in [10u8, 20, 30, 40] {
        px.extend_from_slice(&[ch, ch, ch, 255]);
    }
    RasterImage::from_rgba(2, 2, std::sync::Arc::<[u8]>::from(px)).expect("raster")
}

#[test]
fn clockwise_rotation_maps_corners_correctly() {
    // a(0,0) b(1,0) / c(0,1) d(1,1) → 顺时针：c a / d b。
    let out = apply_orientation(grid(), 6);
    assert_eq!(pixel_at(&out, 0, 0), [30, 30, 30, 255], "c");
    assert_eq!(pixel_at(&out, 1, 0), [10, 10, 10, 255], "a");
    assert_eq!(pixel_at(&out, 0, 1), [40, 40, 40, 255], "d");
    assert_eq!(pixel_at(&out, 1, 1), [20, 20, 20, 255], "b");
}
