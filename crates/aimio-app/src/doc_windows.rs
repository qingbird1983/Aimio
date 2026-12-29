//! 文档窗口（Phase-22 十一轮）：编辑页 Ctrl/Command+点击本地 Markdown 链接时，
//! 在 cpui 新窗口里打开目标文档；每个子窗口挂一份独立 `App` 会话，不改当前窗口的编辑状态。
//!
//! cpui 所有窗口共用同一个根 `App`，`App::ui` 每帧按 `ui.window()` 分派给子会话的
//! [`crate::app::App::ui_inner`]（不再进带分派的 trait 方法）；全部文档窗口/会话由根的
//! 唯一 [`DocWindows`] 注册表管理。子会话的 Ctrl+点击请求写入共享队列，根统一 drain
//! 分配全局唯一 id 并开窗，避免各会话各自从 0 编号造成窗口键冲突（审计 36 Must 2）。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use aimio_config::Config;
use aimio_translate::TranslationProvider;
use cpui::{Options, Ui, Window};

use crate::app::{App, Layout};

/// 排队的「新窗口打开文档」请求。
struct PendingDoc {
    path: PathBuf,
    anchor: Option<String>,
}

#[derive(Default)]
struct QueueState {
    next_id: u64,
    pending: Vec<PendingDoc>,
    /// 子会话发回根的最近列表请求（审计 43·30）：子会话不写配置（config_file=None
    /// 避免与主窗口并发写），remember 请求经共享队列发回根合并写盘。
    remembers: Vec<PathBuf>,
}

/// 文档窗口请求的跨会话共享队列（根与全部子会话指向同一份；开窗与挂会话仍只由根做）。
#[derive(Clone, Default)]
pub(crate) struct DocWindowQueue {
    state: Arc<Mutex<QueueState>>,
}

impl DocWindowQueue {
    fn queue(&self, path: PathBuf, anchor: Option<String>) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.pending.push(PendingDoc { path, anchor });
    }

    fn next_id(&self) -> u64 {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let id = state.next_id;
        state.next_id += 1;
        id
    }

    fn take(&self) -> Vec<PendingDoc> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut state.pending)
    }

    /// 子会话发回一条「记入最近打开」请求（由根会话收割合并）。
    pub(crate) fn push_remember(&self, path: PathBuf) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.remembers.push(path);
    }

    /// 根会话取走全部 remember 请求。
    pub(crate) fn take_remembers(&self) -> Vec<PathBuf> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut state.remembers)
    }
}

/// 所有文档子窗口：共享请求队列 + 窗口 → 独立会话（仅根 `App` 持有会话表）。
#[derive(Default)]
pub(crate) struct DocWindows {
    pub(crate) queue: DocWindowQueue,
    /// 子窗口 → 独立 `App` 会话（主窗口不在此表）。
    pub(crate) sessions: HashMap<Window, Box<App>>,
}

impl DocWindows {
    /// 排入一个「新窗口打开文档」请求；根下一帧（或子窗口帧根派发后）统一兑现。
    pub(crate) fn queue(&mut self, path: PathBuf, anchor: Option<String>) {
        self.queue.queue(path, anchor);
    }

    /// 当前窗口对应的文档子会话。
    pub(crate) fn session(&mut self, window: Window) -> Option<&mut App> {
        self.sessions.get_mut(&window).map(Box::as_mut)
    }

    /// 只读查看窗口对应的子会话（位图层按窗口找转场计划用）。
    pub(crate) fn session_ref(&self, window: Window) -> Option<&App> {
        self.sessions.get(&window).map(Box::as_ref)
    }

    /// 关窗事件后回收已关闭窗口的会话（保留仍打开的窗口）。
    pub(crate) fn retain(&mut self, windows: &[Window]) {
        self.sessions.retain(|window, _| windows.contains(window));
    }
}

/// 根帧末兑现共享队列里的打开请求：`ui.open_window` 开独立新窗并挂独立会话。
/// 字段级传参避免借用整个 `App`。
pub(crate) fn drain(
    doc_windows: &mut DocWindows,
    config: &Config,
    mock: bool,
    provider: &Option<Arc<dyn TranslationProvider>>,
    ui: &mut Ui<'_>,
) {
    for request in doc_windows.queue.take() {
        let window = Window::named(("doc", doc_windows.queue.next_id()));
        ui.open_window(window, window_options(&request.path));
        let child = new_document_session(
            config,
            mock,
            provider,
            request,
            &doc_windows.queue,
            ui.waker(),
        );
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
        .app_id("Aimio");
    match cpui::Bitmap::from_png(include_bytes!("../assets/brand/aimio.png")) {
        Ok(icon) => options.icon(icon),
        Err(_) => options,
    }
}

fn new_document_session(
    config: &Config,
    mock: bool,
    provider: &Option<Arc<dyn TranslationProvider>>,
    request: PendingDoc,
    queue: &DocWindowQueue,
    waker: cpui::Waker,
) -> App {
    // 子会话不写配置文件（config_file=None，避免与主窗口并发覆盖），
    // 不跑启动维护/IPC（startup_done=true 直接进文档加载）。
    let mut child = App::new(None, mock, config.clone(), None, None, provider.clone());
    child.startup_done = true;
    // 子会话的 Ctrl+点击请求共用根的队列（由根统一开窗挂会话），不各自从 0 编号。
    child.doc_windows.queue = queue.clone();
    // open_document 立即发起后台读盘：先注入有效 waker，读盘完成才能唤醒新窗口回填骨架
    // （审计 36 Should 15；App::new 时为 None）。
    child.ui_waker = Some(waker);
    child.open_document(request.path);
    // 与来源编辑页一致：文档解析就绪后自动解锁进入所见即所得编辑页。
    child.layout = Layout::Preview;
    child.pending_anchor = request.anchor;
    child.offscreen_unlock = true;
    child
}
