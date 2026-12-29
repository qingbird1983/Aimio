//! 通用界面基础：主题 token、通用控件与动效原语/预设。
//!
//! 本组不读 `App`、不带业务参数；任何场景都可调用。

pub(crate) mod anchor_overlay;
pub(crate) mod button_glyphs;
pub(crate) mod buttons;
pub(crate) mod components;
pub(crate) mod icons;
pub(crate) mod input;
pub(crate) mod menu_panel;
pub(crate) mod menu_row;
pub(crate) mod menu_system;
pub(crate) mod motion;
pub(crate) mod provider_logo;
pub(crate) mod provider_select;
pub(crate) mod tokens;

/// 读剪贴板文本（未命中本帧复制时会走系统剪贴板）。多线程并行读 Windows 剪贴板会触发
/// 平台堆损坏（P-049），进程内用锁串行；只在菜单打开/粘贴等事件帧调用，开销可忽略。
pub(crate) fn clipboard_text(ui: &cpui::Ui<'_>) -> Option<String> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ui.clipboard_text()
}
