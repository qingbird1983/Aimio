//! 阅读偏好与列宽映射（`BodyWidth → aimio_markdown::render::reading::ColumnWidth`）。
//! 阅读字号/行距/段落间距与列宽几何的单一真源在 `aimio-markdown::render::reading`；本模块只做配置枚举映射。

pub use aimio_markdown::render::reading::{
    ColumnWidth, NARROW, READING_FONT_SIZE_DEFAULT, READING_FONT_SIZE_LARGE, READING_FONT_SIZE_MAX,
    READING_FONT_SIZE_MIN, READING_FONT_SIZE_SMALL, READING_FONT_SIZE_XLARGE,
    READING_LINE_HEIGHT_COMPACT, READING_LINE_HEIGHT_DEFAULT, READING_LINE_HEIGHT_LOOSE,
    READING_LINE_HEIGHT_MAX, READING_LINE_HEIGHT_MIN, READING_PARAGRAPH_SPACING_COMPACT,
    READING_PARAGRAPH_SPACING_DEFAULT, READING_PARAGRAPH_SPACING_LOOSE,
    READING_PARAGRAPH_SPACING_MAX, READING_PARAGRAPH_SPACING_MIN, STANDARD, WIDE,
    clamp_reading_font_size, clamp_reading_line_height, clamp_reading_paragraph_spacing,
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
    use crate::{BodyWidth, Config, DefaultLayout, FORMAT_VERSION};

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
        assert_eq!(config.reading_font_size, 15);
        assert_eq!(config.reading_line_height, 1.4);
        assert_eq!(config.reading_paragraph_spacing, 8.);
        assert_eq!(config.default_layout, DefaultLayout::Preview);
        assert_eq!(config.body_width, BodyWidth::Standard);
        assert_eq!(
            (
                READING_FONT_SIZE_SMALL,
                READING_FONT_SIZE_DEFAULT,
                READING_FONT_SIZE_LARGE,
                READING_FONT_SIZE_XLARGE,
            ),
            (13, 15, 17, 19)
        );
        assert_eq!(
            (
                READING_LINE_HEIGHT_COMPACT,
                READING_LINE_HEIGHT_DEFAULT,
                READING_LINE_HEIGHT_LOOSE,
            ),
            (1.2, 1.4, 1.6)
        );
        assert_eq!(
            (
                READING_PARAGRAPH_SPACING_COMPACT,
                READING_PARAGRAPH_SPACING_DEFAULT,
                READING_PARAGRAPH_SPACING_LOOSE,
            ),
            (4., 8., 12.)
        );

        let dir = std::env::temp_dir().join(format!("aimio-config-reading-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("config.json");
        // v6 配置没有 body_width；升级后保留 body_width，阅读偏好按新默认。
        std::fs::write(&path, r#"{"version":6,"body_width":"wide"}"#).expect("seed config");
        let migrated = Config::load(&path).expect("load v6");
        assert_eq!(migrated.version, FORMAT_VERSION);
        assert_eq!(migrated.body_width, BodyWidth::Wide);
        assert_eq!(migrated.reading_font_size, READING_FONT_SIZE_DEFAULT);
        assert_eq!(migrated.reading_line_height, READING_LINE_HEIGHT_DEFAULT);
        assert_eq!(
            migrated.reading_paragraph_spacing,
            READING_PARAGRAPH_SPACING_DEFAULT
        );
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("parse");
        assert_eq!(saved["version"], FORMAT_VERSION);

        // v7 旧默认值（split / 16 / 1.625）迁到新默认（preview / 15 / 1.4）；自定义值保留。
        std::fs::write(
            &path,
            r#"{"version":7,"default_layout":"split","reading_font_size":16,"reading_line_height":1.625}"#,
        )
        .expect("seed v7 defaults");
        let migrated = Config::load(&path).expect("load v7 defaults");
        assert_eq!(migrated.default_layout, DefaultLayout::Preview);
        assert_eq!(migrated.reading_font_size, 15);
        assert_eq!(migrated.reading_line_height, 1.4);
        assert_eq!(migrated.reading_paragraph_spacing, 8.);
        std::fs::write(
            &path,
            r#"{"version":7,"default_layout":"source","reading_font_size":18,"reading_line_height":1.8}"#,
        )
        .expect("seed v7 custom");
        let custom = Config::load(&path).expect("load v7 custom");
        assert_eq!(custom.default_layout, DefaultLayout::Source);
        assert_eq!(custom.reading_font_size, 18);
        assert_eq!(custom.reading_line_height, 1.8);

        // 当前版本（v8）不迁移：16 / 1.625 / split 是合法自定义值，原样保留。
        std::fs::write(
            &path,
            format!(
                r#"{{"version":{},"default_layout":"split","reading_font_size":16,"reading_line_height":1.625}}"#,
                FORMAT_VERSION
            ),
        )
        .expect("seed v8");
        let v8 = Config::load(&path).expect("load v8");
        assert_eq!(v8.default_layout, DefaultLayout::Split);
        assert_eq!(v8.reading_font_size, 16);
        assert_eq!(v8.reading_line_height, 1.625);

        std::fs::write(
            &path,
            format!(
                r#"{{"version":{},"reading_font_size":99,"reading_line_height":9.0,"reading_paragraph_spacing":99,"body_width":"narrow"}}"#,
                FORMAT_VERSION
            ),
        )
        .expect("seed v8 clamp");
        let clamped = Config::load(&path).expect("load v8 clamp");
        assert_eq!(clamped.reading_font_size, READING_FONT_SIZE_MAX);
        assert_eq!(clamped.reading_line_height, READING_LINE_HEIGHT_MAX);
        assert_eq!(
            clamped.reading_paragraph_spacing,
            READING_PARAGRAPH_SPACING_MAX
        );
        assert_eq!(clamped.body_width, BodyWidth::Narrow);

        std::fs::remove_dir_all(&dir).ok();
    }
}
