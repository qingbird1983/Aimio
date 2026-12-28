//! JPEG EXIF 方向（审计 40·4）：cpui 的 `Bitmap::from_jpeg`（zune_jpeg）明文不应用
//! metadata orientation，手机竖拍照片（orientation=6/8 最常见）像素数据是横的。
//! 这里手写最小 EXIF 读取（零新依赖）+ 纯像素旋转，在缩放前应用，
//! 使 `ScaleTo` 目标尺寸按转正后的宽高计算。

use std::sync::Arc;

use super::RasterImage;

/// 从 JPEG 字节读 EXIF orientation（tag 0x0112，IFD0）；无 EXIF / 损坏 / 越界返回 None。
/// 只扫头部段（APP1 通常在前几百字节），不扫描全文件。
pub fn exif_orientation(bytes: &[u8]) -> Option<u16> {
    // JPEG 段扫描：FFD8 后逐段走，找 APP1 (0xFFE1) 且负载以 "Exif\0\0" 开头。
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut at = 2usize;
        while at + 4 <= bytes.len() {
            if bytes[at] != 0xFF {
                break;
            }
            let marker = bytes[at + 1];
            // SOS (0xDA) 之后是熵编码数据，段结构结束；0x01/0xD0-0xD7 无长度字段。
            if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
                at += 2;
                continue;
            }
            if marker == 0xDA {
                break;
            }
            let size = usize::from(bytes[at + 2]) << 8 | usize::from(bytes[at + 3]);
            let payload = at + 4;
            if size < 2 || payload + size - 2 > bytes.len() {
                break;
            }
            let body = &bytes[payload..payload + size - 2];
            if marker == 0xE1 && body.starts_with(b"Exif\0\0") {
                return read_tiff_orientation(&body[6..]);
            }
            at = payload + size - 2;
        }
    }
    None
}

/// 解析 TIFF 头与 IFD0，返回 orientation 条目值（无 / 多值 / 非内嵌返回 None）。
fn read_tiff_orientation(tiff: &[u8]) -> Option<u16> {
    if tiff.len() < 8 {
        return None;
    }
    let little = match &tiff[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |at: usize| -> Option<u16> {
        let raw = tiff.get(at..at + 2)?;
        Some(if little {
            u16::from_le_bytes(raw.try_into().ok()?)
        } else {
            u16::from_be_bytes(raw.try_into().ok()?)
        })
    };
    let u32_at = |at: usize| -> Option<u32> {
        let raw = tiff.get(at..at + 4)?;
        Some(if little {
            u32::from_le_bytes(raw.try_into().ok()?)
        } else {
            u32::from_be_bytes(raw.try_into().ok()?)
        })
    };
    if u16_at(2)? != 42 {
        return None;
    }
    let mut ifd = usize::try_from(u32_at(4)?).ok()?;
    // 只查 IFD0（相机把 orientation 写在 IFD0）；限制迭代防构造文件循环。
    for _ in 0..2 {
        let count = usize::from(u16_at(ifd)?);
        if count > 512 || ifd + 2 + count * 12 > tiff.len() {
            return None;
        }
        for entry in 0..count {
            let at = ifd + 2 + entry * 12;
            if u16_at(at)? == 0x0112 {
                let kind = u16_at(at + 2)?;
                let n = u32_at(at + 4)?;
                // SHORT (3) 单值且内嵌在值字段前两字节。
                if kind == 3 && n == 1 {
                    return Some(if little {
                        u16::from_le_bytes(tiff[at + 8..at + 10].try_into().ok()?)
                    } else {
                        u16::from_be_bytes(tiff[at + 8..at + 10].try_into().ok()?)
                    });
                }
                return None;
            }
        }
        let next = u32_at(ifd + 2 + count * 12)?;
        if next == 0 {
            break;
        }
        ifd = usize::try_from(next).ok()?;
    }
    None
}

/// 按 EXIF orientation 转正位图（像素与逻辑尺寸；orientation 1 / 未知值原样返回）。
/// 支持最常见的 2/3/4/6/8；5/7（transpose 类，罕见）不支持，原样返回并留档。
pub fn apply_orientation(image: RasterImage, orientation: u16) -> RasterImage {
    match orientation {
        2 => flip(image, false),
        3 => rotate_180(image),
        4 => flip(image, true),
        6 => rotate_90(image, true),
        8 => rotate_90(image, false),
        _ => image,
    }
}

/// 水平 / 垂直镜像（尺寸不变）。
fn flip(image: RasterImage, vertical: bool) -> RasterImage {
    let (w, h) = image.pixel_size();
    let src = image.pixels();
    let mut out = vec![0u8; src.len()];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let (sx, sy) = if vertical {
                (x, h as usize - 1 - y)
            } else {
                (w as usize - 1 - x, y)
            };
            let from = (sy * w as usize + sx) * 4;
            let to = (y * w as usize + x) * 4;
            out[to..to + 4].copy_from_slice(&src[from..from + 4]);
        }
    }
    RasterImage::from_rgba(w, h, Arc::<[u8]>::from(out)).unwrap_or(image)
}

/// 旋转 180°（尺寸不变）。
fn rotate_180(image: RasterImage) -> RasterImage {
    let (w, h) = image.pixel_size();
    let src = image.pixels();
    let mut out = vec![0u8; src.len()];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let from = ((h as usize - 1 - y) * w as usize + (w as usize - 1 - x)) * 4;
            let to = (y * w as usize + x) * 4;
            out[to..to + 4].copy_from_slice(&src[from..from + 4]);
        }
    }
    RasterImage::from_rgba(w, h, Arc::<[u8]>::from(out)).unwrap_or(image)
}

/// 旋转 90°：`clockwise=true` 顺时针（EXIF 6，手机竖拍最常见），否则逆时针（EXIF 8）。
/// 像素宽高互换，逻辑尺寸随之互换。
fn rotate_90(image: RasterImage, clockwise: bool) -> RasterImage {
    let (w, h) = image.pixel_size();
    let src = image.pixels();
    let mut out = vec![0u8; src.len()];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let from = (y * w as usize + x) * 4;
            // 顺时针：原 (x,y) → 新 (h-1-y, x)；逆时针：原 (x,y) → 新 (y, w-1-x)。
            let (nx, ny) = if clockwise {
                (h as usize - 1 - y, x)
            } else {
                (y, w as usize - 1 - x)
            };
            let to = (ny * h as usize + nx) * 4;
            out[to..to + 4].copy_from_slice(&src[from..from + 4]);
        }
    }
    RasterImage::from_rgba(h, w, Arc::<[u8]>::from(out)).unwrap_or(image)
}

#[cfg(test)]
#[path = "orientation_tests.rs"]
mod orientation_tests;
