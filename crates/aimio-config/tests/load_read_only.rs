//! Q-206：`Config::load_read_only` 走迁移规则但不改写原文件。

use aimio_config::{Config, FORMAT_VERSION};

#[test]
fn load_read_only_migrates_in_memory_without_rewriting_the_file() {
    let dir = std::env::temp_dir().join(format!("aimio-config-readonly-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("config.json");
    let legacy = r#"{"version":1,"theme":"dark","provider":{"api_key":"sk-legacy"}}"#;
    std::fs::write(&path, legacy).expect("seed legacy config");

    let config = Config::load_read_only(&path).expect("read only load");
    assert_eq!(config.version, FORMAT_VERSION);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), legacy);

    // 对照：普通 load 会把 v1 迁移落盘成当前版本。
    let migrated = Config::load(&path).expect("migrating load");
    assert_eq!(migrated.version, FORMAT_VERSION);
    assert_ne!(std::fs::read_to_string(&path).unwrap(), legacy);
    let _ = std::fs::remove_dir_all(&dir);
}
