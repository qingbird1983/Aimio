//! Aimio-MD 的 UI 层——整个工程唯一接触 cpui 的 crate(分层红线,standards/01 §2)。
//!
//! 逻辑层(`aimio-md` / `aimio-translate` / `aimio-config` / `aimio-i18n` /
//! `aimio-update`)全部零 UI 依赖;本 crate 只做窗口、组件组装与界面编排。
//! UI 框架是 immediate-mode:状态直接放在 [`app::App`] 结构体上,
//! 每帧由 [`cpui::App::ui`] 重新声明整个界面。
//!
//! 模块职责与文件行数上限(≤600 行)见 `AGENTS.md`。

mod app;
mod boot;
mod components;
mod config_store;
mod document;
mod document_theme;
mod editor_commands;
mod file_ops;
mod gallery;
mod md_image;
mod md_inline;
mod md_view;
mod md_window;
mod menu;
mod menu_actions;
mod motion;
mod notice;
mod outline;
mod panes;
mod prompts;
mod save;
mod settings;
mod settings_editor;
mod settings_editor_models;
mod settings_probe;
mod settings_provider;
mod settings_shortcuts;
mod settings_translation;
mod shortcuts;
mod sidebar;
mod sidebar_row;
mod sidebar_tree;
mod single_instance;
mod status_bar;
mod title_bar;
mod tokens;
mod transition;
mod translate;
mod translate_export;
mod translate_group;
mod translate_run;
mod translate_view;
mod translate_window;
// 纯逻辑迁入(原 aimio-app 同名文件,零 UI 依赖)。
mod body_width;
mod document_trail;
mod file_ops_fs;
mod find_replace;
mod workspace;

/// 对外唯一入口(原版约定:lib.rs 只导出 `boot::run`)。
pub use boot::run;

/// 离屏自检入口(`examples/shot.rs`,ADR-0002):按页面名构造无窗口 App。
/// 不属于对外 API;正式产物不使用。
#[doc(hidden)]
pub fn offscreen(
    page: &str,
    path: Option<std::path::PathBuf>,
    workspace: Option<std::path::PathBuf>,
    dark: bool,
) -> impl cpui::App {
    boot::offscreen(page, path, workspace, dark)
}

/// 应用主题(离屏自检与实机同一套 token,截图才可信)。
#[doc(hidden)]
pub fn theme(dark: bool) -> cpui::Theme {
    tokens::app_theme(dark)
}
