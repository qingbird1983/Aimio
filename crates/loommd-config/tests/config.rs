//! `loommd-config` 对外契约：默认值、往返、版本校验、缺字段补齐、目录创建。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use loommd_config::{
    Config, ConfigError, FORMAT_VERSION, Language, ProviderConfig, Theme, default_path,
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
fn config_round_trips_through_disk() {
    let path = temp_path("round-trip");
    let config = Config {
        version: FORMAT_VERSION,
        theme: Theme::Dark,
        language: Language::EnUs,
        provider: ProviderConfig {
            base_url: Some("https://api.example.com/v1".to_owned()),
            model: Some("gpt-x".to_owned()),
            api_key: Some("secret".to_owned()),
            disable_reasoning: Some(true),
        },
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
