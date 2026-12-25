//! 文档窗口（Phase-22 十一轮）：编辑页 Ctrl/Command+点击本地 Markdown 链接时，
//! 在 cpui 新窗口里打开目标文档；每个子窗口挂一份独立 `App` 会话，不改当前窗口的编辑状态。
//!
//! cpui 所有窗口共用同一个 `App`，`App::ui` 每帧按 `ui.window()` 分派；子会话各自维护
//! 文档/编辑/侧栏状态，`App::update` / `close_requested` 也按窗口分派与回收。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use aimio_config::Config;
use aimio_translate::TranslationProvider;
use cpui::{Options, Ui, Window};

use crate::app::{App, Layout};

/// 排队的「新窗口打开文档」请求。
struct PendingDoc {
    path: PathBuf,
    anchor: Option<String>,
}

/// 所有文档子窗口：待兑现请求 + 窗口 → 独立会话。
#[derive(Default)]
pub(crate) struct DocWindows {
    next_id: u64,
    pending: Vec<PendingDoc>,
    /// 子窗口 → 独立 `App` 会话（主窗口不在此表）。
    pub(crate) sessions: HashMap<Window, Box<App>>,
}

impl DocWindows {
    /// 排入一个请求：主窗口下一帧末尾兑现（Ctrl+点击只改这里，不碰当前文档状态）。
    pub(crate) fn queue(&mut self, path: PathBuf, anchor: Option<String>) {
        self.pending.push(PendingDoc { path, anchor });
    }

    /// 当前正在构建的窗口若属于文档子窗口，返回它的独立会话。
    pub(crate) fn session(&mut self, window: Window) -> Option<&mut App> {
        self.sessions.get_mut(&window).map(Box::as_mut)
    }

    /// 关窗事件后回收已关闭窗口的会话（保留打开中的 MAIN 与子窗口）。
    pub(crate) fn retain(&mut self, windows: &[Window]) {
        self.sessions.retain(|window, _| windows.contains(window));
    }
}

/// 主窗口帧末尾兑现排队的打开请求：`ui.open_window` 开独立新窗并挂独立会话。
/// 字段级传参避免借用整个 `App`。
pub(crate) fn drain(
    doc_windows: &mut DocWindows,
    config: &Config,
    mock: bool,
    provider: &Option<Arc<dyn TranslationProvider>>,
    ui: &mut Ui<'_>,
) {
    for request in std::mem::take(&mut doc_windows.pending) {
        let window = Window::named(("doc", doc_windows.next_id));
        doc_windows.next_id += 1;
        ui.open_window(window, window_options(&request.path));
        let child = new_document_session(config, mock, provider, request);
        doc_windows.sessions.insert(window, Box::new(child));
    }
}

fn window_options(path: &std::path::Path) -> Options {
    let title = path.file_name().map_or_else(
        || crate::workspace::document::APP_NAME.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let options = Options::new(title)
        .size(crate::boot::WINDOW_WIDTH, crate::boot::WINDOW_HEIGHT)
        .min_size(
            crate::boot::WINDOW_MIN_WIDTH,
            crate::boot::WINDOW_MIN_HEIGHT,
        )
        .centered()
        .decorations(false)
        .app_id("Aimio-MD");
    match cpui::Bitmap::from_png(include_bytes!("../assets/brand/aimio-md.png")) {
        Ok(icon) => options.icon(icon),
        Err(_) => options,
    }
}

fn new_document_session(
    config: &Config,
    mock: bool,
    provider: &Option<Arc<dyn TranslationProvider>>,
    request: PendingDoc,
) -> App {
    // 子会话不写配置文件（config_file=None，避免与主窗口并发覆盖），
    // 不跑启动维护/IPC（startup_done=true 直接进文档加载）。
    let mut child = App::new(None, mock, config.clone(), None, None, provider.clone());
    child.startup_done = true;
    child.open_document(request.path);
    // 与来源编辑页一致：文档解析就绪后自动解锁进入所见即所得编辑页。
    child.layout = Layout::Preview;
    child.pending_anchor = request.anchor;
    child.offscreen_unlock = true;
    child
}
