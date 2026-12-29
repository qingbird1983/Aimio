//! 窗口壳：顶栏、菜单、快捷键、文件操作对话框与通知。
//!
//! 只放窗口级界面，不放页面内容；跨组引用走 `crate::<组>::<模块>`。

pub(crate) mod dialogs;
pub(crate) mod menu;
pub(crate) mod menu_actions;
pub(crate) mod more_menu;
pub(crate) mod nav_buttons;
pub(crate) mod notice;
pub(crate) mod prompts;
pub(crate) mod quick_open;
pub(crate) mod shortcuts;
pub(crate) mod shortcuts_defs;
pub(crate) mod title_bar;
