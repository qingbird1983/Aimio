//! Q-205-A：旧配置下划线动作键（`save_as` / `block_heading_1`）加载与写盘归一为连字符。

use aimio_config::Config;

#[test]
fn legacy_underscore_shortcut_keys_normalize_on_load_and_save() {
    let dir = std::env::temp_dir().join(format!("aimio-config-shortcuts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("config.json");
    std::fs::write(
        &path,
        r#"{"version":7,"shortcuts":{"save_as":"alt-s","block_heading_1":"f5","bold":"mod-b"}}"#,
    )
    .expect("seed config");

    let mut config = Config::load(&path).expect("load");
    assert_eq!(
        config.shortcuts.get("save-as").map(String::as_str),
        Some("alt-s")
    );
    assert_eq!(
        config.shortcuts.get("block-heading-1").map(String::as_str),
        Some("f5")
    );
    assert_eq!(
        config.shortcuts.get("bold").map(String::as_str),
        Some("mod-b")
    );
    assert!(!config.shortcuts.contains_key("save_as"));

    // 已存在新键时新键优先；旧键不覆盖也不残留。
    config
        .shortcuts
        .insert("save_as".to_owned(), "alt-old".to_owned());
    config
        .shortcuts
        .insert("save-as".to_owned(), "alt-new".to_owned());
    config.save(&path).expect("save");
    let written = std::fs::read_to_string(&path).expect("read back");
    assert!(!written.contains("save_as"));
    assert!(!written.contains("block_heading_1"));
    assert!(written.contains("\"save-as\": \"alt-new\""));
    assert!(written.contains("\"block-heading-1\": \"f5\""));
    assert!(written.contains("\"bold\": \"mod-b\""));

    let reloaded = Config::load(&path).expect("reload");
    assert_eq!(
        reloaded.shortcuts.get("save-as").map(String::as_str),
        Some("alt-new")
    );
    assert_eq!(
        reloaded
            .shortcuts
            .get("block-heading-1")
            .map(String::as_str),
        Some("f5")
    );

    std::fs::remove_dir_all(&dir).ok();
}
