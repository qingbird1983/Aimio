//! 阅读区偏好（字号 / 行距）常量与范围收敛（Phase-6 W0；Phase-12 M2a 起单一真源在
//! `aimio-markdown::render::reading`，本模块重导出以保持配置入口与排版推导同口径）。

pub use aimio_markdown::render::reading::{
    READING_FONT_SIZE_DEFAULT, READING_FONT_SIZE_MAX, READING_FONT_SIZE_MIN,
    READING_LINE_HEIGHT_DEFAULT, READING_LINE_HEIGHT_MAX, READING_LINE_HEIGHT_MIN,
    clamp_reading_font_size, clamp_reading_line_height,
};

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

    #[test]
    fn show_markup_defaults_off_and_round_trips() {
        let config = Config::default();
        assert!(!config.show_markup, "markup hidden by default");

        let dir = std::env::temp_dir().join(format!("aimio-config-markup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("config.json");

        // 旧 v7 文件缺 `show_markup`：按默认关补齐，不升版本号。
        std::fs::write(&path, r#"{"version":7,"body_width":"wide"}"#).expect("seed config");
        let loaded = Config::load(&path).expect("load v7");
        assert!(!loaded.show_markup);

        let mut enabled = loaded.clone();
        enabled.show_markup = true;
        enabled.save(&path).expect("save");
        let reloaded = Config::load(&path).expect("reload");
        assert!(reloaded.show_markup);

        std::fs::remove_dir_all(&dir).ok();
    }
}
