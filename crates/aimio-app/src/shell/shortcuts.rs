//! 全局快捷键：动作元数据真源在 `aimio_actions::ACTIONS`，分组供设置页快捷键表。
//!
//! 动作 id 即配置覆盖表的键（`config.shortcuts`，小写连字符）；旧配置下划线键在读取时归一
//! （见 `aimio_config::Config`）。录制与恢复默认在设置 › 快捷键。

use aimio_i18n::t;
use std::collections::BTreeMap;

use cpui::{Keymap, Ui};

use crate::app::{ActiveSurface, App, Layout, MainView};
use crate::workspace::document::Document;

use super::shortcuts_defs::{Action, action_for};
pub(crate) use aimio_actions::{ActionSpec, Group};

/// 全部动作（设置页只读展示用；录制后以 `stroke` 为准）。
pub(crate) fn defs() -> &'static [ActionSpec] {
    aimio_actions::ACTIONS
}

/// 动作显示名：注册表 label key → 当前语言文案。
pub(crate) fn label(id: &'static str) -> &'static str {
    aimio_actions::action(id)
        .map(|spec| aimio_i18n::tr(spec.label))
        .unwrap_or(id)
}

/// 动作当前生效的 keystroke 文本:配置覆盖合法时优先,否则回退默认。
pub(crate) fn stroke<'a>(config: &'a aimio_config::Config, id: &str) -> Option<&'a str> {
    bound(&config.shortcuts, id)
}

/// 覆盖表 + 注册表默认值解析出的键位文本；空默认值表示未绑定。
fn bound<'a>(overrides: &'a BTreeMap<String, String>, id: &str) -> Option<&'a str> {
    let spec = aimio_actions::action(id)?;
    let stroke = overrides
        .get(id)
        .map(String::as_str)
        .unwrap_or(spec.default);
    (!stroke.is_empty()).then_some(stroke)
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
/// 生效键位 = 配置覆盖优先、否则注册表默认(与 [`keymap`] 同一套解析)——即使新键位
/// 还没写进覆盖表,也会顶掉别的动作仍在用的默认键,所以必须按生效值比。
/// 两边都按 `Shortcut` 解析后比较，`mod-s` 与 `ctrl-s` 这类同义写法视为同一键。
fn conflicting_action(
    overrides: &BTreeMap<String, String>,
    id: &str,
    stroke: &str,
) -> Option<&'static str> {
    let wanted = cpui::Shortcut::parse(stroke)?;
    aimio_actions::ACTIONS
        .iter()
        .find(|spec| {
            spec.id != id
                && bound(overrides, spec.id).and_then(cpui::Shortcut::parse) == Some(wanted)
        })
        .map(|spec| spec.id)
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
/// 保持原版「坏键位不崩」口径)。旧配置下划线键在此再归一一次(容错直接传入的旧覆盖表)。
pub(crate) fn keymap(shortcuts: &BTreeMap<String, String>) -> Keymap {
    let mut keymap = Keymap::new();
    for spec in aimio_actions::ACTIONS {
        if spec.default.is_empty() {
            continue;
        }
        if let Some(action) = action_for(spec.id) {
            keymap = keymap.bind(spec.default, action);
        }
    }
    if shortcuts.is_empty() {
        return keymap;
    }
    let text: String = shortcuts
        .iter()
        .map(|(id, key)| {
            let id = aimio_actions::canonical_id(id);
            let name = action_for(&id)
                .map(cpui::Action::name)
                .unwrap_or(id.as_str())
                .to_owned();
            format!("{name} = {key}\n")
        })
        .collect();
    let (overridden, _problems) = keymap.with_overrides::<Action>(&text);
    overridden
}

/// 每帧处理动作(`ui.action()` 消费快捷键)。
pub(crate) fn handle_actions(app: &mut App, ui: &mut Ui<'_>) {
    // 拖拽块排序期间阻断其它全局动作（Esc 取消由编辑页拖拽层消费）。
    if app.rich_editor.block_drag_engaged() {
        return;
    }
    // 快速打开弹层打开期间阻断其它全局动作：只允许 Ctrl+P 再按一次关闭（Phase-17）。
    if app.quick_open_open {
        if ui.action(Action::QuickOpen) {
            crate::shell::quick_open::close(app, ui);
        }
        return;
    }
    if ui.action(Action::QuickOpen) {
        crate::shell::quick_open::open(app, ui);
        return;
    }
    handle_nav_actions(app, ui);
    // 只读查看器（Phase-28）：只响应打开/添加/侧栏/设置/查找；保存/编辑/翻译/布局/导出等一律禁用。
    if app.is_read_only_viewer() {
        handle_viewer_actions(app, ui);
        return;
    }
    if ui.action(Action::Save) {
        app.save();
    }
    if ui.action(Action::SaveAs) {
        app.prompt_save_as(ui);
    }
    if ui.action(Action::OpenFile) {
        app.prompt_open_file(ui);
    }
    if ui.action(Action::NewDocument) {
        app.new_document_flow(ui);
    }
    if ui.action(Action::AddFolder) {
        app.dialogs.open(
            ui,
            crate::shell::dialogs::FileAction::AddFolder,
            crate::shell::dialogs::FileRequest::Folder,
        );
    }
    if ui.action(Action::ExportTranslation) {
        app.export();
    }
    if ui.action(Action::ExportTo) {
        app.prompt_export_to(ui);
    }
    if ui.action(Action::ToggleSidebar) {
        app.sidebar_open = !app.sidebar_open;
    }
    if ui.action(Action::Settings) {
        crate::gallery::snapshot::toggle_settings_with_transition(app, ui);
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
    // 编辑页走自己的 `RichEditorState.find`（与源码查找状态互不污染）。
    if ui.action(Action::Find) {
        if app.is_editing_page() {
            app.rich_toggle_find();
        } else if editor_visible(app) {
            app.toggle_find();
        }
    }
    if ui.action(Action::Replace) {
        if app.is_editing_page() {
            app.rich_toggle_replace();
        } else if editor_visible(app) {
            app.toggle_replace();
        }
    }
    if ui.action(Action::Bold) {
        if app.is_editing_page() {
            app.rich_toggle_format(aimio_markdown::document::FormatMark::Bold);
        } else {
            app.toggle_selection_wrap("**");
        }
    }
    if ui.action(Action::Italic) {
        if app.is_editing_page() {
            app.rich_toggle_format(aimio_markdown::document::FormatMark::Italic);
        } else {
            app.toggle_selection_wrap("*");
        }
    }
    if ui.action(Action::Strikethrough) {
        if app.is_editing_page() {
            app.rich_toggle_format(aimio_markdown::document::FormatMark::Delete);
        } else {
            app.toggle_selection_wrap("~~");
        }
    }
    if ui.action(Action::Highlight) {
        if app.is_editing_page() {
            app.rich_toggle_format(aimio_markdown::document::FormatMark::Highlight);
        } else {
            app.toggle_selection_wrap("==");
        }
    }
    if ui.action(Action::InlineCode) {
        if app.is_editing_page() {
            app.rich_toggle_format(aimio_markdown::document::FormatMark::Code);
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
    for (action, target) in [
        (
            Action::BlockParagraph,
            aimio_markdown::document::BlockTarget::Paragraph,
        ),
        (
            Action::BlockHeading1,
            aimio_markdown::document::BlockTarget::Heading(1),
        ),
        (
            Action::BlockHeading2,
            aimio_markdown::document::BlockTarget::Heading(2),
        ),
        (
            Action::BlockHeading3,
            aimio_markdown::document::BlockTarget::Heading(3),
        ),
        (
            Action::BlockHeading4,
            aimio_markdown::document::BlockTarget::Heading(4),
        ),
        (
            Action::BlockHeading5,
            aimio_markdown::document::BlockTarget::Heading(5),
        ),
        (
            Action::BlockHeading6,
            aimio_markdown::document::BlockTarget::Heading(6),
        ),
    ] {
        if ui.action(action) {
            app.rich_convert_block(target);
        }
    }
    // 块移动：默认 Alt+↑/↓ 被 cpui 视作编辑键，由编辑页 `input` 消费执行（见 `richtext/input.rs`）；
    // 这里处理用户改录制为非编辑键（字符组合等）时的全局动作路径。
    if ui.action(Action::BlockMoveUp) {
        app.rich_move_block(aimio_markdown::document::BlockMove::Up);
    }
    if ui.action(Action::BlockMoveDown) {
        app.rich_move_block(aimio_markdown::document::BlockMove::Down);
    }
    if ui.action(Action::BlockCopyMarkdown) {
        app.rich_copy_block_markdown(ui);
    }
    if ui.action(Action::BlockDelete) {
        app.rich_delete_block();
    }
}

/// 页面导航动作（主页 / 后退 / 前进）：设置页屏蔽（左上按钮组也不显示）。
fn handle_nav_actions(app: &mut App, ui: &mut Ui<'_>) {
    if app.main_view == MainView::Settings {
        return;
    }
    if ui.action(Action::NavHome) && app.active_surface() != ActiveSurface::Home {
        app.enter_home();
        crate::gallery::transition::start(app);
    }
    if ui.action(Action::NavBack) && app.nav_back() {
        crate::gallery::transition::start(app);
    }
    if ui.action(Action::NavForward) && app.nav_forward() {
        crate::gallery::transition::start(app);
    }
}

/// 只读查看器可用的全局动作（Phase-28）。
fn handle_viewer_actions(app: &mut App, ui: &mut Ui<'_>) {
    if ui.action(Action::OpenFile) {
        app.prompt_open_file(ui);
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
        crate::gallery::snapshot::toggle_settings_with_transition(app, ui);
    }
    if ui.action(Action::Find) && app.is_text_viewer() {
        app.toggle_find();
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
    let id = aimio_actions::canonical_id(id);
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
    if let Some(conflict) = conflicting_action(&app.config.shortcuts, &id, &stroke) {
        let label = crate::shell::shortcuts::label(conflict);
        app.message = Some(t!("settings-shortcut-conflict", action = label).to_string());
        app.shortcut_capture = None;
        return;
    }
    app.config.shortcuts.insert(id, stroke);
    ui.set_keymap(keymap(&app.config.shortcuts));
    app.shortcut_capture = None;
    crate::settings::config_store::save_config(app);
}

#[cfg(test)]
#[path = "shortcuts_tests.rs"]
mod tests;
