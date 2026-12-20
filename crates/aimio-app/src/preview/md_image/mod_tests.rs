use super::*;

fn tiny_bitmap() -> ImageContent {
    ImageContent::Bitmap(Raster::new(
        Bitmap::from_rgba(1, 1, vec![0, 0, 0, 255]).expect("bitmap"),
    ))
}

#[test]
fn raster_reports_original_size_for_layout_but_scaled_storage_bytes() {
    let small = Bitmap::from_rgba(2, 2, vec![0u8; 16]).expect("scaled pixels");
    let raster = Raster::from_parts(small, (100, 50));
    assert_eq!(raster.size(), (100.0, 50.0));
    assert!(raster.is_downscaled());
    assert_eq!(raster.byte_len(), 16);
    let content = ImageContent::Bitmap(raster);
    assert_eq!(content.size(), (100.0, 50.0));
    assert_eq!(content.bytes(), 16);
}

#[test]
fn tiny_bitmap_helper_stays_valid() {
    assert!(tiny_bitmap().bytes() > 0);
}

/// 回归：cpui 粗测 pass 的 available 是整窗宽（1400）而最终 pass 是正文列宽（820）；
/// 解码上限必须两遍一致，否则同一图按两套 max_px 解码、挤爆缓存并滚动反复重载。
#[test]
fn decode_width_is_stable_across_measure_and_final_passes() {
    assert_eq!(stable_content_width(1400.0, 820.0), 820.0);
    assert_eq!(stable_content_width(820.0, 820.0), 820.0);
    assert_eq!(stable_content_width(500.0, 820.0), 500.0);
    assert_eq!(stable_content_width(1400.0, 0.0), 1400.0);
    // 960px 封面图：粗测与最终 pass 都按 820 正文宽封顶 → 同一 key 1230。
    assert_eq!(decode_px(Some(960.0), 820.0, 820.0, 1.5), 1230);
    assert_eq!(decode_px(None, 820.0, 820.0, 1.5), 1230);
    // 表格单元格图片：按单元格内宽（如 244.6）计算，不受整窗宽影响。
    assert_eq!(decode_px(Some(244.6), 820.0, 244.6, 1.5), 367);
}
