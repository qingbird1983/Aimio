//! `aimio-config` 更新偏好（Q-062，ADR-0012）：旧配置补默认与用户选择落盘。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use aimio_config::{Config, FORMAT_VERSION};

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
fn update_settings_fill_defaults_and_round_trip() {
    // Q-062：旧配置没有 `updates` 字段——读入补默认（自动检查开、无跳过版本），不升格式版本。
    let path = temp_path("updates-default");
    std::fs::write(&path, r#"{"version":6,"theme":"dark"}"#).unwrap();

    let config = Config::load(&path).unwrap();
    assert!(config.updates.auto_check);
    assert_eq!(config.updates.skip_version, None);
    assert_eq!(config.version, FORMAT_VERSION);

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn update_settings_persist_user_choice() {
    // 「跳过此版本」与关闭自动检查都要落盘并在下次启动保留。
    let path = temp_path("updates-roundtrip");
    let config = Config {
        updates: aimio_config::UpdateSettings {
            auto_check: false,
            skip_version: Some("0.2.0".into()),
        },
        ..Config::default()
    };
    config.save(&path).unwrap();

    let back = Config::load(&path).unwrap();
    assert!(!back.updates.auto_check);
    assert_eq!(back.updates.skip_version.as_deref(), Some("0.2.0"));

    std::fs::remove_file(&path).unwrap();
}
