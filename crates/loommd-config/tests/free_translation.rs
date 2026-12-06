//! config v4：免费翻译源字段的迁移与往返。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use loommd_config::{Config, FORMAT_VERSION, TranslationEngine};

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "loommd-config-free-{}-{name}-{nanos}.json",
        std::process::id()
    ))
}

#[test]
fn v3_config_gains_an_empty_free_translation_and_keeps_the_model() {
    let path = temp_path("migrate-v3");
    std::fs::write(
        &path,
        r#"{
            "version": 3,
            "providers": [{
                "id": "deepseek",
                "name": "DeepSeek",
                "kind": "deep_seek",
                "base_url": "https://api.deepseek.com",
                "api_key": "sk-old",
                "models": [{ "id": "deepseek-flash" }]
            }],
            "default_model": { "provider_id": "deepseek", "model_id": "deepseek-flash" }
        }"#,
    )
    .unwrap();

    let config = Config::load(&path).unwrap();

    assert_eq!(config.version, FORMAT_VERSION);
    assert_eq!(config.free_translation, None);
    // 有默认模型的老配置迁移后仍走模型。
    assert_eq!(config.translation_engine, TranslationEngine::Model);
    assert_eq!(
        config
            .default_model
            .as_ref()
            .map(|item| item.model_id.as_str()),
        Some("deepseek-flash")
    );
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("\"translation_engine\": \"model\""),
        "迁移结果应写回引擎：{text}"
    );

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn v4_free_translation_migrates_to_the_free_engine() {
    let path = temp_path("migrate-v4-free");
    std::fs::write(
        &path,
        r#"{
            "version": 4,
            "providers": [],
            "default_model": null,
            "free_translation": "google"
        }"#,
    )
    .unwrap();

    let config = Config::load(&path).unwrap();

    assert_eq!(config.version, FORMAT_VERSION);
    assert_eq!(config.translation_engine, TranslationEngine::Free);
    assert_eq!(config.free_translation.as_deref(), Some("google"));

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn empty_v4_config_defaults_to_the_free_engine() {
    let path = temp_path("migrate-v4-empty");
    std::fs::write(&path, r#"{"version":4}"#).unwrap();

    let config = Config::load(&path).unwrap();

    assert_eq!(config.translation_engine, TranslationEngine::Free);
    assert_eq!(config.free_translation, None);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn free_translation_round_trips_through_json() {
    let config = Config {
        translation_engine: TranslationEngine::Free,
        free_translation: Some("microsoft".to_owned()),
        ..Config::default()
    };
    let json = serde_json::to_string(&config).unwrap();
    assert!(json.contains(r#""free_translation":"microsoft""#), "{json}");
    assert!(json.contains(r#""translation_engine":"free""#), "{json}");

    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(back, config);
}
