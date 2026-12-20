//! 阅读区偏好（字号 / 行距）范围收敛（Phase-12 M2a 从 `aimio-config` 迁入 L2 单一真源）。
//!
//! `aimio-config` 重导出本模块常量与函数，保持配置入口与排版推导同一口径。

/// 阅读区正文字号（DIP）：默认 16，范围 12–28，步进 1。
pub const READING_FONT_SIZE_MIN: u8 = 12;
pub const READING_FONT_SIZE_MAX: u8 = 28;
pub const READING_FONT_SIZE_DEFAULT: u8 = 16;

/// 阅读区正文行高比（行高 / 字号）：默认 26/16 = 1.625，范围 1.2–2.2，设置步进 0.1。
pub const READING_LINE_HEIGHT_MIN: f32 = 1.2;
pub const READING_LINE_HEIGHT_MAX: f32 = 2.2;
pub const READING_LINE_HEIGHT_DEFAULT: f32 = 26.0 / 16.0;

/// 阅读字号收敛到 12–28（手改越界值不落盘滞留）。
pub fn clamp_reading_font_size(size: u8) -> u8 {
    size.clamp(READING_FONT_SIZE_MIN, READING_FONT_SIZE_MAX)
}

/// 阅读行高比收敛到 1.2–2.2；非有限值回默认。
pub fn clamp_reading_line_height(line_height: f32) -> f32 {
    if line_height.is_finite() {
        line_height.clamp(READING_LINE_HEIGHT_MIN, READING_LINE_HEIGHT_MAX)
    } else {
        READING_LINE_HEIGHT_DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_preference_bounds_clamp() {
        assert_eq!(clamp_reading_font_size(1), READING_FONT_SIZE_MIN);
        assert_eq!(clamp_reading_font_size(99), READING_FONT_SIZE_MAX);
        assert_eq!(clamp_reading_font_size(16), 16);
        assert_eq!(clamp_reading_line_height(0.1), READING_LINE_HEIGHT_MIN);
        assert_eq!(clamp_reading_line_height(9.0), READING_LINE_HEIGHT_MAX);
        assert_eq!(
            clamp_reading_line_height(f32::NAN),
            READING_LINE_HEIGHT_DEFAULT
        );
    }
}
