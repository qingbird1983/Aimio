//! 阅读区偏好：字号 / 行距常量和范围收敛（Phase-6 W0）。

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
    use crate::{BodyWidth, Config, FORMAT_VERSION};

    #[test]
    fn reading_preferences_default_clamp_and_migrate_from_v6() {
        let config = Config::default();
        assert_eq!(config.reading_font_size, READING_FONT_SIZE_DEFAULT);
        assert_eq!(config.reading_line_height, READING_LINE_HEIGHT_DEFAULT);
        assert_eq!(config.body_width, BodyWidth::Standard);

        let dir = std::env::temp_dir().join(format!("aimio-config-reading-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("config.json");

        // v6 文件缺新字段：按默认补齐并迁成 v7 落盘。
        std::fs::write(&path, r#"{"version":6,"body_width":"wide"}"#).expect("seed config");
        let migrated = Config::load(&path).expect("load v6");
        assert_eq!(migrated.version, FORMAT_VERSION);
        assert_eq!(migrated.body_width, BodyWidth::Wide);
        assert_eq!(migrated.reading_font_size, READING_FONT_SIZE_DEFAULT);
        assert_eq!(migrated.reading_line_height, READING_LINE_HEIGHT_DEFAULT);
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read saved"))
                .expect("json");
        assert_eq!(saved["version"], FORMAT_VERSION);

        // 手改越界值在入口收敛。
        std::fs::write(
            &path,
            r#"{"version":7,"reading_font_size":99,"reading_line_height":9.0,"body_width":"narrow"}"#,
        )
        .expect("seed config");
        let clamped = Config::load(&path).expect("load v7");
        assert_eq!(clamped.reading_font_size, READING_FONT_SIZE_MAX);
        assert_eq!(clamped.reading_line_height, READING_LINE_HEIGHT_MAX);
        assert_eq!(clamped.body_width, BodyWidth::Narrow);

        std::fs::remove_dir_all(&dir).ok();
    }
}
