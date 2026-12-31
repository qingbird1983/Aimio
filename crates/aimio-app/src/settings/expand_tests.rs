//! Phase-29 M2：设置页「双击展开源码块」目标类型复选与持久化。

use aimio_config::{Config, SourceExpandKind};
use aimio_i18n::t;
use cpui_test::{Harness, Role, Setup};

#[test]
fn expand_kinds_dialog_toggles_kind_and_persists() {
    let root = std::env::temp_dir().join(format!("aimio-expand-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let config_file = root.join("config.json");
    let mut harness = Harness::with(
        Setup::new().size(1200, 900),
        crate::boot::offscreen("settings/appearance", None, None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.config_file = Some(config_file.clone());
    harness.settle();
    assert_eq!(
        harness.app.config.editor_expand_kinds,
        SourceExpandKind::ALL.to_vec()
    );
    harness.scroll_at((900., 450.), 0., 650.);
    harness.settle();
    let summary = t!("settings-expand-kinds-all").to_string();
    harness.click(Role::Button, &summary);
    harness.settle();
    let checkbox = t!("settings-expand-kinds-paragraph-heading").to_string();
    harness.click(Role::CheckBox, &checkbox);
    harness.settle();
    assert!(
        !harness
            .app
            .config
            .editor_expand_kinds
            .contains(&SourceExpandKind::ParagraphHeading)
    );
    let saved = Config::load(&config_file).expect("saved config");
    assert!(
        !saved
            .editor_expand_kinds
            .contains(&SourceExpandKind::ParagraphHeading)
    );
    let done = t!("settings-expand-kinds-done").to_string();
    harness.click(Role::Button, &done);
    harness.settle();
    assert!(
        !harness
            .app
            .config
            .editor_expand_kinds
            .contains(&SourceExpandKind::ParagraphHeading),
        "dialog closes cleanly and config keeps the change"
    );
    let _ = std::fs::remove_dir_all(&root);
}
