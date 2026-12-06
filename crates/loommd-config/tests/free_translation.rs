//! config v6：模型基座与翻译功能配置的迁移与往返。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use loommd_config::{Config, FORMAT_VERSION, Features, TranslationEngine, TranslationSettings};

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
fn v3_config_moves_the_default_model_into_translation() {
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
    assert_eq!(config.features.translation.engine, TranslationEngine::Model);
    assert_eq!(
        config
            .features
            .translation
            .model
            .as_ref()
            .map(|item| item.model_id.as_str()),
        Some("deepseek-flash")
    );
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("\"translation\":") && text.contains("\"engine\": \"model\""),
        "迁移结果应写回翻译功能配置：{text}"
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
    assert_eq!(config.features.translation.engine, TranslationEngine::Free);
    assert_eq!(
        config.features.translation.free_source.as_deref(),
        Some("google")
    );

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn v5_reasoning_flag_moves_into_translation_without_touching_the_model() {
    let path = temp_path("migrate-v5-reasoning");
    std::fs::write(
        &path,
        r#"{
            "version": 5,
            "providers": [{
                "id": "deepseek",
                "name": "DeepSeek",
                "kind": "deep_seek",
                "base_url": "https://api.deepseek.com",
                "api_key": "sk-old",
                "models": [{
                    "id": "deepseek-flash",
                    "params": { "disable_reasoning": true }
                }]
            }],
            "translation_engine": "model",
            "default_model": { "provider_id": "deepseek", "model_id": "deepseek-flash" },
            "free_translation": "microsoft"
        }"#,
    )
    .unwrap();

    let config = Config::load(&path).unwrap();

    // 功能参数拿到旧模型上的值；模型基座本身仍保留该参数作为默认。
    assert_eq!(config.features.translation.disable_reasoning, Some(true));
    assert_eq!(
        config.providers[0].models[0].params.disable_reasoning,
        Some(true)
    );
    assert!(config.translation_disable_reasoning());

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn empty_v4_config_defaults_to_the_free_engine() {
    let path = temp_path("migrate-v4-empty");
    std::fs::write(&path, r#"{"version":4}"#).unwrap();

    let config = Config::load(&path).unwrap();

    assert_eq!(config.features.translation.engine, TranslationEngine::Free);
    assert_eq!(config.features.translation.free_source, None);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn features_round_trip_through_json() {
    let config = Config {
        features: Features {
            translation: TranslationSettings {
                engine: TranslationEngine::Free,
                free_source: Some("microsoft".to_owned()),
                disable_reasoning: Some(true),
                ..Default::default()
            },
        },
        ..Config::default()
    };
    let json = serde_json::to_string(&config).unwrap();
    assert!(json.contains(r#""translation":"#), "{json}");
    assert!(json.contains(r#""free_source":"microsoft""#), "{json}");
    assert!(json.contains(r#""disable_reasoning":true"#), "{json}");

    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(back, config);
}

#[test]
fn translation_reasoning_prefers_the_feature_over_the_model_default() {
    let mut config = Config::default();
    let mut model = loommd_config::ModelProfile::new("m");
    model.params.disable_reasoning = Some(true);
    config.upsert_provider(loommd_config::ProviderProfile {
        id: "p".to_owned(),
        name: "P".to_owned(),
        models: vec![model],
        ..Default::default()
    });
    config.set_translation_model("p", "m");

    assert!(config.translation_disable_reasoning());

    // 功能显式关掉思考 = false 覆盖模型默认 true。
    config.features.translation.disable_reasoning = Some(false);
    assert!(!config.translation_disable_reasoning());
}
