//! 阅读偏好与列宽映射（`BodyWidth → aimio_markdown::render::reading::ColumnWidth`）。
//! 阅读字号/行距与列宽几何的单一真源在 `aimio-markdown::render::reading`；本模块只做配置枚举映射。

pub use aimio_markdown::render::reading::{
    ColumnWidth, NARROW, READING_FONT_SIZE_DEFAULT, READING_FONT_SIZE_MAX, READING_FONT_SIZE_MIN,
    READING_LINE_HEIGHT_DEFAULT, READING_LINE_HEIGHT_MAX, READING_LINE_HEIGHT_MIN, STANDARD, WIDE,
    clamp_reading_font_size, clamp_reading_line_height,
};

use crate::BodyWidth;

impl From<BodyWidth> for ColumnWidth {
    fn from(width: BodyWidth) -> Self {
        match width {
            BodyWidth::Narrow => Self::Narrow,
            BodyWidth::Standard => Self::Standard,
            BodyWidth::Wide => Self::Wide,
            BodyWidth::Full => Self::Full,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyWidth, Config, FORMAT_VERSION};

    #[test]
    fn body_width_maps_to_core_column_width() {
        assert_eq!(ColumnWidth::from(BodyWidth::Narrow), ColumnWidth::Narrow);
        assert_eq!(
            ColumnWidth::from(BodyWidth::Standard),
            ColumnWidth::Standard
        );
        assert_eq!(ColumnWidth::from(BodyWidth::Wide), ColumnWidth::Wide);
        assert_eq!(ColumnWidth::from(BodyWidth::Full), ColumnWidth::Full);
        assert_eq!(column_width_for(BodyWidth::Standard), Some(820.));
    }

    fn column_width_for(width: BodyWidth) -> Option<f32> {
        aimio_markdown::render::reading::column_width(width.into())
    }

    #[test]
    fn reading_preferences_default_clamp_and_migrate_from_v6() {
        let config = Config::default();
        assert_eq!(config.reading_font_size, READING_FONT_SIZE_DEFAULT);
        assert_eq!(config.reading_line_height, READING_LINE_HEIGHT_DEFAULT);
        assert_eq!(config.body_width, BodyWidth::Standard);

        let dir = std::env::temp_dir().join(format!("aimio-config-reading-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("config.json");
        // v6 配置没有 body_width；升级后 default 为宽档（旧版 reading.rs 测试的迁移口径）。
        std::fs::write(&path, r#"{"version":6,"body_width":"wide"}"#).expect("seed config");
        let migrated = Config::load(&path).expect("load v6");
        assert_eq!(migrated.version, FORMAT_VERSION);
        assert_eq!(migrated.body_width, BodyWidth::Wide);
        assert_eq!(migrated.reading_font_size, READING_FONT_SIZE_DEFAULT);
        assert_eq!(migrated.reading_line_height, READING_LINE_HEIGHT_DEFAULT);
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("parse");
        assert_eq!(saved["version"], FORMAT_VERSION);

        std::fs::write(
            &path,
            format!(
                r#"{{"version":{},"reading_font_size":99,"reading_line_height":9.0,"body_width":"narrow"}}"#,
                FORMAT_VERSION
            ),
        )
        .expect("seed v7");
        let clamped = Config::load(&path).expect("load v7");
        assert_eq!(clamped.reading_font_size, READING_FONT_SIZE_MAX);
        assert_eq!(clamped.reading_line_height, READING_LINE_HEIGHT_MAX);
        assert_eq!(clamped.body_width, BodyWidth::Narrow);

        std::fs::remove_dir_all(&dir).ok();
    }
}
