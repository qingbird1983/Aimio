use super::*;

#[test]
fn shortcut_hints_use_defaults_and_overrides() {
    let mut overrides = BTreeMap::new();
    assert_eq!(bound(&overrides, "save"), Some("mod-s"));
    assert_eq!(bound(&overrides, "missing-action"), None);
    overrides.insert("save".to_owned(), "alt-s".to_owned());
    let stroke = bound(&overrides, "save").unwrap();
    assert_eq!(beautify(stroke), "Alt+S");
    assert!(cpui::Shortcut::parse(stroke).is_some());
}

#[test]
fn capture_rejects_a_stroke_already_bound_to_another_action() {
    // 发现 20c:把已有键位绑到第二个动作必须被检测出来(拒绝并提示),不能静默覆盖。
    // 默认表就冲突:save 默认 mod-s,save-as 录 mod-s 撞上 save。
    assert_eq!(
        conflicting_action(&BTreeMap::new(), "save-as", "mod-s"),
        Some("save")
    );
    // 同动作自己的键位不算冲突(重复录制同一动作)。
    assert_eq!(conflicting_action(&BTreeMap::new(), "save", "mod-s"), None);
    // 覆盖表也要算:save 被改到 alt-s 后,save-as 录 alt-s 撞的是覆盖后的 save,
    // 而它原来的默认 mod-s 已让出、不再算冲突。
    let mut overrides = BTreeMap::new();
    overrides.insert("save".to_owned(), "alt-s".to_owned());
    assert_eq!(
        conflicting_action(&overrides, "save-as", "alt-s"),
        Some("save")
    );
    assert_eq!(conflicting_action(&overrides, "save-as", "mod-s"), None);
}

#[test]
fn recorded_strokes_use_canonical_parseable_syntax() {
    let shortcut = cpui::Shortcut::command('s');
    let canonical = shortcut.to_text().expect("named key");
    assert_eq!(canonical, "mod-s");
    assert_eq!(cpui::Shortcut::parse(&canonical), Some(shortcut));
    // Display 形式（`Ctrl+S`）不是 keymap 语法，不能再写进配置。
    assert!(cpui::Shortcut::parse(&shortcut.to_string()).is_none());
    assert_eq!(
        conflicting_action(&BTreeMap::new(), "save-as", &canonical),
        Some("save")
    );
    let shifted = cpui::Shortcut::command('s').shift();
    assert_eq!(shifted.to_text().as_deref(), Some("mod-shift-s"));
    assert_eq!(
        cpui::Shortcut::parse(shifted.to_text().as_deref().unwrap()),
        Some(shifted)
    );
}

#[test]
fn unbound_block_conversions_skip_default_and_accept_recorded_override() {
    // 默认留空：unbounded / 不占键 / tooltip 不拼括号。
    let mut overrides = BTreeMap::new();
    assert_eq!(bound(&overrides, "block-heading-1"), None);
    let map = keymap(&overrides);
    assert_eq!(map.keys(Action::BlockHeading1).count(), 0);
    assert_eq!(
        conflicting_action(&overrides, "block-heading-1", "f5"),
        None
    );
    assert_eq!(conflicting_action(&overrides, "save-as", "mod-alt-1"), None);
    // 录制到配置（连字符 id）→ keymap 解析到对应动作，且冲突检测生效。
    overrides.insert("block-heading-1".to_owned(), "f5".to_owned());
    assert_eq!(bound(&overrides, "block-heading-1"), Some("f5"));
    let map = keymap(&overrides);
    assert_eq!(
        map.keys(Action::BlockHeading1).collect::<Vec<_>>(),
        vec![cpui::Shortcut::new(cpui::Key::F5)]
    );
    assert_eq!(
        conflicting_action(&overrides, "block-paragraph", "f5"),
        Some("block-heading-1")
    );
    // 直接传入的旧覆盖表（下划线键）在 keymap 里也容错归一。
    let mut config_overrides = BTreeMap::new();
    config_overrides.insert("save_as".to_owned(), "alt-s".to_owned());
    let map = keymap(&config_overrides);
    assert_eq!(
        map.keys(Action::SaveAs).collect::<Vec<_>>(),
        vec![cpui::Shortcut::parse("alt-s").unwrap()]
    );
}

#[test]
fn export_and_block_actions_are_registered_and_recordable() {
    let ids = [
        ("export-translation", Action::ExportTranslation),
        ("export-to", Action::ExportTo),
        ("block-delete", Action::BlockDelete),
        ("block-copy-markdown", Action::BlockCopyMarkdown),
    ];
    for (id, action) in ids {
        let spec = aimio_actions::action(id).unwrap_or_else(|| panic!("{id} missing"));
        assert_eq!(spec.default, "", "{id} default must be unbound");
        assert_eq!(defs().iter().filter(|def| def.id == id).count(), 1);
        assert_eq!(action_for(id), Some(action));
        assert_eq!(bound(&BTreeMap::new(), id), None);
        assert_eq!(keymap(&BTreeMap::new()).keys(action).count(), 0);
    }
    // 导出与块动作都归 Document 组，快捷键页可见。
    for id in [
        "export-translation",
        "export-to",
        "block-delete",
        "block-copy-markdown",
    ] {
        assert_eq!(aimio_actions::action(id).unwrap().group, Group::Document);
    }
}
