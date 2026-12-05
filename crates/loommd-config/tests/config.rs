//! `loommd-config` 对外契约：默认值、往返、版本校验、缺字段补齐、目录创建。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use loommd_config::{
    BodyWidth, Config, ConfigError, FORMAT_VERSION, Language, ProviderConfig, ProviderKind,
    RAIL_OPACITY_DEFAULT, RAIL_OPACITY_MAX, RAIL_OPACITY_MIN, RECENT_LIMIT, RecentDocument,
    SIDEBAR_WIDTH_DEFAULT, SIDEBAR_WIDTH_MAX, SIDEBAR_WIDTH_MIN, Startup, Theme, default_path,
};

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "loommd-config-{}-{name}-{nanos}.json",
        std::process::id()
    ))
}

#[test]
fn missing_file_loads_defaults() {
    let config = Config::load(&temp_path("absent")).unwrap();

    assert_eq!(config, Config::default());
    assert_eq!(config.theme, Theme::Light);
    assert_eq!(config.language, Language::ZhCn);
    assert_eq!(config.version, FORMAT_VERSION);
}

#[test]
fn builtin_provider_presets_fill_endpoint_and_model() {
    for kind in [
        ProviderKind::DeepSeek,
        ProviderKind::OpenCodeGo,
        ProviderKind::ZhipuGlm,
    ] {
        let preset = kind.preset();
        assert!(preset.base_url.starts_with("https://"), "{kind:?}");
        assert!(!preset.model.is_empty(), "{kind:?}");
    }
    let custom = ProviderKind::Custom.preset();
    assert!(custom.base_url.is_empty() && custom.model.is_empty());
}

#[test]
fn config_round_trips_through_disk() {
    let path = temp_path("round-trip");
    let config = Config {
        version: FORMAT_VERSION,
        theme: Theme::Dark,
        language: Language::EnUs,
        provider: ProviderConfig {
            kind: ProviderKind::OpenCodeGo,
            base_url: Some("https://api.example.com/v1".to_owned()),
            model: Some("gpt-x".to_owned()),
            api_key: Some("secret".to_owned()),
            disable_reasoning: Some(true),
        },
        ..Config::default()
    };
    config.save(&path).unwrap();

    assert_eq!(Config::load(&path).unwrap(), config);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn save_creates_missing_parent_directory() {
    let path = temp_path("nested")
        .parent()
        .expect("temp dir")
        .join(format!("loommd-config-nested-{}", std::process::id()))
        .join("config.json");
    Config::default().save(&path).unwrap();

    assert!(path.exists());
    assert_eq!(Config::load(&path).unwrap(), Config::default());

    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn missing_fields_fall_back_to_defaults() {
    let path = temp_path("partial");
    std::fs::write(&path, r#"{"version":1,"theme":"dark"}"#).unwrap();

    let config = Config::load(&path).unwrap();

    assert_eq!(config.theme, Theme::Dark);
    assert_eq!(config.language, Language::ZhCn);
    assert_eq!(config.provider, ProviderConfig::default());
    // Q-012 新增字段：旧配置文件缺这三项时按默认值补齐（FORMAT_VERSION 不升）。
    assert_eq!(config.workspaces, Vec::<String>::new());
    assert_eq!(config.recent, Vec::<RecentDocument>::new());
    assert_eq!(config.startup, Startup::LastDocument);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn unknown_format_version_is_rejected() {
    let path = temp_path("version");
    std::fs::write(&path, r#"{"version":99}"#).unwrap();

    let error = Config::load(&path).unwrap_err();
    assert!(
        matches!(
            error,
            ConfigError::Version {
                found: 99,
                expected: FORMAT_VERSION
            }
        ),
        "{error}"
    );

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn corrupted_file_is_rejected() {
    let path = temp_path("corrupt");
    std::fs::write(&path, "{ not json").unwrap();

    let error = Config::load(&path).unwrap_err();
    assert!(matches!(error, ConfigError::Json(_)), "{error}");

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn theme_and_language_use_stable_literals() {
    let json = serde_json::to_string(&Config {
        theme: Theme::Dark,
        language: Language::EnUs,
        ..Config::default()
    })
    .unwrap();

    assert!(json.contains(r#""theme":"dark""#), "{json}");
    assert!(json.contains(r#""language":"en-US""#), "{json}");
}

#[test]
fn save_always_writes_the_current_format_version() {
    let path = temp_path("version-on-save");
    let stale = Config {
        version: 99,
        ..Config::default()
    };
    stale.save(&path).unwrap();

    assert_eq!(Config::load(&path).unwrap().version, FORMAT_VERSION);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn default_path_points_at_config_json() {
    // 环境变量缺失时返回 None；存在时必须是配置目录下的 config.json。
    if let Some(path) = default_path() {
        assert_eq!(path.file_name().unwrap(), "config.json");
    }
}

#[test]
fn remembered_documents_move_to_front_without_duplicates() {
    let mut config = Config::default();

    config.remember_document("a.md", 1);
    config.remember_document("b.md", 2);
    config.remember_document("a.md", 3);

    let paths: Vec<&str> = config
        .recent
        .iter()
        .map(|item| item.path.as_str())
        .collect();
    assert_eq!(paths, ["a.md", "b.md"]);
    assert_eq!(config.recent[0].opened_at, 3);
    assert_eq!(config.last_document().unwrap().path, "a.md");
}

#[test]
fn remembered_documents_are_capped() {
    let mut config = Config::default();

    for index in 0..RECENT_LIMIT + 5 {
        config.remember_document(&format!("doc-{index}.md"), index as u64);
    }

    assert_eq!(config.recent.len(), RECENT_LIMIT);
    // 最新在前：最后写入的那篇排在首位。
    assert_eq!(
        config.recent[0].path,
        format!("doc-{}.md", RECENT_LIMIT + 4)
    );
}

#[test]
fn workspaces_are_added_once_and_removed_by_path() {
    let mut config = Config::default();

    assert!(config.add_workspace("F:/docs"));
    assert!(!config.add_workspace("F:/docs"));
    assert!(config.add_workspace("F:/notes"));
    assert_eq!(config.workspaces, ["F:/docs", "F:/notes"]);

    assert!(config.remove_workspace("F:/docs"));
    assert!(!config.remove_workspace("F:/docs"));
    assert_eq!(config.workspaces, ["F:/notes"]);
}

#[test]
fn startup_uses_stable_literals() {
    let json = serde_json::to_string(&Config {
        startup: Startup::LastWorkspace,
        ..Config::default()
    })
    .unwrap();

    assert!(json.contains(r#""startup":"last_workspace""#), "{json}");
}

#[test]
fn rail_opacity_is_clamped_and_glass_can_be_turned_off() {
    let mut config = Config::default();
    assert!(config.rail_glass);
    assert_eq!(config.rail_opacity, RAIL_OPACITY_DEFAULT);
    assert!((config.rail_alpha() - 0.72).abs() < f32::EPSILON);

    config.set_rail_opacity(10);
    assert_eq!(config.rail_opacity, RAIL_OPACITY_MIN);
    assert!((config.rail_alpha() - 0.40).abs() < f32::EPSILON);

    config.set_rail_opacity(250);
    assert_eq!(config.rail_opacity, RAIL_OPACITY_MAX);
    assert!((config.rail_alpha() - 1.0).abs() < f32::EPSILON);

    config.set_rail_opacity(60);
    config.rail_glass = false;
    assert!((config.rail_alpha() - 1.0).abs() < f32::EPSILON);
}

#[test]
fn config_without_rail_fields_falls_back_to_defaults() {
    let json = r#"{"version":1,"theme":"dark","language":"zh-CN"}"#;
    let config: Config = serde_json::from_str(json).unwrap();

    assert!(config.rail_glass);
    assert_eq!(config.rail_opacity, RAIL_OPACITY_DEFAULT);
}

#[test]
fn rail_fields_round_trip_through_json() {
    let config = Config {
        rail_glass: false,
        rail_opacity: 55,
        ..Config::default()
    };
    let json = serde_json::to_string(&config).unwrap();
    assert!(json.contains(r#""rail_glass":false"#), "{json}");
    assert!(json.contains(r#""rail_opacity":55"#), "{json}");

    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(back, config);
}

#[test]
fn body_width_defaults_to_standard_and_uses_stable_literals() {
    // 缺字段（Q-019 之前写下的配置）按标准档补齐，不报错。
    let json = r#"{"version":1,"theme":"light","language":"zh-CN"}"#;
    let config: Config = serde_json::from_str(json).unwrap();
    assert_eq!(config.body_width, BodyWidth::Standard);

    // 三档字面量与 quiet-md 同名（standard / wide / full）。
    for (literal, width) in [
        ("standard", BodyWidth::Standard),
        ("wide", BodyWidth::Wide),
        ("full", BodyWidth::Full),
    ] {
        let json = format!(r#"{{"version":1,"body_width":"{literal}"}}"#);
        let parsed: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.body_width, width, "{literal}");
    }
}

#[test]
fn body_width_round_trips_through_json() {
    let config = Config {
        body_width: BodyWidth::Wide,
        ..Config::default()
    };
    let json = serde_json::to_string(&config).unwrap();
    assert!(json.contains(r#""body_width":"wide""#), "{json}");

    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(back, config);
}

#[test]
fn sidebar_width_defaults_to_280_and_survives_a_round_trip() {
    // 缺字段（Q-022 之前写下的配置）按 280 补齐，不报错。
    let json = r#"{"version":1,"theme":"light"}"#;
    let config: Config = serde_json::from_str(json).unwrap();
    assert_eq!(config.sidebar_width, SIDEBAR_WIDTH_DEFAULT);

    let config = Config {
        sidebar_width: 360,
        ..Config::default()
    };
    let json = serde_json::to_string(&config).unwrap();
    assert!(json.contains(r#""sidebar_width":360"#), "{json}");

    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(back, config);
}

#[test]
fn sidebar_width_read_from_disk_is_clamped_into_range() {
    // 手改配置写歪了：读进来按 240..=800 收一次，界面不会因为越界值破相。
    for (written, expected) in [
        (10, SIDEBAR_WIDTH_MIN),
        (SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MIN),
        (520, 520),
        (SIDEBAR_WIDTH_MAX, SIDEBAR_WIDTH_MAX),
        (4000, SIDEBAR_WIDTH_MAX),
    ] {
        let path = temp_path(&format!("clamp-{written}"));
        std::fs::write(
            &path,
            format!(r#"{{"version":1,"sidebar_width":{written}}}"#),
        )
        .unwrap();

        assert_eq!(
            Config::load(&path).unwrap().sidebar_width,
            expected,
            "{written}"
        );

        std::fs::remove_file(&path).unwrap();
    }
}
