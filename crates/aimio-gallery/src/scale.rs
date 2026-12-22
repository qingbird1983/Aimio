//! 缩略图缩放规格纯计算（字号/间距的 ReadingStyle 组装由 App 完成）。

/// 卡片缩略区宽度对应的渲染缩放比例：`area_w / page_width`，下限 0.01。
pub fn thumb_ratio(page_width: f32, area_w: f32) -> f32 {
    (area_w / page_width.max(1.)).max(0.01)
}

/// 缩放后的内容列宽（扣除左右页边距），下限 1。
pub fn thumb_content_width(area_w: f32, margin: f32) -> f32 {
    (area_w - margin * 2.).max(1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratio_and_content_width_clamp_to_safe_minimums() {
        assert!((thumb_ratio(868., 868.) - 1.0).abs() < 0.001);
        assert!((thumb_ratio(0., 100.) - 100.0).abs() < 0.001);
        assert_eq!(thumb_ratio(1000., 0.), 0.01);
        assert_eq!(thumb_content_width(100., 10.), 80.);
        assert_eq!(thumb_content_width(10., 10.), 1.);
    }
}
