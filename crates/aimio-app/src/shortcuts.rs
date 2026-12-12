//! 全局快捷键:动作表 DEFS 单一真源(原版 shortcuts.rs 口径)。
//!
//! M1 先落 `Save` / `AddFolder` / `ToggleSidebar`;其余动作(查找/导出/切换视图…)
//! 随对应里程碑在此登记。键位录制与配置覆盖(`config.shortcuts` → `Keymap::with_overrides`)
//! 随 M5 设置页接入。

use std::collections::BTreeMap;

use cpui::Keymap;

use crate::app::App;

cpui::actions! {
    /// Aimio-MD 的全局动作(动作 id 进配置 `shortcuts` 覆盖表)。
    pub enum Action {
        /// 保存当前文档(Ctrl+S)。
        Save = "save",
        /// 添加工作区文件夹(Ctrl+Shift+O)。
        AddFolder = "add-folder",
        /// 收起 / 展开侧栏(Ctrl+])。
        ToggleSidebar = "toggle-sidebar",
        /// 查找(Ctrl+F;编辑器)。
        Find = "find",
        /// 查找替换(Ctrl+H;编辑器)。
        Replace = "replace",
        /// 加粗选区(Ctrl+B;编辑器)。
        Bold = "bold",
        /// 行内代码(`` Ctrl+` ``;编辑器)。
        InlineCode = "inline-code",
        /// 链接选区(Ctrl+K;编辑器)。
        Link = "link",
    }
}

/// 动作默认键位(DEFS;M5 录制后按 `config.shortcuts` 覆盖)。
const DEFS: &[(Action, &str)] = &[
    (Action::Save, "mod-s"),
    (Action::AddFolder, "mod-shift-o"),
    (Action::ToggleSidebar, "mod-]"),
    (Action::Find, "mod-f"),
    (Action::Replace, "mod-h"),
    (Action::Bold, "mod-b"),
    (Action::InlineCode, "mod-backquote"),
    (Action::Link, "mod-k"),
];

/// 动作默认键位表(设置页只读展示用)。
pub(crate) fn defs() -> &'static [(Action, &'static str)] {
    DEFS
}

/// 动作的界面名称(设置页快捷键表;文案在 aimio-i18n)。
pub(crate) fn label(locale: aimio_i18n::Locale, action: Action) -> &'static str {
    use aimio_i18n::{Text, tr};
    let text = match action {
        Action::Save => Text::ShortcutSave,
        Action::AddFolder => Text::ShortcutAddFolder,
        Action::ToggleSidebar => Text::ShortcutToggleSidebar,
        Action::Find => Text::ShortcutFind,
        Action::Replace => Text::ShortcutReplace,
        Action::Bold => Text::ShortcutBold,
        Action::InlineCode => Text::ShortcutInlineCode,
        Action::Link => Text::ShortcutLink,
    };
    tr(locale, text)
}

/// 构建键位表:默认键 + 配置覆盖(动作名 → keystroke 文本;覆盖项解析失败则忽略,
/// 保持原版「坏键位不崩」口径)。
pub(crate) fn keymap(shortcuts: &BTreeMap<String, String>) -> Keymap {
    let mut keymap = Keymap::new();
    for (action, keystroke) in DEFS {
        keymap = keymap.bind(keystroke, *action);
    }
    if shortcuts.is_empty() {
        return keymap;
    }
    // 配置覆盖:转成 `name = key` 文本交给 cpui 的 override 通道;
    // 解析不了的行被忽略(`problems`),保持默认键位——坏键位不崩,原版口径。
    let text: String = shortcuts
        .iter()
        .map(|(name, key)| {
            format!(
                "{name} = {key}
"
            )
        })
        .collect();
    let (overridden, problems) = keymap.with_overrides::<Action>(&text);
    debug_assert!(
        problems.is_empty(),
        "unusable shortcut overrides: {problems:?}"
    );
    overridden
}

/// 每帧处理动作(`ui.action()` 消费快捷键)。
pub(crate) fn handle_actions(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if ui.action(Action::Save) {
        app.save();
    }
    if ui.action(Action::ToggleSidebar) {
        app.sidebar_open = !app.sidebar_open;
    }
    // 添加文件夹走系统目录选择器(对话框结果在侧栏收割)。
    if ui.action(Action::AddFolder) {
        ui.show_file_dialog("add-folder", cpui::FileDialog::open_folder());
    }
    // 编辑器命令:作用于上一帧渲染的 textarea response(见 editor_commands)。
    if ui.action(Action::Find) {
        app.toggle_find();
    }
    if ui.action(Action::Replace) {
        app.toggle_replace();
    }
    if ui.action(Action::Bold) {
        app.toggle_selection_wrap(ui, "**");
    }
    if ui.action(Action::InlineCode) {
        app.toggle_selection_wrap(ui, "`");
    }
    if ui.action(Action::Link) {
        app.insert_selection_link(ui);
    }
}
