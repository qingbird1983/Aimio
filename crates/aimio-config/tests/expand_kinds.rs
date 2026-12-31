use aimio_config::{Config, FORMAT_VERSION, SourceExpandKind};

#[test]
fn editor_expand_kinds_defaults_to_all_and_missing_field_loads_all() {
    let config = Config::default();
    assert_eq!(config.editor_expand_kinds, SourceExpandKind::ALL.to_vec());

    let dir = std::env::temp_dir().join(format!("aimio-expand-kinds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("config.json");
    std::fs::write(
        &path,
        format!(r#"{{"version":{FORMAT_VERSION},"show_markup":true}}"#),
    )
    .expect("seed config");
    let loaded = Config::load(&path).expect("load config without editor_expand_kinds");
    assert_eq!(loaded.editor_expand_kinds, SourceExpandKind::ALL.to_vec());
    assert!(loaded.show_markup);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn editor_expand_kinds_subset_round_trips() {
    let dir = std::env::temp_dir().join(format!("aimio-expand-subset-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("config.json");
    let config = Config {
        editor_expand_kinds: vec![SourceExpandKind::Code, SourceExpandKind::MathDiagram],
        ..Config::default()
    };
    config.save(&path).expect("save");
    let loaded = Config::load(&path).expect("load");
    assert_eq!(
        loaded.editor_expand_kinds,
        vec![SourceExpandKind::Code, SourceExpandKind::MathDiagram]
    );
    std::fs::remove_dir_all(&dir).ok();
}
