use super::*;
use std::collections::HashSet;

#[test]
fn ids_are_unique_lowercase_hyphen_and_classified() {
    let mut seen = HashSet::new();
    for spec in ACTIONS {
        assert!(seen.insert(spec.id), "duplicate action id {}", spec.id);
        assert!(
            !spec.id.is_empty()
                && spec
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "id must be lowercase hyphen: {}",
            spec.id
        );
        assert!(!spec.label.is_empty(), "label key missing for {}", spec.id);
        assert!(action(spec.id).is_some());
        match spec.cli {
            CliSurface::Core(command) => assert!(!command.is_empty(), "{}", spec.id),
            CliSurface::GuiOnly(reason) => assert!(!reason.is_empty(), "{}", spec.id),
        }
    }
}

#[test]
fn defaults_do_not_collide_and_empty_defaults_are_deliberate() {
    let mut seen = HashSet::new();
    for spec in ACTIONS {
        if spec.default.is_empty() {
            continue;
        }
        let parsed = normalized_shortcut_shape(spec.default);
        assert!(
            seen.insert(parsed),
            "duplicate default shortcut in {}",
            spec.id
        );
    }
    // 新补四个动作默认留空（理由见注册表注释与覆盖矩阵）。
    for id in [
        "export-translation",
        "export-to",
        "block-delete",
        "block-copy-markdown",
    ] {
        assert_eq!(action(id).map(|spec| spec.default), Some(""));
    }
}

/// 键位冲突守卫的键形状：小写化 + `mod-` 归一为 `ctrl-`（cpui 在 Windows 上
/// 两者同义，审计 39 Nice 19：仅小写比较此前判不出 `mod-s`/`ctrl-s` 同键）。
/// 不引入 cpui 依赖，只做形状级归一。
fn normalized_shortcut_shape(stroke: &str) -> String {
    stroke.to_ascii_lowercase().replace("mod-", "ctrl-")
}

#[test]
fn groups_cover_every_action_in_order() {
    let listed: usize = Group::ALL
        .iter()
        .map(|group| specs_in_group(*group).count())
        .sum();
    assert_eq!(listed, ACTIONS.len());
    assert!(!Group::ALL.iter().any(|group| group.label_key().is_empty()));
}

#[test]
fn legacy_underscore_ids_normalize_to_hyphen() {
    assert_eq!(canonical_id("save_as"), "save-as");
    assert_eq!(canonical_id("save-as"), "save-as");
    assert_eq!(canonical_id("plain"), "plain");
}

#[test]
fn gui_bridge_whitelist_only_contains_gui_only_actions() {
    for id in GUI_BRIDGE_ACTIONS {
        let spec = action(id).unwrap_or_else(|| panic!("unknown bridge action {id}"));
        assert!(
            matches!(spec.cli, CliSurface::GuiOnly(_)),
            "bridge action {id} must be GuiOnly"
        );
        assert!(is_gui_bridge(id));
    }
    assert!(!is_gui_bridge("save"));
    assert!(!is_gui_bridge("edit"));
}

/// 动作标准 §5.1 / §5.2 的矩阵表必须与注册表一致（Q-206 机械守卫）。
#[test]
fn action_standards_matrix_matches_the_registry() {
    let doc = include_str!("../../../docs/design/ui/action-standards.md");
    let matrix = section(doc, "### 5.1", "### 5.2");
    let mut listed = Vec::new();
    for (id, cli) in table_rows(matrix) {
        let expected = match action(&id)
            .unwrap_or_else(|| panic!("矩阵含未知动作 {id}"))
            .cli
        {
            CliSurface::Core(command) => command.to_owned(),
            CliSurface::GuiOnly(_) => "GUI-only".to_owned(),
        };
        assert_eq!(
            cli, expected,
            "动作标准 §5.1 的 CLI 分类与注册表不一致：{id}"
        );
        listed.push(id);
    }
    listed.sort();
    let mut registered: Vec<String> = ACTIONS.iter().map(|spec| spec.id.to_owned()).collect();
    registered.sort();
    assert_eq!(listed, registered, "动作标准 §5.1 漏列或多列动作");

    let gui_only = section(doc, "### 5.2", "### 5.3");
    let mut documented_gui: Vec<String> =
        table_rows(gui_only).into_iter().map(|(id, _)| id).collect();
    documented_gui.sort();
    let mut registered_gui: Vec<String> = ACTIONS
        .iter()
        .filter(|spec| matches!(spec.cli, CliSurface::GuiOnly(_)))
        .map(|spec| spec.id.to_owned())
        .collect();
    registered_gui.sort();
    assert_eq!(
        documented_gui, registered_gui,
        "动作标准 §5.2 的 T3 GUI-only 登记表与注册表不一致"
    );
    for id in GUI_BRIDGE_ACTIONS {
        assert!(
            documented_gui.contains(&(*id).to_owned()),
            "GUI-bridge 动作 {id} 必须登记在 §5.2"
        );
    }
}

fn section<'a>(doc: &'a str, start: &str, end: &str) -> &'a str {
    let from = doc.find(start).unwrap_or_else(|| panic!("missing {start}"));
    let rest = &doc[from..];
    let to = rest.find(end).unwrap_or_else(|| panic!("missing {end}"));
    &rest[..to]
}

/// 提取矩阵表的动作 id 与 CLI 列；§5.2 只有两列时 CLI 列为空。
fn table_rows(section: &str) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    for line in section.lines() {
        let line = line.trim();
        if !line.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let Some(id) = cells
            .get(1)
            .and_then(|cell| cell.strip_prefix('`'))
            .and_then(|cell| cell.strip_suffix('`'))
        else {
            continue;
        };
        let cli = cells
            .get(5)
            .map(|cell| cell.trim_matches('`').to_owned())
            .unwrap_or_default();
        rows.push((id.to_owned(), cli));
    }
    rows
}
