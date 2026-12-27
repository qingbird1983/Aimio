//! 单实例与外部文件转发的 App 适配。
//!
//! 互斥、命名管道 IPC 与路径转发归 `aimio-platform`（零 UI）；此处保留
//! 系统消息框（MessageBoxW）与把转发路径落到工作区/文档的 UI 适配。

use crate::app::App;

pub(crate) use aimio_platform::{
    Launch, acquire, send_bridge_to_running, send_focus_to_running, send_to_running,
};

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
    let caption: Vec<u16> = std::ffi::OsStr::new("Aimio")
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
    message_box("Aimio 已在运行，请使用已打开的窗口。", false);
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
    if incoming.paths.is_empty() && incoming.bridge.is_empty() && !incoming.focus {
        return;
    }
    let Some(route) = incoming_route(app, control.windows()) else {
        return;
    };
    deliver_incoming(app, route, incoming.paths);
    deliver_bridge(app, route, incoming.bridge);
    // 路径转发、GUI-bridge 与无路径重新启动（双击桌面图标）都恢复置前实际落点窗口：
    // 主窗口关闭后落到存活文档子窗口，不能对失效的 MAIN 调 focus_window（审计 36 Nice）。
    control.focus_window(route);
}

/// 把 GUI-bridge 动作投递到落点会话的待执行队列（白名单之外的 id 丢弃）。
fn deliver_bridge(app: &mut App, route: cpui::Window, actions: Vec<String>) {
    if actions.is_empty() {
        return;
    }
    let target = if route == cpui::Window::MAIN {
        &mut *app
    } else {
        let Some(child) = app.doc_windows.session(route) else {
            return;
        };
        child
    };
    for action in actions {
        if aimio_actions::is_gui_bridge(&action) && !target.pending_bridge.contains(&action) {
            target.pending_bridge.push(action);
        }
    }
}

/// 消费待执行的 GUI-bridge 动作（每帧在快捷键动作之后、录制/lightbox 之外调用）。
///
/// 与本地键同一纪律（审计 39 Should 6）：拖拽排序期间整队挂起；quick-open 弹层
/// 打开时只消费 quick-open（再按即关闭），其余动作留下帧——远程触发不得比
/// 本地键盘权力更大，弹层/拖拽态不被叠加上打断。
pub(crate) fn apply_pending_bridge(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.pending_bridge.is_empty() || app.rich_editor.block_drag_engaged() {
        return;
    }
    let mut deferred = Vec::new();
    for action in std::mem::take(&mut app.pending_bridge) {
        if app.quick_open_open && !matches!(bridge_action(&action), Some(BridgeAction::QuickOpen)) {
            deferred.push(action);
            continue;
        }
        apply_bridge_action(app, ui, &action);
    }
    app.pending_bridge = deferred;
}

fn apply_bridge_action(app: &mut App, ui: &mut cpui::Ui<'_>, action: &str) {
    match bridge_action(action) {
        Some(BridgeAction::ToggleSidebar) => app.sidebar_open = !app.sidebar_open,
        Some(BridgeAction::Settings) => {
            crate::gallery::snapshot::toggle_settings_with_transition(app, ui);
        }
        Some(BridgeAction::QuickOpen) => {
            if app.quick_open_open {
                crate::shell::quick_open::close(app, ui);
            } else {
                crate::shell::quick_open::open(app, ui);
            }
        }
        Some(BridgeAction::LayoutSource) => app.set_layout(crate::app::Layout::Source),
        Some(BridgeAction::LayoutSplit) => app.set_layout(crate::app::Layout::Split),
        Some(BridgeAction::LayoutPreview) => app.set_layout(crate::app::Layout::Preview),
        None => {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BridgeAction {
    ToggleSidebar,
    Settings,
    QuickOpen,
    LayoutSource,
    LayoutSplit,
    LayoutPreview,
}

/// 注册表白名单 -> app 分派（测试锁定与 `GUI_BRIDGE_ACTIONS` 一致）。
fn bridge_action(id: &str) -> Option<BridgeAction> {
    match id {
        "toggle-sidebar" => Some(BridgeAction::ToggleSidebar),
        "settings" => Some(BridgeAction::Settings),
        "quick-open" => Some(BridgeAction::QuickOpen),
        "layout-source" => Some(BridgeAction::LayoutSource),
        "layout-split" => Some(BridgeAction::LayoutSplit),
        "layout-preview" => Some(BridgeAction::LayoutPreview),
        _ => None,
    }
}

/// 外部打开/聚焦事件的落点：主窗口存活优先落根会话；主窗口关闭后选存活文档子窗口。
fn incoming_route(app: &App, windows: &[cpui::Window]) -> Option<cpui::Window> {
    if windows.contains(&cpui::Window::MAIN) {
        return Some(cpui::Window::MAIN);
    }
    if windows.is_empty() {
        return None;
    }
    app.doc_windows
        .sessions
        .keys()
        .copied()
        .find(|window| windows.contains(window))
}

/// 把转发路径投递到落点会话（主窗口根 App 或对应文档子会话）。
fn deliver_incoming(app: &mut App, route: cpui::Window, paths: Vec<std::path::PathBuf>) {
    if paths.is_empty() {
        return;
    }
    if route == cpui::Window::MAIN {
        for path in paths {
            apply_incoming_path(app, path);
        }
    } else if let Some(child) = app.doc_windows.session(route) {
        for path in paths {
            apply_incoming_path(child, path);
        }
    }
}

fn apply_incoming_path(app: &mut App, raw: std::path::PathBuf) {
    let path = crate::workspace::absolute(&crate::workspace::native(&raw));
    if path.is_dir() {
        crate::workspace::sidebar::add_workspace(app, path);
    } else if path.is_file() {
        app.open_external_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incoming_routes_to_surviving_child_when_main_is_closed() {
        let root = std::env::temp_dir().join(format!(
            "aimio-incoming-route-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let target = root.join("target.md");
        std::fs::write(&target, "# Target\n").unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        let child_window = cpui::Window::named(("doc", 0));
        let child = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.doc_windows
            .sessions
            .insert(child_window, Box::new(child));

        assert_eq!(
            incoming_route(&app, &[cpui::Window::MAIN, child_window]),
            Some(cpui::Window::MAIN),
            "open main window keeps receiving external opens"
        );
        assert_eq!(
            incoming_route(&app, &[child_window]),
            Some(child_window),
            "main closed: external open routes to the surviving document window"
        );
        assert_eq!(incoming_route(&app, &[]), None);

        deliver_incoming(&mut app, child_window, vec![target.clone()]);
        assert!(
            app.document_path.is_none(),
            "root session must not silently load a document when MAIN is closed"
        );
        assert_eq!(
            app.doc_windows
                .session(child_window)
                .and_then(|child| child.document_path.as_deref()),
            Some(target.as_path()),
            "the visible child session opens the forwarded document"
        );
        deliver_bridge(
            &mut app,
            child_window,
            vec!["toggle-sidebar".to_owned(), "save".to_owned()],
        );
        assert!(app.pending_bridge.is_empty(), "root session untouched");
        assert_eq!(
            app.doc_windows
                .session(child_window)
                .map(|child| child.pending_bridge.clone())
                .unwrap_or_default(),
            vec!["toggle-sidebar".to_owned()],
            "only whitelisted bridge actions reach the routed session"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn bridge_dispatch_covers_the_registry_whitelist() {
        for id in aimio_actions::GUI_BRIDGE_ACTIONS {
            assert!(
                bridge_action(id).is_some(),
                "app bridge dispatch missing registry action {id}"
            );
        }
        assert!(bridge_action("save").is_none());
        assert!(bridge_action("edit").is_none());
    }
}
