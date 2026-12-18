//! 全局快捷键:动作表 DEFS 单一真源(原版 shortcuts.rs 口径);分组供设置页快捷键表。
//!
//! 动作 id 即配置覆盖表的键(`config.shortcuts`);录制与恢复默认在设置 › 快捷键。
//! 与原版动作表的差异:补 `find` / `replace`(cpui 文本域没有内置查找,查找条是本仓实现),
//! 暂不注册「翻译选区」(依赖单段直调 provider,随选区翻译块补)。

use aimio_i18n::t;
use std::collections::BTreeMap;
use std::path::Path;

use cpui::{Keymap, Ui};

use crate::app::{ActiveSurface, App, Layout, MainView};
use crate::workspace::document::Document;

cpui::actions! {
    /// Aimio-MD 的全局动作(动作 id 进配置 `shortcuts` 覆盖表)。
    pub enum Action {
        /// 保存当前文档(Ctrl+S)。
        Save = "save",
        /// 另存为(Ctrl+Shift+S)。
        SaveAs = "save-as",
        /// 打开文件(Ctrl+O)。
        OpenFile = "open-file",
        /// 新建文档(Ctrl+N)。
        NewDocument = "new-document",
        /// 添加工作区文件夹(Ctrl+Shift+O)。
        AddFolder = "add-folder",
        /// 加粗选区(Ctrl+B;编辑器)。
        Bold = "bold",
        /// 斜体选区(Ctrl+I;编辑器)。
        Italic = "italic",
        /// 删除线选区(Ctrl+Shift+X;编辑器)。
        Strikethrough = "strikethrough",
        /// 高亮选区(Ctrl+Shift+H;编辑器)。
        Highlight = "highlight",
        /// 行内代码(`` Ctrl+` ``;编辑器)。
        InlineCode = "inline-code",
        /// 链接选区(Ctrl+K;编辑器)。
        Link = "link",
        /// 收起 / 展开侧栏(Ctrl+])。
        ToggleSidebar = "toggle-sidebar",
        /// 打开设置(Ctrl+,)。
        Settings = "settings",
        /// 源码布局(Ctrl+1)。
        LayoutSource = "layout-source",
        /// 分栏布局(Ctrl+2)。
        LayoutSplit = "layout-split",
        /// 预览布局(Ctrl+3)。
        LayoutPreview = "layout-preview",
        /// 翻译开关(Ctrl+T)。
        Translate = "translate",
        /// 译文视图(Ctrl+Shift+1)。
        TranslationReplace = "translation-replace",
        /// 对照视图(Ctrl+Shift+2)。
        TranslationSideBySide = "translation-side-by-side",
        /// 翻译选区(Ctrl+Shift+T;编辑器)。
        TranslateSelection = "translate-selection",
        /// 查找(Ctrl+F;编辑器)。
        Find = "find",
        /// 查找替换(Ctrl+H;编辑器)。
        Replace = "replace",
    }
}

/// 快捷键页的分组(顺序即展示顺序)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    App,
    Document,
    View,
    Translation,
}

impl Group {
    pub(crate) const ALL: [Self; 4] = [Self::App, Self::Document, Self::View, Self::Translation];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::App => "settings-shortcuts-app",
            Self::Document => "settings-shortcuts-document",
            Self::View => "settings-shortcuts-view",
            Self::Translation => "settings-shortcuts-translation",
        }
    }
}

/// 一条动作:配置键 / 界面名称 / 分组 / 默认键位 / 动作。
pub(crate) struct Def {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) group: Group,
    pub(crate) default: &'static str,
    pub(crate) action: Action,
}

/// 动作默认键位(DEFS;录制后按 `config.shortcuts` 覆盖)。
pub(crate) const DEFS: &[Def] = &[
    Def {
        id: "save",
        label: "menu-save",
        group: Group::Document,
        default: "mod-s",
        action: Action::Save,
    },
    Def {
        id: "save_as",
        label: "menu-save-as",
        group: Group::Document,
        default: "mod-shift-s",
        action: Action::SaveAs,
    },
    Def {
        id: "open_file",
        label: "menu-open-file",
        group: Group::Document,
        default: "mod-o",
        action: Action::OpenFile,
    },
    Def {
        id: "add_folder",
        label: "workspace-add-folder",
        group: Group::Document,
        default: "mod-shift-o",
        action: Action::AddFolder,
    },
    Def {
        id: "find",
        label: "settings-shortcut-find",
        group: Group::Document,
        default: "mod-f",
        action: Action::Find,
    },
    Def {
        id: "replace",
        label: "settings-shortcut-replace",
        group: Group::Document,
        default: "mod-h",
        action: Action::Replace,
    },
    Def {
        id: "bold",
        label: "settings-editor-selection-bold",
        group: Group::Document,
        default: "mod-b",
        action: Action::Bold,
    },
    Def {
        id: "italic",
        label: "settings-editor-selection-italic",
        group: Group::Document,
        default: "mod-i",
        action: Action::Italic,
    },
    Def {
        id: "strikethrough",
        label: "settings-editor-selection-strike",
        group: Group::Document,
        default: "mod-shift-d",
        action: Action::Strikethrough,
    },
    Def {
        id: "highlight",
        label: "settings-editor-selection-highlight",
        group: Group::Document,
        default: "mod-shift-h",
        action: Action::Highlight,
    },
    Def {
        id: "inline_code",
        label: "settings-editor-selection-code",
        group: Group::Document,
        default: "mod-`",
        action: Action::InlineCode,
    },
    Def {
        id: "link",
        label: "settings-editor-selection-link",
        group: Group::Document,
        default: "mod-k",
        action: Action::Link,
    },
    Def {
        id: "new_document",
        label: "workspace-new-document",
        group: Group::App,
        default: "mod-n",
        action: Action::NewDocument,
    },
    Def {
        id: "toggle_sidebar",
        label: "workspace-toggle-sidebar",
        group: Group::App,
        default: "mod-]",
        action: Action::ToggleSidebar,
    },
    Def {
        id: "settings",
        label: "workspace-settings",
        group: Group::App,
        default: "mod-,",
        action: Action::Settings,
    },
    Def {
        id: "layout_source",
        label: "menu-layout-source",
        group: Group::View,
        default: "mod-1",
        action: Action::LayoutSource,
    },
    Def {
        id: "layout_split",
        label: "menu-layout-split",
        group: Group::View,
        default: "mod-2",
        action: Action::LayoutSplit,
    },
    Def {
        id: "layout_preview",
        label: "menu-pane-preview",
        group: Group::View,
        default: "mod-3",
        action: Action::LayoutPreview,
    },
    Def {
        id: "translate",
        label: "menu-translate-all",
        group: Group::Translation,
        default: "mod-t",
        action: Action::Translate,
    },
    Def {
        id: "translation_replace",
        label: "menu-translation-view",
        group: Group::Translation,
        default: "mod-shift-1",
        action: Action::TranslationReplace,
    },
    Def {
        id: "translation_side_by_side",
        label: "menu-translation-side-by-side-short",
        group: Group::Translation,
        default: "mod-shift-2",
        action: Action::TranslationSideBySide,
    },
    Def {
        id: "translate_selection",
        label: "settings-translate-selection",
        group: Group::Translation,
        default: "mod-shift-t",
        action: Action::TranslateSelection,
    },
];

/// 动作默认键位表(设置页只读展示用;录制后以 `stroke` 为准)。
pub(crate) fn defs() -> &'static [Def] {
    DEFS
}

/// 动作当前生效的 keystroke 文本:配置覆盖合法时优先,否则回退默认。
pub(crate) fn stroke<'a>(config: &'a aimio_config::Config, id: &str) -> Option<&'a str> {
    bound(&config.shortcuts, id)
}

/// 覆盖表 + DEFS 默认值解析出的键位文本。
fn bound<'a>(overrides: &'a BTreeMap<String, String>, id: &str) -> Option<&'a str> {
    let def = DEFS.iter().find(|def| def.id == id)?;
    Some(overrides.get(id).map(String::as_str).unwrap_or(def.default))
}

/// `mod-shift-s` → `Ctrl+Shift+S`(设置页与悬停气泡共用,不各自美化)。
pub(crate) fn beautify(stroke: &str) -> String {
    stroke
        .split('-')
        .map(|part| match part.to_lowercase().as_str() {
            "mod" | "secondary" | "cmd" | "ctrl" | "control" => "Ctrl".to_owned(),
            "shift" => "Shift".to_owned(),
            "alt" | "option" => "Alt".to_owned(),
            other => other.to_uppercase(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// 键位冲突检测(发现 20c):除 `id` 之外已有动作的**生效键位**等于 `stroke` 时返回那个动作 id。
///
/// 生效键位 = 配置覆盖优先、否则 DEFS 默认(与 [`keymap`] 同一套解析)——即使新键位
/// 还没写进覆盖表,也会顶掉别的动作仍在用的默认键,所以必须按生效值比。
/// 两边都按 `Shortcut` 解析后比较，`mod-s` 与 `ctrl-s` 这类同义写法视为同一键。
fn conflicting_action(
    overrides: &BTreeMap<String, String>,
    id: &str,
    stroke: &str,
) -> Option<&'static str> {
    let wanted = cpui::Shortcut::parse(stroke)?;
    DEFS.iter()
        .find(|def| {
            def.id != id && bound(overrides, def.id).and_then(cpui::Shortcut::parse) == Some(wanted)
        })
        .map(|def| def.id)
}

/// 菜单项右侧的快捷键(cpui 按平台格式化:Windows `Ctrl+Shift+S`)。
pub(crate) fn hint(config: &aimio_config::Config, id: &str) -> Option<cpui::Shortcut> {
    cpui::Shortcut::parse(stroke(config, id)?)
}

/// 悬停气泡文案:动作有键位时拼成「标签 (Ctrl+S)」。
pub(crate) fn tooltip(
    config: &aimio_config::Config,
    id: &str,
    label: impl std::fmt::Display,
) -> String {
    match stroke(config, id) {
        Some(keys) => format!("{label} ({})", beautify(keys)),
        None => label.to_string(),
    }
}

/// 构建键位表:默认键 + 配置覆盖(动作名 → keystroke 文本;覆盖项解析失败则忽略,
/// 保持原版「坏键位不崩」口径)。
pub(crate) fn keymap(shortcuts: &BTreeMap<String, String>) -> Keymap {
    let mut keymap = Keymap::new();
    for def in DEFS {
        keymap = keymap.bind(def.default, def.action);
    }
    if shortcuts.is_empty() {
        return keymap;
    }
    let text: String = shortcuts
        .iter()
        .map(|(name, key)| format!("{name} = {key}\n"))
        .collect();
    let (overridden, _problems) = keymap.with_overrides::<Action>(&text);
    overridden
}

/// 每帧处理动作(`ui.action()` 消费快捷键)。
pub(crate) fn handle_actions(app: &mut App, ui: &mut Ui<'_>) {
    if ui.action(Action::Save) {
        app.save();
    }
    if ui.action(Action::SaveAs) {
        app.prompt_save_as(ui);
    }
    if ui.action(Action::OpenFile) {
        app.prompt_open_file(ui);
    }
    if ui.action(Action::NewDocument)
        && let Some(dir) = app.active_workspace.clone().or_else(|| {
            app.document_path
                .as_deref()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        })
    {
        app.create_document(dir);
    }
    if ui.action(Action::AddFolder) {
        app.dialogs.open(
            ui,
            crate::shell::dialogs::FileAction::AddFolder,
            crate::shell::dialogs::FileRequest::Folder,
        );
    }
    if ui.action(Action::ToggleSidebar) {
        app.sidebar_open = !app.sidebar_open;
    }
    if ui.action(Action::Settings) {
        app.toggle_settings();
    }
    if ui.action(Action::LayoutSource) {
        app.set_layout(Layout::Source);
    }
    if ui.action(Action::LayoutSplit) {
        app.set_layout(Layout::Split);
    }
    if ui.action(Action::LayoutPreview) {
        app.set_layout(Layout::Preview);
    }
    if ui.action(Action::Translate) {
        app.toggle_translation(ui);
    }
    if ui.action(Action::TranslationReplace) {
        app.set_translation_view(false, ui);
    }
    if ui.action(Action::TranslationSideBySide) {
        app.set_translation_view(true, ui);
    }
    if ui.action(Action::TranslateSelection) {
        app.translate_selection(ui);
    }
    // 编辑器命令:作用于上一帧渲染的 textarea response(见 editor_commands)。
    // 查找条只在源码编辑器列渲染:预览/宫格/主页/设置下快捷键不改变隐藏的查找状态。
    if ui.action(Action::Find) && editor_visible(app) {
        app.toggle_find();
    }
    if ui.action(Action::Replace) && editor_visible(app) {
        app.toggle_replace();
    }
    if ui.action(Action::Bold) {
        if app.is_editing_page() {
            app.rich_toggle_format(aimio_richtext::FormatMark::Bold);
        } else {
            app.toggle_selection_wrap("**");
        }
    }
    if ui.action(Action::Italic) {
        if app.is_editing_page() {
            app.rich_toggle_format(aimio_richtext::FormatMark::Italic);
        } else {
            app.toggle_selection_wrap("*");
        }
    }
    if ui.action(Action::Strikethrough) {
        if app.is_editing_page() {
            app.rich_toggle_format(aimio_richtext::FormatMark::Delete);
        } else {
            app.toggle_selection_wrap("~~");
        }
    }
    if ui.action(Action::Highlight) {
        if app.is_editing_page() {
            app.rich_toggle_format(aimio_richtext::FormatMark::Highlight);
        } else {
            app.toggle_selection_wrap("==");
        }
    }
    if ui.action(Action::InlineCode) {
        if app.is_editing_page() {
            app.rich_toggle_format(aimio_richtext::FormatMark::Code);
        } else {
            app.toggle_selection_wrap("`");
        }
    }
    if ui.action(Action::Link) {
        if app.is_editing_page() {
            app.rich_open_link();
        } else {
            app.insert_selection_link();
        }
    }
}

/// 源码编辑器是否在屏幕上（查找/替换仅对编辑器有效；预览/宫格/主页无查找条）。
fn editor_visible(app: &App) -> bool {
    app.main_view == MainView::Document
        && app.active_surface() == ActiveSurface::LibraryContent
        && matches!(app.document, Document::Loaded { .. })
        && app.layout != Layout::Preview
}

/// 录制:/点击键位按钮后,下一组按键写入配置并重建键位表;Escape 取消。
///
/// 键位已被其他动作占用时**拒绝并提示**(发现 20c):不走静默覆盖——那会让原动作
/// 凭空失效;也不弹替换确认(多一步交互,表里没有任何动作不可恢复,保守优先)。
/// 用户想换键先给原动作解绑(恢复默认)再录。
pub(crate) fn handle_capture(app: &mut App, ui: &mut Ui<'_>) {
    let Some(id) = app.shortcut_capture else {
        return;
    };
    if ui.take_key(cpui::Key::Escape) {
        app.shortcut_capture = None;
        return;
    }
    let Some(shortcut) = ui.input().shortcuts.first().copied() else {
        return;
    };
    // 配置与 keymap 覆盖表共用 cpui 的 `-` 语法（`mod-shift-s`）；Display 形式
    // （`Ctrl+Shift+S`）解析不了，存进去会静默失效。
    let Some(stroke) = shortcut.to_text() else {
        app.shortcut_capture = None;
        return;
    };
    // 冲突即拒绝:配置与键位表都不动,退出录制态,toast 说明被谁占用。
    if let Some(conflict) = conflicting_action(&app.config.shortcuts, id, &stroke) {
        let label = DEFS
            .iter()
            .find(|def| def.id == conflict)
            .map(|def| def.label)
            .unwrap_or(conflict);
        app.message = Some(t!("settings-shortcut-conflict", action = label).to_string());
        app.shortcut_capture = None;
        return;
    }
    app.config.shortcuts.insert(id.to_owned(), stroke);
    ui.set_keymap(keymap(&app.config.shortcuts));
    app.shortcut_capture = None;
    crate::settings::config_store::save_config(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_hints_use_defaults_and_overrides() {
        let mut overrides = BTreeMap::new();
        assert_eq!(bound(&overrides, "save"), Some("mod-s"));
        assert_eq!(bound(&overrides, "missing_action"), None);
        overrides.insert("save".to_owned(), "alt-s".to_owned());
        let stroke = bound(&overrides, "save").unwrap();
        assert_eq!(beautify(stroke), "Alt+S");
        assert!(cpui::Shortcut::parse(stroke).is_some());
    }

    #[test]
    fn capture_rejects_a_stroke_already_bound_to_another_action() {
        // 发现 20c:把已有键位绑到第二个动作必须被检测出来(拒绝并提示),不能静默覆盖。
        // 默认表就冲突:save 默认 mod-s,save_as 录 mod-s 撞上 save。
        assert_eq!(
            conflicting_action(&BTreeMap::new(), "save_as", "mod-s"),
            Some("save")
        );
        // 同动作自己的键位不算冲突(重复录制同一动作)。
        assert_eq!(conflicting_action(&BTreeMap::new(), "save", "mod-s"), None);
        // 覆盖表也要算:save 被改到 alt-s 后,save_as 录 alt-s 撞的是覆盖后的 save,
        // 而它原来的默认 mod-s 已让出、不再算冲突。
        let mut overrides = BTreeMap::new();
        overrides.insert("save".to_owned(), "alt-s".to_owned());
        assert_eq!(
            conflicting_action(&overrides, "save_as", "alt-s"),
            Some("save")
        );
        assert_eq!(conflicting_action(&overrides, "save_as", "mod-s"), None);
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
            conflicting_action(&BTreeMap::new(), "save_as", &canonical),
            Some("save")
        );
        let shifted = cpui::Shortcut::command('s').shift();
        assert_eq!(shifted.to_text().as_deref(), Some("mod-shift-s"));
        assert_eq!(
            cpui::Shortcut::parse(shifted.to_text().as_deref().unwrap()),
            Some(shifted)
        );
    }
}
