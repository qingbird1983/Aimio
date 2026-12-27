//! Q-205-A：动作注册表与快捷键页同源（新增导出 / 块动作在设置 › 快捷键 Document 组可见）。

mod common;

use cpui_test::Role;

#[test]
fn settings_shortcuts_page_lists_export_and_block_actions() {
    let harness = common::open("settings/shortcuts", None, None, false, (1200, 900));
    let labels: Vec<String> = harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|node| node.name().map(str::to_owned))
        .collect();
    for key in [
        "menu-export-translation",
        "menu-export-to",
        "richtext-block-delete",
        "richtext-block-copy-markdown",
    ] {
        let expected = common::label(key);
        assert!(
            labels.iter().any(|label| label == expected),
            "settings › shortcuts missing `{expected}` (labels: {labels:?})"
        );
    }
}
