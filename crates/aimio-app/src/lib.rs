//! 应用层：窗口与 gpui-kit 组件组装（编辑器 / 预览 / 对照视图 / 翻译界面）。
//!
//! 依赖边界（standards/01 §2）：组合各库 crate + gpui-kit——**gpui-kit 的接触面收在本 crate**，
//! 其余 crate 保持零框架依赖（升级 gpui-kit 时只核对本层，见方案 §6）。

mod app;
mod body_width;
mod boot;
mod document;
mod document_theme;
mod document_trail;
mod editor_commands;
mod file_dialog;
mod file_icons;
mod file_ops;
mod file_ops_fs;
mod frontmatter;
mod gallery;
mod gallery_card;
mod gallery_geometry;
mod gallery_paint;
mod gallery_thumb;
mod glass;
mod html_img;
mod math;
mod math_plugin;
mod menu;
mod menu_actions;
mod menu_view;
mod mermaid;
mod more_menu;
mod notice;
mod outline;
mod outline_jump;
mod outline_scroll;
mod outline_view;
mod panes;
mod prompts;
mod provider_logo;
mod rail;
mod save;
mod scroll_sync;
mod segmented;
mod settings_about;
mod settings_models;
mod settings_pages;
mod settings_provider;
mod settings_proxy;
mod settings_shortcuts;
mod settings_translation;
mod settings_values;
mod settings_view;
mod settings_widgets;
mod shortcuts;
mod sidebar;
mod sidebar_row;
mod title_bar;
mod toolbar_button;
mod translate;
mod translate_export;
mod translate_group;
mod translate_run;
mod translate_view;
mod translate_window;
mod typography;
mod update;
mod workspace;

pub use boot::run;
