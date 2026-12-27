//! 用户动作唯一真源（Phase-25 / Q-205-A）：id、i18n 标签键、分组、默认键位、CLI 分类与上下文门控。
//!
//! 零依赖、零 UI、零 IO：菜单 / 快捷键页 / 键位查询 / CLI 自描述共用本表。
//! 动作 id 一律小写连字符，跨入口与配置持久化不改名；旧配置的下划线键经 [`canonical_id`] 归一。

/// 快捷键页 / 动作分组（顺序即快捷键页展示顺序）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    App,
    Document,
    View,
    Translation,
}

impl Group {
    pub const ALL: [Self; 4] = [Self::App, Self::Document, Self::View, Self::Translation];

    /// 分组标题的 i18n key（与设置页快捷键分组一致）。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::App => "settings-shortcuts-app",
            Self::Document => "settings-shortcuts-document",
            Self::View => "settings-shortcuts-view",
            Self::Translation => "settings-shortcuts-translation",
        }
    }
}

/// CLI 暴露分类：每个动作都必须有 CLI 目标入口或明确登记为 GUI-only。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliSurface {
    /// `aimio-core <command>` 目标命令名（T0 已有 / T1·T2 规划入口，落地见 Q-205-B / Q-206）。
    Core(&'static str),
    /// T3 GUI-only：只能依赖窗口状态；附登记理由。
    GuiOnly(&'static str),
}

/// 可用上下文门控（动作标准 §2）；当前只作注册表真源，不改运行时既有分发。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// 全局（任意页面可用，处理器内部按页面判断）。
    Global,
    /// 文档页（布局 / 译文 / 导出）。
    Document,
    /// 源码或富文本编辑态。
    Editor,
    /// 富文本编辑页（块级操作）。
    RichEditor,
}

/// 一条用户动作的全部注册信息。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionSpec {
    /// 稳定英文连字符 id；跨菜单 / 快捷键 / CLI / 配置持久化不复用、不改名。
    pub id: &'static str,
    /// i18n 标签 key；所有入口显示同一名称。
    pub label: &'static str,
    /// 快捷键页分组。
    pub group: Group,
    /// 默认快捷键（cpui 语法如 `mod-shift-s`）；空串 = 未绑定，理由写入覆盖矩阵。
    pub default: &'static str,
    /// CLI 分类（目标命令或 T3 GUI-only 理由）。
    pub cli: CliSurface,
    /// 可用上下文。
    pub gate: Gate,
}

const fn spec(
    id: &'static str,
    label: &'static str,
    group: Group,
    default: &'static str,
    cli: CliSurface,
    gate: Gate,
) -> ActionSpec {
    ActionSpec {
        id,
        label,
        group,
        default,
        cli,
        gate,
    }
}

/// 全部动作（顺序即快捷键页组内顺序）。
pub const ACTIONS: &[ActionSpec] = &[
    spec(
        "save",
        "menu-save",
        Group::Document,
        "mod-s",
        CliSurface::GuiOnly("写回原文仅经界面保存动作；CLI 只经 edit --output 产出新文档"),
        Gate::Global,
    ),
    spec(
        "save-as",
        "menu-save-as",
        Group::Document,
        "mod-shift-s",
        CliSurface::GuiOnly("另存为经系统保存对话框"),
        Gate::Global,
    ),
    spec(
        "open-file",
        "menu-open-file",
        Group::Document,
        "mod-o",
        CliSurface::GuiOnly("打开文件经系统文件对话框与文档会话"),
        Gate::Global,
    ),
    spec(
        "add-folder",
        "workspace-add-folder",
        Group::Document,
        "mod-shift-o",
        CliSurface::GuiOnly("添加工作区经系统目录对话框与侧栏状态"),
        Gate::Global,
    ),
    spec(
        "find",
        "settings-shortcut-find",
        Group::Document,
        "mod-f",
        CliSurface::Core("scene"),
        Gate::Editor,
    ),
    spec(
        "replace",
        "settings-shortcut-replace",
        Group::Document,
        "mod-h",
        CliSurface::Core("edit"),
        Gate::Editor,
    ),
    spec(
        "bold",
        "settings-editor-selection-bold",
        Group::Document,
        "mod-b",
        CliSurface::Core("edit"),
        Gate::Editor,
    ),
    spec(
        "italic",
        "settings-editor-selection-italic",
        Group::Document,
        "mod-i",
        CliSurface::Core("edit"),
        Gate::Editor,
    ),
    spec(
        "strikethrough",
        "settings-editor-selection-strike",
        Group::Document,
        "mod-shift-d",
        CliSurface::Core("edit"),
        Gate::Editor,
    ),
    spec(
        "highlight",
        "settings-editor-selection-highlight",
        Group::Document,
        "mod-shift-h",
        CliSurface::Core("edit"),
        Gate::Editor,
    ),
    spec(
        "inline-code",
        "settings-editor-selection-code",
        Group::Document,
        "mod-`",
        CliSurface::Core("edit"),
        Gate::Editor,
    ),
    spec(
        "link",
        "settings-editor-selection-link",
        Group::Document,
        "mod-k",
        CliSurface::Core("edit"),
        Gate::Editor,
    ),
    // 块转换默认键位留空：`mod-alt-0..6` 在 Windows 等于 Ctrl+Alt+0..6，与 AltGr 输入冲突；由用户录制。
    spec(
        "block-paragraph",
        "settings-shortcut-block-paragraph",
        Group::Document,
        "",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    spec(
        "block-heading-1",
        "settings-shortcut-block-heading-1",
        Group::Document,
        "",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    spec(
        "block-heading-2",
        "settings-shortcut-block-heading-2",
        Group::Document,
        "",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    spec(
        "block-heading-3",
        "settings-shortcut-block-heading-3",
        Group::Document,
        "",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    spec(
        "block-heading-4",
        "settings-shortcut-block-heading-4",
        Group::Document,
        "",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    spec(
        "block-heading-5",
        "settings-shortcut-block-heading-5",
        Group::Document,
        "",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    spec(
        "block-heading-6",
        "settings-shortcut-block-heading-6",
        Group::Document,
        "",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    spec(
        "block-move-up",
        "richtext-block-move-up",
        Group::Document,
        "alt-up",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    spec(
        "block-move-down",
        "richtext-block-move-down",
        Group::Document,
        "alt-down",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    spec(
        "block-copy-markdown",
        "richtext-block-copy-markdown",
        Group::Document,
        "",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    spec(
        "block-delete",
        "richtext-block-delete",
        Group::Document,
        "",
        CliSurface::Core("edit"),
        Gate::RichEditor,
    ),
    // 导出涉及文件对话框；默认留空由用户录制。
    spec(
        "export-translation",
        "menu-export-translation",
        Group::Document,
        "",
        CliSurface::Core("export"),
        Gate::Document,
    ),
    spec(
        "export-to",
        "menu-export-to",
        Group::Document,
        "",
        CliSurface::Core("export"),
        Gate::Document,
    ),
    spec(
        "new-document",
        "workspace-new-document",
        Group::App,
        "mod-n",
        CliSurface::GuiOnly("新建文档经草稿 / 工作区兜底与编辑会话"),
        Gate::Global,
    ),
    spec(
        "toggle-sidebar",
        "workspace-toggle-sidebar",
        Group::App,
        "mod-]",
        CliSurface::GuiOnly("侧栏可见状态是窗口瞬态"),
        Gate::Global,
    ),
    spec(
        "settings",
        "workspace-settings",
        Group::App,
        "mod-,",
        CliSurface::GuiOnly("打开设置界面是窗口视图状态"),
        Gate::Global,
    ),
    spec(
        "quick-open",
        "menu-quick-open",
        Group::App,
        "mod-p",
        CliSurface::GuiOnly("快速打开弹层是窗口导航状态"),
        Gate::Global,
    ),
    spec(
        "layout-source",
        "menu-layout-source",
        Group::View,
        "mod-1",
        CliSurface::GuiOnly("页面布局是窗口瞬态"),
        Gate::Document,
    ),
    spec(
        "layout-split",
        "menu-layout-split",
        Group::View,
        "mod-2",
        CliSurface::GuiOnly("页面布局是窗口瞬态"),
        Gate::Document,
    ),
    spec(
        "layout-preview",
        "menu-pane-preview",
        Group::View,
        "mod-3",
        CliSurface::GuiOnly("页面布局是窗口瞬态"),
        Gate::Document,
    ),
    spec(
        "translate",
        "menu-translate-all",
        Group::Translation,
        "mod-t",
        CliSurface::Core("translate"),
        Gate::Document,
    ),
    spec(
        "translation-replace",
        "menu-translation-view",
        Group::Translation,
        "mod-shift-1",
        CliSurface::Core("translate"),
        Gate::Document,
    ),
    spec(
        "translation-side-by-side",
        "menu-translation-side-by-side-short",
        Group::Translation,
        "mod-shift-2",
        CliSurface::Core("translate"),
        Gate::Document,
    ),
    spec(
        "translate-selection",
        "settings-translate-selection",
        Group::Translation,
        "mod-shift-t",
        CliSurface::Core("translate"),
        Gate::Editor,
    ),
];

/// 经 `aimio-platform` IPC GUI-bridge 可远程触发的 T3 动作（`aimio.exe --bridge <id>`）。
///
/// 只收窗口瞬态动作；涉及系统对话框、写盘或文档会话的 GUI-only 动作保持纯界面。
pub const GUI_BRIDGE_ACTIONS: &[&str] = &[
    "toggle-sidebar",
    "settings",
    "quick-open",
    "layout-source",
    "layout-split",
    "layout-preview",
];

/// 是否为可经 GUI-bridge 触发的 T3 动作。
pub fn is_gui_bridge(id: &str) -> bool {
    GUI_BRIDGE_ACTIONS.contains(&id)
}

/// 按 id 查动作。
pub fn action(id: &str) -> Option<&'static ActionSpec> {
    ACTIONS.iter().find(|spec| spec.id == id)
}

/// 某一分组的动作（保持注册表顺序）。
pub fn specs_in_group(group: Group) -> impl Iterator<Item = &'static ActionSpec> {
    ACTIONS.iter().filter(move |spec| spec.group == group)
}

/// 旧配置兼容：下划线动作键（如 `save_as`）归一为连字符（`save-as`）。
pub fn canonical_id(id: &str) -> String {
    if id.contains('_') {
        id.replace('_', "-")
    } else {
        id.to_owned()
    }
}

#[cfg(test)]
mod tests {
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
}
