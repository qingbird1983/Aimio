//! EXIF 方向端到端（审计 40·4）：真 JPEG fixture 经 CpuiCodec 的旋转链路。

use aimio_markdown::media::image::decode::DecodedImage;

use super::CpuiCodec;

/// 审计 40·4：EXIF orientation=6 的 JPEG（fixture 由 Pillow 生成，2×1 横拍传感器视图）
/// 经 CpuiCodec 解码后必须转正为 1×2 竖图（cpui 的 zune_jpeg 明文不应用 orientation）。
#[test]
fn exif_orientation_six_jpeg_decodes_upright() {
    let bytes = include_bytes!("../../tests/fixtures/exif6.jpg");
    let decoded =
        aimio_markdown::media::image::decode::decode_bytes_scaled_raw(bytes, None, &CpuiCodec)
            .expect("jpeg decodes");
    let DecodedImage::Bitmap(bitmap) = decoded else {
        panic!("expected bitmap");
    };
    assert_eq!(
        bitmap.pixel_size(),
        (1, 2),
        "portrait after orientation applied"
    );
    let at = |x: u32, y: u32| -> [u8; 4] {
        let offset = (y + x) * 4;
        bitmap.pixels()[offset as usize..offset as usize + 4]
            .try_into()
            .expect("rgba")
    };
    // 左红右蓝（传感器视图）顺时针转正 → 上红下蓝；JPEG q95 无子采样，通道关系稳定。
    let top = at(0, 0);
    let bottom = at(0, 1);
    assert!(top[0] > top[2], "top pixel reddish: {top:?}");
    assert!(bottom[2] > bottom[0], "bottom pixel bluish: {bottom:?}");
}

/// 同源无 EXIF 的 JPEG 不受影响：保持 2×1 横图。
#[test]
fn plain_jpeg_without_exif_stays_wide() {
    let bytes = include_bytes!("../../tests/fixtures/plain.jpg");
    let decoded =
        aimio_markdown::media::image::decode::decode_bytes_scaled_raw(bytes, None, &CpuiCodec)
            .expect("jpeg decodes");
    let DecodedImage::Bitmap(bitmap) = decoded else {
        panic!("expected bitmap");
    };
    assert_eq!(bitmap.pixel_size(), (2, 1), "no orientation: sensor layout");
}
