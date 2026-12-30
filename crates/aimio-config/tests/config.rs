//! `aimio-config` 对外契约：默认值、往返、版本校验、缺字段补齐、目录创建。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use aimio_config::{
    BodyWidth, Config, ConfigError, ContentFormat, FORMAT_VERSION, LocaleChoice, ModelProfile,
    ModelRef, ProviderKind, ProviderProfile, RAIL_OPACITY_DEFAULT, RAIL_OPACITY_MAX,
    RAIL_OPACITY_MIN, RECENT_LIMIT, RECENT_WORKSPACE_LIMIT, RecentDocument, RecentWorkspace,
    SIDEBAR_WIDTH_DEFAULT, SIDEBAR_WIDTH_MAX, SIDEBAR_WIDTH_MIN, Startup, Theme, default_path,
};
use aimio_i18n::Locale;

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "aimio-config-{}-{name}-{nanos}.json",
        std::process::id()
    ))
}

#[test]
fn missing_file_loads_defaults() {
    let config = Config::load(&temp_path("absent")).unwrap();

    assert_eq!(config, Config::default());
    assert_eq!(config.theme, Theme::System);
    assert_eq!(config.language, LocaleChoice::Auto);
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
fn v2_config_gains_model_parameters_and_enabled_flags() {
    let path = temp_path("migrate-v2");
    std::fs::write(
        &path,
        r#"{
            "version": 2,
            "providers": [{
                "id": "deepseek",
                "name": "DeepSeek",
                "kind": "deep_seek",
                "base_url": "https://api.deepseek.com",
                "protocol": "openai",
                "api_key": "sk-old",
                "models": [{
                    "id": "deepseek-flash",
                    "name": "deepseek-flash",
                    "params": { "disable_reasoning": true }
                }]
            }],
            "default_model": { "provider_id": "deepseek", "model_id": "deepseek-flash" }
        }"#,
    )
    .unwrap();

    let config = Config::load(&path).unwrap();

    assert_eq!(config.version, FORMAT_VERSION);
    let provider = &config.providers[0];
    assert!(provider.is_enabled());
    let model = &provider.models[0];
    assert!(model.is_enabled());
    assert_eq!(model.context_window, None);
    assert_eq!(model.max_output, None);
    assert!(model.reasoning.is_empty());
    assert_eq!(model.attachments, aimio_config::Attachments::default());
    assert_eq!(model.params.disable_reasoning, Some(true));

    // 迁移即落盘为当前版本。
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains(&format!("\"version\": {FORMAT_VERSION}")),
        "{text}"
    );

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn disabled_models_are_skipped_for_the_default_and_can_fall_back() {
    let mut config = Config::default();
    let mut disabled = ModelProfile::new("a-model");
    disabled.enabled = Some(false);
    config.upsert_provider(ProviderProfile {
        id: "a".to_owned(),
        name: "A".to_owned(),
        models: vec![disabled],
        ..ProviderProfile::default()
    });
    config.upsert_provider(ProviderProfile {
        id: "b".to_owned(),
        name: "B".to_owned(),
        models: vec![ModelProfile::new("b-model")],
        ..ProviderProfile::default()
    });

    // A 的唯一模型被禁用，默认落到 B。
    assert_eq!(
        config
            .features
            .translation
            .model
            .as_ref()
            .unwrap()
            .provider_id,
        "b"
    );
    assert!(!config.set_translation_model("a", "a-model"));
    assert!(config.set_translation_model("b", "b-model"));

    // 把 B 也禁用：默认引用失效，回退不到任何可用模型。
    config.providers[1].enabled = Some(false);
    assert!(config.ensure_translation_model());
    assert_eq!(config.features.translation.model, None);
}

#[test]
fn v1_single_provider_is_migrated_without_losing_settings() {
    let path = temp_path("migrate-v1");
    std::fs::write(
        &path,
        r#"{
            "version": 1,
            "theme": "dark",
            "provider": {
                "kind": "open_code_go",
                "base_url": "https://opencode.ai/zen/go/v1/",
                "model": "deepseek-v4-pro",
                "api_key": "sk-old",
                "disable_reasoning": true
            },
            "sidebar_width": 320
        }"#,
    )
    .unwrap();

    let config = Config::load(&path).unwrap();

    assert_eq!(config.version, FORMAT_VERSION);
    assert_eq!(config.theme, Theme::Dark);
    assert_eq!(config.sidebar_width, 320);
    assert_eq!(config.providers.len(), 1);
    let provider = &config.providers[0];
    assert_eq!(provider.id, "opencode-go");
    assert_eq!(provider.name, "OpenCode Go");
    assert_eq!(provider.base_url, "https://opencode.ai/zen/go/v1");
    assert_eq!(provider.api_key, "sk-old");
    assert_eq!(provider.models.len(), 1);
    assert_eq!(provider.models[0].id, "deepseek-v4-pro");
    assert_eq!(provider.models[0].params.disable_reasoning, Some(true));
    assert_eq!(
        config.features.translation.model,
        Some(ModelRef {
            provider_id: "opencode-go".to_owned(),
            model_id: "deepseek-v4-pro".to_owned(),
        })
    );
    // 旧缓存作用域只读回退只登记迁移出来的默认模型。
    assert_eq!(
        config.features.translation.legacy_scope_model,
        config.features.translation.model
    );

    // 迁移结果再存一次就是 v2，且内容稳定。
    config.save(&path).unwrap();
    assert_eq!(Config::load(&path).unwrap(), config);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn empty_v1_provider_does_not_create_a_phantom_instance() {
    let path = temp_path("migrate-empty");
    std::fs::write(&path, r#"{"version":1}"#).unwrap();

    let config = Config::load(&path).unwrap();

    assert!(config.providers.is_empty());
    assert_eq!(config.features.translation.model, None);
    assert_eq!(config.features.translation.legacy_scope_model, None);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn same_preset_can_be_added_twice_with_distinct_ids_and_names() {
    let mut config = Config::default();
    let first = ProviderProfile {
        id: "deepseek".to_owned(),
        name: "DeepSeek-1".to_owned(),
        kind: ProviderKind::DeepSeek,
        base_url: "https://api.deepseek.com".to_owned(),
        api_key: "key-a".to_owned(),
        models: vec![ModelProfile::new("deepseek-flash")],
        ..ProviderProfile::default()
    };
    config.upsert_provider(first);

    assert_eq!(
        config.next_provider_id(ProviderKind::DeepSeek),
        "deepseek-2"
    );
    assert_eq!(config.unique_provider_name("DeepSeek-1"), "DeepSeek-1 2");

    let second = ProviderProfile {
        id: config.next_provider_id(ProviderKind::DeepSeek),
        name: "DeepSeek-2".to_owned(),
        kind: ProviderKind::DeepSeek,
        base_url: "https://api.deepseek.com".to_owned(),
        api_key: "key-b".to_owned(),
        models: vec![ModelProfile::new("deepseek-flash")],
        ..ProviderProfile::default()
    };
    config.upsert_provider(second);

    assert_eq!(config.providers.len(), 2);
    assert_eq!(config.providers[0].api_key, "key-a");
    assert_eq!(config.providers[1].api_key, "key-b");
    // 第一个含模型的实例自动成为默认；第二个不抢。
    assert_eq!(
        config
            .features
            .translation
            .model
            .as_ref()
            .unwrap()
            .provider_id,
        "deepseek"
    );
}

#[test]
fn provider_names_are_unique_ignoring_case_and_spaces() {
    let mut config = Config::default();
    config.upsert_provider(ProviderProfile {
        id: "deepseek".to_owned(),
        name: "  DeepSeek  ".to_owned(),
        kind: ProviderKind::DeepSeek,
        ..ProviderProfile::default()
    });

    assert!(config.name_taken("deepseek", None));
    assert!(config.name_taken("  DEEPSEEK ", None));
    assert!(!config.name_taken("deepseek", Some("deepseek")));
    assert!(!config.name_taken("DeepSeek-2", None));
    assert!(!config.name_taken("", None));
}

#[test]
fn removing_the_default_provider_falls_back_to_another_model() {
    let mut config = Config::default();
    for (id, name) in [("deepseek", "DeepSeek-1"), ("deepseek-2", "DeepSeek-2")] {
        config.upsert_provider(ProviderProfile {
            id: id.to_owned(),
            name: name.to_owned(),
            kind: ProviderKind::DeepSeek,
            models: vec![ModelProfile::new("deepseek-flash")],
            ..ProviderProfile::default()
        });
    }
    assert_eq!(
        config
            .features
            .translation
            .model
            .as_ref()
            .unwrap()
            .provider_id,
        "deepseek"
    );

    assert!(config.remove_provider("deepseek"));
    assert_eq!(
        config
            .features
            .translation
            .model
            .as_ref()
            .unwrap()
            .provider_id,
        "deepseek-2"
    );

    assert!(config.remove_provider("deepseek-2"));
    assert_eq!(config.features.translation.model, None);
    assert!(!config.remove_provider("missing"));
}

#[test]
fn save_creates_missing_parent_directory() {
    let path = temp_path("nested")
        .parent()
        .expect("temp dir")
        .join(format!("aimio-config-nested-{}", std::process::id()))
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
    assert_eq!(config.language, LocaleChoice::Auto);
    assert!(config.providers.is_empty());
    assert_eq!(config.features.translation.model, None);
    // Q-012 新增字段：旧配置文件缺这三项时按默认值补齐（FORMAT_VERSION 不升）。
    assert_eq!(config.workspaces, Vec::<String>::new());
    assert_eq!(config.recent, Vec::<RecentDocument>::new());
    assert_eq!(config.startup, Startup::Home);
    // Q-068 并发段数：缺字段默认 3，越界值在读取侧钳到 1~8。
    assert_eq!(config.features.translation.concurrency, None);
    assert_eq!(config.translation_concurrency(), 3);
    let mut config = config;
    config.features.translation.concurrency = Some(99);
    assert_eq!(config.translation_concurrency(), 8);
    config.features.translation.concurrency = Some(0);
    assert_eq!(config.translation_concurrency(), 1);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn non_numeric_version_is_rejected_instead_of_silently_migrated() {
    // 发现 2：version 写成字符串（手改写坏的典型形态）时不得按 v1 静默迁移——
    // v1 迁移会丢掉 v1 结构之外的全部字段并立即覆盖写盘；必须报错让调用方备份坏文件。
    let path = temp_path("version-string");
    std::fs::write(&path, r#"{"version":"6","providers":[]}"#).unwrap();

    let error = Config::load(&path).unwrap_err();
    assert!(matches!(error, ConfigError::VersionNotANumber), "{error}");
    // load 自己不写盘：坏文件原样保留（改名备份是调用方 boot.rs 的职责）。
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        r#"{"version":"6","providers":[]}"#
    );

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn missing_version_field_is_still_migrated_as_v1() {
    // 回归保护：version 字段缺失的老文件仍按 v1 兜底迁移，不误伤。
    let path = temp_path("version-absent");
    std::fs::write(&path, r#"{"theme":"dark"}"#).unwrap();

    let config = Config::load(&path).unwrap();
    assert_eq!(config.theme, Theme::Dark);
    assert_eq!(config.version, FORMAT_VERSION);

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
        language: LocaleChoice::Fixed(Locale::EnUs),
        ..Config::default()
    })
    .unwrap();

    assert!(json.contains(r#""theme":"dark""#), "{json}");
    assert!(json.contains(r#""language":"en-US""#), "{json}");

    let system = serde_json::to_string(&Config {
        theme: Theme::System,
        ..Config::default()
    })
    .unwrap();
    assert!(system.contains(r#""theme":"system""#), "{system}");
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
fn startup_uses_stable_literals() {
    let json = serde_json::to_string(&Config {
        startup: Startup::Library,
        ..Config::default()
    })
    .unwrap();

    assert!(json.contains(r#""startup":"library""#), "{json}");
}

/// 手改配置写错一个枚举值 / 数值溢出只回退该字段,整份配置不再报废换默认
/// (审计 18·7:API key / 工作区 / 最近文档不因一个笔误「消失」)。
#[test]
fn a_bad_enum_value_degrades_that_field_instead_of_the_whole_config() {
    let dir = std::env::temp_dir().join("aimio-md-config-lenient");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("lenient.json");

    let mut good = Config {
        theme: Theme::Dark,
        rail_opacity: 88,
        workspaces: vec!["F:/docs".to_owned()],
        ..Config::default()
    };
    good.remember_document("F:/docs/doc.md", 1700000000);
    std::fs::write(&path, serde_json::to_string(&good).unwrap()).unwrap();

    // 逐个注入手改笔误:大写枚举、未知枚举、类型写错的枚举值、u8 溢出。
    // 每轮从干净基线重新生成,笔误之间互不污染。
    let baseline = serde_json::to_string(&good).unwrap();
    for broken in [
        r#""theme": "Dark""#,
        r#""theme": "midnight""#,
        // 审计 43·14:非字符串枚举值只降级该字段,不再报废整份配置。
        r#""theme": 5"#,
        r#""theme": null"#,
        r#""rail_opacity": 300"#,
    ] {
        let patched = match broken {
            s if s.starts_with("\"theme\"") => {
                let re = baseline.replace("\"theme\":\"dark\"", s);
                assert_ne!(re, baseline, "{s}");
                re
            }
            s => {
                let anchor = format!("\"rail_opacity\":{}", good.rail_opacity);
                let re = baseline.replace(&anchor, s);
                assert_ne!(re, baseline, "{s}");
                re
            }
        };
        std::fs::write(&path, patched).unwrap();

        let config = Config::load(&path).expect("a single bad value must not reject the config");
        assert_eq!(
            config.workspaces,
            ["F:/docs"],
            "{broken}: workspaces survive"
        );
        assert_eq!(config.recent.len(), 1, "{broken}: recent survives");
        assert!(config.rail_opacity >= 40 && config.rail_opacity <= 100);
        if broken.starts_with("\"rail_opacity\"") {
            assert_eq!(config.theme, Theme::Dark, "{broken}: theme survives");
        }
    }

    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&dir).unwrap();
}

#[test]
fn legacy_startup_literals_migrate_to_home() {
    for raw in [r#""last_document""#, r#""last_workspace""#, r#""empty""#] {
        assert_eq!(
            serde_json::from_str::<Startup>(raw).unwrap(),
            Startup::Home,
            "{raw}"
        );
    }
    assert_eq!(
        serde_json::from_str::<Startup>(r#""library""#).unwrap(),
        Startup::Library
    );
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

    // 四档字面量（Phase-6 W0 增窄档 narrow）。
    for (literal, width) in [
        ("narrow", BodyWidth::Narrow),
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

#[test]
fn reduce_motion_defaults_off_and_round_trips() {
    // 缺字段按默认关；显式 true 保存后读回保持。
    let path = temp_path("reduce-motion");
    std::fs::write(&path, r#"{"version":6}"#).unwrap();
    assert!(!Config::load(&path).unwrap().reduce_motion);

    let config = Config {
        reduce_motion: true,
        ..Config::default()
    };
    config.save(&path).unwrap();
    assert!(Config::load(&path).unwrap().reduce_motion);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn display_defaults_to_markdown_without_raising_the_format_version() {
    // 缺 display 字段：资料库默认只显示 .md；版本不升（仍按当前版本读取）。
    let path = temp_path("display-default");
    std::fs::write(&path, format!(r#"{{"version":{FORMAT_VERSION}}}"#)).unwrap();

    let config = Config::load(&path).unwrap();
    assert_eq!(config.display.library.formats, [ContentFormat::Md]);
    assert_eq!(config.version, FORMAT_VERSION);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn display_formats_skip_unknown_values_and_keep_empty_selection() {
    // 未知格式（未来版本写入 / 手改）逐项跳过，已知项保留；空数组保持为空（全不选）。
    let json = r#"{"version":7,"display":{"library":{"formats":["md","pdf","md"]}}}"#;
    let config: Config = serde_json::from_str(json).unwrap();
    assert_eq!(config.display.library.formats, [ContentFormat::Md]);

    let json = r#"{"version":7,"display":{"library":{"formats":[]}}}"#;
    let config: Config = serde_json::from_str(json).unwrap();
    assert!(config.display.library.formats.is_empty());

    // 非数组按默认（宽容，不拒整份配置）。
    let json = r#"{"version":7,"display":{"library":{"formats":"md"}}}"#;
    let config: Config = serde_json::from_str(json).unwrap();
    assert_eq!(config.display.library.formats, [ContentFormat::Md]);

    // 缺字段同样默认。
    let json = r#"{"version":7,"display":{"library":{}}}"#;
    let config: Config = serde_json::from_str(json).unwrap();
    assert_eq!(config.display.library.formats, [ContentFormat::Md]);
}

#[test]
fn display_formats_round_trip_through_json() {
    // 全不选与显式选择都能保存后读回。
    let mut config = Config::default();
    config.display.library.formats.clear();
    let json = serde_json::to_string(&config).unwrap();
    assert!(json.contains(r#""formats":[]"#), "{json}");
    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(back.display, config.display);

    let config = Config::default();
    let json = serde_json::to_string(&config).unwrap();
    assert!(json.contains(r#""formats":["md"]"#), "{json}");
    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(back.display.library.formats, [ContentFormat::Md]);
}

#[test]
fn remembered_workspaces_move_to_front_without_duplicates_and_are_capped() {
    let mut config = Config::default();

    config.remember_workspace(r"C:\Docs\Alpha", 1);
    config.remember_workspace(r"D:\Beta", 2);
    // Windows 口径：大小写/斜杠写法视为同一条，保留已入库的原始写法并更新时间。
    config.remember_workspace(r"c:/docs/alpha", 3);

    let paths: Vec<&str> = config
        .recent_workspaces
        .iter()
        .map(|item| item.path.as_str())
        .collect();
    assert_eq!(paths, [r"C:\Docs\Alpha", r"D:\Beta"]);
    assert_eq!(config.recent_workspaces[0].opened_at, 3);

    for index in 0..RECENT_WORKSPACE_LIMIT + 5 {
        config.remember_workspace(&format!(r"E:\ws-{index}"), index as u64);
    }
    assert_eq!(config.recent_workspaces.len(), RECENT_WORKSPACE_LIMIT);
    assert_eq!(
        config.recent_workspaces[0].path,
        format!(r"E:\ws-{}", RECENT_WORKSPACE_LIMIT + 4)
    );
}

#[test]
fn clear_recent_clears_documents_and_workspaces_but_keeps_library() {
    let mut config = Config {
        workspaces: vec![r"C:\Docs".to_owned()],
        ..Config::default()
    };
    config.remember_document("a.md", 1);
    config.remember_workspace(r"C:\Docs", 2);

    config.clear_recent();

    assert!(config.recent.is_empty());
    assert!(config.recent_workspaces.is_empty());
    assert_eq!(config.workspaces, [r"C:\Docs"]);
}

#[test]
fn recent_workspaces_round_trip_and_old_config_defaults_to_empty() {
    let mut config = Config::default();
    config.remember_workspace(r"F:\Notes", 1700000000);

    let json = serde_json::to_string(&config).unwrap();
    assert!(json.contains(r#""recent_workspaces""#), "{json}");
    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(
        back.recent_workspaces,
        vec![RecentWorkspace {
            path: r"F:\Notes".to_owned(),
            opened_at: 1700000000,
        }]
    );

    // 缺字段的旧配置按空列表补齐（不升版本号、不影响其它字段）。
    let old = r#"{"version":7,"theme":"dark","workspaces":["F:/notes"]}"#;
    let loaded: Config = serde_json::from_str(old).unwrap();
    assert!(loaded.recent_workspaces.is_empty());
    assert_eq!(loaded.workspaces, ["F:/notes"]);
}

#[test]
fn missing_version_with_modern_fields_is_rejected_not_migrated() {
    // 审计 45·9：误删 `"version": 8` 但保留 providers/features/shortcuts 的配置
    // 不得按 v1 迁移覆写（会静默丢密钥/快捷键）。
    let path = temp_path("missing-version-modern");
    let original = r#"{"theme":"dark","providers":[{"id":"p","name":"P","kind":"openai","base_url":"https://x","api_key":"sk-secret"}],"shortcuts":{"save":"ctrl-s"}}"#;
    std::fs::write(&path, original).unwrap();
    let error = Config::load(&path).unwrap_err();
    assert!(matches!(error, ConfigError::MissingVersion), "{error}");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        original,
        "rejected config stays untouched for caller backup"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn config_with_utf8_bom_loads() {
    // 审计 45·9：PowerShell 5.1 / 记事本写的 UTF-8 BOM 配置不再被 serde_json 拒。
    let path = temp_path("bom");
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(br#"{"version":8,"theme":"dark"}"#);
    std::fs::write(&path, bytes).unwrap();
    let config = Config::load(&path).unwrap();
    assert_eq!(config.theme, Theme::Dark);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn proxy_mode_accepts_capitalized_manual_and_rejects_malformed_proxy_hosts() {
    // 审计 45·9：ProxyMode 宽容读取（"Manual" 不再报废整份配置）。
    let path = temp_path("proxy-mode-case");
    std::fs::write(
        &path,
        r#"{"version":8,"proxy":{"enabled":true,"mode":"Manual","address":"127.0.0.1:7890"}}"#,
    )
    .unwrap();
    let config = Config::load(&path).unwrap();
    assert_eq!(config.proxy.mode, aimio_config::ProxyMode::Manual);
    assert_eq!(config.proxy.address, "127.0.0.1:7890");

    // 非括号多冒号地址判非法（IPv6 必须 [::1]:port）。
    for bad in ["::1:7890", "127.0.0.1:7890:9999"] {
        assert_eq!(
            aimio_config::normalize_proxy_address(bad),
            Err(aimio_config::ProxyAddressError::Invalid),
            "{bad} must be rejected"
        );
    }
    let _ = std::fs::remove_file(&path);
}
