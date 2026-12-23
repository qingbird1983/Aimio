//! 单实例与外部文件转发的 App 适配。
//!
//! 互斥、命名管道 IPC 与路径转发归 `aimio-platform`（零 UI）；此处保留
//! 系统消息框（MessageBoxW）与把转发路径落到工作区/文档的 UI 适配。

use crate::app::App;

pub(crate) use aimio_platform::{Launch, acquire, send_focus_to_running, send_to_running};

#[cfg(windows)]
pub(crate) fn message_box(text: &str, warning: bool) {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            window: *mut c_void,
            text: *const u16,
            caption: *const u16,
            flags: u32,
        ) -> i32;
    }

    const MB_OK: u32 = 0;
    const MB_ICONINFORMATION: u32 = 0x40;
    const MB_ICONWARNING: u32 = 0x30;

    let text: Vec<u16> = std::ffi::OsStr::new(text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let caption: Vec<u16> = std::ffi::OsStr::new("Aimio-MD")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: 两个字符串都以 NUL 结尾，且在当前调用期间有效。
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_OK
                | if warning {
                    MB_ICONWARNING
                } else {
                    MB_ICONINFORMATION
                },
        );
    }
}

#[cfg(not(windows))]
pub(crate) fn message_box(_text: &str, _warning: bool) {}

pub(crate) fn notify_running() {
    message_box("Aimio-MD 已在运行，请使用已打开的窗口。", false);
}

pub(crate) fn start_incoming() {
    aimio_platform::start_incoming();
}

/// 每帧收走转发过来的路径（外部文件/外部文件夹打开，文件管理器重开）。
///
/// 必须挂在 `App::update`（不是 `App::ui`）：Windows 上窗口最小化时 cpui 不再跑 `ui`，
/// 只有 `update` 仍随 waker 运行；收到路径后恢复并置前窗口，否则第二实例打开文档时
/// 窗口不会自动弹出（且路径要等用户手动还原后才处理）。
pub(crate) fn poll_incoming(app: &mut App, control: &mut cpui::AppControl<'_>) {
    if !aimio_platform::waker_registered() {
        let waker = control.waker();
        aimio_platform::set_waker(Box::new(move || waker.wake()));
    }
    let incoming = aimio_platform::take_incoming();
    if incoming.paths.is_empty() && !incoming.focus {
        return;
    }
    for path in incoming.paths {
        let path = crate::workspace::absolute(&crate::workspace::native(&path));
        if path.is_dir() {
            crate::workspace::sidebar::add_workspace(app, path);
        } else if path.is_file() {
            app.open_external_file(path);
        }
    }
    // 路径转发与无路径重新启动（双击桌面图标）都恢复并置前已有主窗口。
    control.focus_window(cpui::Window::MAIN);
}
