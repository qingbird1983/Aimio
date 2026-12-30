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
        CliSurface::GuiOnly("文内查找是编辑页交互浮层，无对应无头命令"),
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
        "nav-home",
        "nav-home",
        Group::App,
        "",
        CliSurface::GuiOnly("主页切换是窗口页面导航状态"),
        Gate::Global,
    ),
    spec(
        "nav-back",
        "nav-back",
        Group::App,
        "",
        CliSurface::GuiOnly("后退是窗口页面历史瞬态"),
        Gate::Global,
    ),
    spec(
        "nav-forward",
        "nav-forward",
        Group::App,
        "",
        CliSurface::GuiOnly("前进是窗口页面历史瞬态"),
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
mod tests;
