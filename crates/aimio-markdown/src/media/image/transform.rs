//! 查看器静态位图旋转/翻转（Q-245）：90° 步进 + 水平/垂直翻转，纯像素重排。
//!
//! 变换顺序与 [`super::viewer::Orientation`] 一致：先顺时针旋转 `quarter_turns` 个 90°，
//! 再按 `flip_h`/`flip_v` 翻转。零 UI/零 IO。

use super::viewer::Orientation;

/// 对 RGBA8 像素应用旋转/翻转，返回 `(pixels, width, height)`。
/// 输入长度须为 `width*height*4`；不合法返回 `None`。
pub fn transform_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    orientation: Orientation,
) -> Option<(Vec<u8>, u32, u32)> {
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if width == 0 || height == 0 || rgba.len() != expected {
        return None;
    }
    let (sw, sh) = (width as usize, height as usize);
    if orientation.is_identity() {
        return Some((rgba.to_vec(), width, height));
    }
    let (dw, dh) = if orientation.swaps_axes() {
        (sh, sw)
    } else {
        (sw, sh)
    };
    let mut out = vec![0u8; rgba.len()];
    for y in 0..dh {
        for x in 0..dw {
            // 撤销翻转（在输出坐标系）。
            let fx = if orientation.flip_h { dw - 1 - x } else { x };
            let fy = if orientation.flip_v { dh - 1 - y } else { y };
            // 撤销旋转：输出 (fx, fy) → 源 (sx, sy)。
            let (sx, sy) = match orientation.quarter_turns % 4 {
                1 => (fy, dw - 1 - fx),
                2 => (dw - 1 - fx, dh - 1 - fy),
                3 => (dh - 1 - fy, fx),
                _ => (fx, fy),
            };
            let from = (sy * sw + sx) * 4;
            let to = (y * dw + x) * 4;
            out[to..to + 4].copy_from_slice(&rgba[from..from + 4]);
        }
    }
    Some((out, dw as u32, dh as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2×1 像素：A 红、B 蓝。
    fn two_pixels() -> Vec<u8> {
        vec![255, 0, 0, 255, 0, 0, 255, 255]
    }

    fn pixel(pixels: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        let at = (y * w + x) * 4;
        pixels[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn rotation_maps_corners_and_swaps_dimensions() {
        let a = [255, 0, 0, 255];
        let b = [0, 0, 255, 255];
        let o = Orientation {
            quarter_turns: 1,
            ..Default::default()
        };
        let (out, w, h) = transform_rgba(&two_pixels(), 2, 1, o).unwrap();
        // 顺时针 90°：A 在右上，B 在右下（竖排 1×2：上 B？）源 A 在左、B 在右；
        // 顺时针后 A 落在上方、B 落在下方。
        assert_eq!((w, h), (1, 2));
        assert_eq!(pixel(&out, 1, 0, 0), a);
        assert_eq!(pixel(&out, 1, 0, 1), b);

        let (out, w, h) = transform_rgba(
            &two_pixels(),
            2,
            1,
            Orientation {
                quarter_turns: 2,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(pixel(&out, 2, 0, 0), b);
        assert_eq!(pixel(&out, 2, 1, 0), a);

        let (out, w, h) = transform_rgba(
            &two_pixels(),
            2,
            1,
            Orientation {
                quarter_turns: 3,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!((w, h), (1, 2));
        assert_eq!(pixel(&out, 1, 0, 0), b);
        assert_eq!(pixel(&out, 1, 0, 1), a);
    }

    #[test]
    fn flips_mirror_axes_and_four_quarters_is_identity() {
        let a = [255, 0, 0, 255];
        let b = [0, 0, 255, 255];
        let (out, w, h) = transform_rgba(
            &two_pixels(),
            2,
            1,
            Orientation {
                flip_h: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(pixel(&out, 2, 0, 0), b);
        assert_eq!(pixel(&out, 2, 1, 0), a);

        // 四次顺时针回到原样。
        let mut o = Orientation::default();
        for _ in 0..4 {
            o = o.rotate_cw();
        }
        let (out, w, h) = transform_rgba(&two_pixels(), 2, 1, o).unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(out, two_pixels());

        // 非法长度拒绝。
        assert!(transform_rgba(&[0; 3], 2, 1, o).is_none());
        // 恒等变换直接复制。
        let (out, _, _) = transform_rgba(&two_pixels(), 2, 1, Orientation::default()).unwrap();
        assert_eq!(out, two_pixels());
    }
}
