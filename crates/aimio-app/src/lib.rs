//! Aimio 的 UI 层——整个工程唯一接触 cpui 的 crate(分层红线,standards/01 §2)。
//!
//! 逻辑层(`aimio-markdown` / `aimio-translate` / `aimio-config` /
//! `aimio-update`)全部零 UI 依赖;本 crate 只做窗口、组件组装与界面编排。
//! UI 框架是 immediate-mode:状态直接放在 [`app::App`] 结构体上,
//! 每帧由 [`cpui::App::ui`] 重新声明整个界面。
//!
//! 模块职责与文件行数上限(≤600 行)见 `AGENTS.md`;目录分区与替换接缝见
//! `docs/architecture/02-app-modules.md`。

mod app;
mod bg_pool;
mod boot;
mod boot_offscreen;
mod doc_windows;
mod i18n;
mod paint_layer;
mod single_instance;

mod editor;
mod files;
mod gallery;
mod md_base;
mod preview;
mod richtext;
mod settings;
mod shell;
mod translate;
mod ui;
mod workspace;

/// 对外唯一入口(原版约定:lib.rs 只导出 `boot::run`)。
pub use boot::run;

/// 离屏/自检应用（与正式 App 同一状态；额外提供仅测试用的文件对话框注入钩子）。
#[doc(hidden)]
pub struct Offscreen(crate::app::App);

impl cpui::App for Offscreen {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        cpui::App::ui(&mut self.0, ui);
    }

    fn paint(&mut self, tag: u32, frame: &mut cpui::Frame<'_>, rect: cpui::Rect) {
        cpui::App::paint(&mut self.0, tag, frame, rect);
    }

    fn close_requested(&mut self, window: cpui::Window) -> bool {
        cpui::App::close_requested(&mut self.0, window)
    }
}

impl Offscreen {
    /// 测试钩子：当前等待回答的文件对话框 key（如 `"open-file"`），无则 `None`。
    #[doc(hidden)]
    pub fn dialog_request(&self) -> Option<&'static str> {
        self.0.dialogs.request()
    }

    /// 测试钩子：本地/data 图片后台解码是否仍有在途任务（Q-211 异步解码等待）。
    #[doc(hidden)]
    pub fn local_images_pending(&self) -> bool {
        self.0.local_images.has_jobs()
    }

    /// 测试钩子：文档后台读盘 / 解析是否仍在途。
    #[doc(hidden)]
    pub fn document_pending(&self) -> bool {
        let app = &self.0;
        !app.units_ready || app.load_rx.is_some() || app.parse_rx.is_some()
    }

    /// 测试钩子：全部真实后台工作（文档 / 宫格目录与根 / 文件夹摘要 / 本地图片解码）是否仍在途。
    #[doc(hidden)]
    pub fn background_pending(&self) -> bool {
        self.0.background_pending()
    }

    /// 测试钩子：宫格缩略图预取是否仍在途（卡片画面稳定等待用）。
    #[doc(hidden)]
    pub fn thumbnails_pending(&self) -> bool {
        self.0.thumbnails_pending()
    }

    /// 测试钩子：宫格与目录加载状态摘要（排查异步加载类测试失败）。
    #[doc(hidden)]
    pub fn gallery_debug_state(&self) -> String {
        let app = &self.0;
        let pending: Vec<String> = app
            .dir_load
            .as_ref()
            .map(|inflight| {
                inflight
                    .pending
                    .keys()
                    .map(|dir| dir.display().to_string())
                    .collect()
            })
            .unwrap_or_default();
        let current = crate::gallery::data::current_dir(app);
        let root_for_current = current
            .as_deref()
            .and_then(|dir| crate::workspace::sidebar::workspace_root_for_plain(app, dir));
        format!(
            "view={:?} library_roots={} stack={:?} current={:?} root_for_current={:?} \
             dir_cache={:?} pending={:?} loading={} gallery_cards={} scan_epoch={} \
             formats={} workspaces={:?} transition={}",
            app.main_view,
            app.library_roots,
            app.gallery_stack,
            current,
            root_for_current,
            app.dir_cache.keys().collect::<Vec<_>>(),
            pending,
            crate::gallery::data::dir_loading(app),
            app.gallery_cards.is_some(),
            app.scan_epoch,
            app.config.display.library.formats.len(),
            app.workspaces,
            app.transition.running.is_some(),
        )
    }

    /// 测试钩子：宫格/列表滚动偏移（审计 28·6 回归断言用）。
    #[doc(hidden)]
    pub fn gallery_scroll(&self) -> f32 {
        self.0.gallery_scroll
    }

    /// 测试钩子：列表行缓存是否在帧间保持（审计 28·1 回归断言用）。
    #[doc(hidden)]
    pub fn gallery_rows_cached(&self) -> bool {
        self.0.gallery_rows.is_some()
    }

    /// 测试钩子：向在途 mock 对话框提交选择（下一帧由 `collect_results` 生效）。
    #[doc(hidden)]
    pub fn choose_file_dialog(&mut self, path: impl Into<std::path::PathBuf>) {
        self.0.dialogs.answer(Some(path.into()));
    }

    /// 测试钩子：快速打开弹层是否打开（Phase-17）。
    #[doc(hidden)]
    pub fn quick_open_open(&self) -> bool {
        self.0.quick_open_open
    }

    /// 测试钩子：快速打开当前命中条目名称（顺序即列表顺序）。
    #[doc(hidden)]
    pub fn quick_open_names(&self) -> Vec<String> {
        self.0
            .quick_open_hits
            .iter()
            .map(|hit| hit.entry.name.clone())
            .collect()
    }

    /// 测试钩子：快速打开键盘选中行下标。
    #[doc(hidden)]
    pub fn quick_open_selected(&self) -> usize {
        self.0.quick_open_selected
    }

    /// 测试钩子：快速打开命中是否被上限截断。
    #[doc(hidden)]
    pub fn quick_open_truncated(&self) -> bool {
        self.0.quick_open_truncated
    }

    /// 测试钩子：主页最近条目名称（文档 + 工作区混排，已过滤失效项）。
    #[doc(hidden)]
    pub fn home_recent_names(&self) -> Vec<String> {
        aimio_workspace::recent_entries(
            &self.0.workspaces,
            &self.0.config.recent,
            &self.0.config.recent_workspaces,
            8,
        )
        .into_iter()
        .map(|entry| entry.name)
        .collect()
    }

    /// 测试钩子：配置里最近文档 / 最近工作区的条数（清空、写入时机断言用）。
    #[doc(hidden)]
    pub fn recent_counts(&self) -> (usize, usize) {
        (
            self.0.config.recent.len(),
            self.0.config.recent_workspaces.len(),
        )
    }

    /// 测试钩子：投递 GUI-bridge 动作到待执行队列（审计 39 Should 7 端到端用例）。
    #[doc(hidden)]
    pub fn push_bridge(&mut self, action: &str) {
        self.0.pending_bridge.push(action.to_owned());
    }

    /// 测试钩子：侧栏开合状态（bridge toggle-sidebar 断言用）。
    #[doc(hidden)]
    pub fn sidebar_open(&self) -> bool {
        self.0.sidebar_open
    }

    /// 测试钩子：当前布局（bridge layout-* 断言用；preview / source / split）。
    #[doc(hidden)]
    pub fn layout(&self) -> &'static str {
        match self.0.layout {
            crate::app::Layout::Preview => "preview",
            crate::app::Layout::Source => "source",
            crate::app::Layout::Split => "split",
        }
    }

    /// 测试钩子：打开指定文档（走统一切换入口，不经侧栏/显示过滤）。
    #[doc(hidden)]
    pub fn open_path(&mut self, path: impl Into<std::path::PathBuf>) {
        self.0.open_document(path.into());
    }

    /// 测试钩子：置位块拖拽态（bridge 拖拽闸断言用，审计 40·10）。
    #[doc(hidden)]
    pub fn engage_block_drag(&mut self) {
        self.0.rich_editor.set_block_drag(true);
    }

    /// 测试钩子：清除块拖拽态。
    #[doc(hidden)]
    pub fn release_block_drag(&mut self) {
        self.0.rich_editor.set_block_drag(false);
    }

    /// 测试钩子：只读查看器状态（`none` / `loading` / `text` / `image` / `failed`）。
    #[doc(hidden)]
    pub fn viewer_state(&self) -> &'static str {
        use crate::workspace::viewer::ViewerState;
        match self.0.viewer.as_ref().map(|viewer| &viewer.state) {
            None => "none",
            Some(ViewerState::Loading) => "loading",
            Some(ViewerState::Text) => "text",
            Some(ViewerState::Image { .. }) => "image",
            Some(ViewerState::Failed(_)) => "failed",
        }
    }

    /// 测试钩子：当前文档是否为非 Markdown 只读查看器。
    #[doc(hidden)]
    pub fn read_only_viewer(&self) -> bool {
        self.0.is_read_only_viewer()
    }

    /// 测试钩子：图片查看器当前缩放（百分比）与平移（非图片查看器为 None）。
    #[doc(hidden)]
    pub fn image_view(&self) -> Option<(i32, (f32, f32))> {
        use crate::workspace::viewer::ViewerState;
        match self.0.viewer.as_ref().map(|viewer| &viewer.state) {
            Some(ViewerState::Image { scale, pan, .. }) if *scale > 0.0 => {
                Some(((*scale * 100.0).round() as i32, *pan))
            }
            _ => None,
        }
    }

    /// 测试钩子：当前源码/文本查看器的词法高亮语言。
    #[doc(hidden)]
    pub fn highlight_language(&self) -> String {
        self.0.source_editor.highlight_language.clone()
    }

    /// 测试钩子：源码/文本查看器查找条是否打开。
    #[doc(hidden)]
    pub fn find_open(&self) -> bool {
        self.0.find.open
    }

    /// 测试钩子：窗口标题（脏星号 / 只读标题断言）。
    #[doc(hidden)]
    pub fn window_title(&self) -> String {
        crate::workspace::document::window_title(&self.0.document, self.0.dirty)
    }

    /// 测试钩子：阅读/译文正文当前滚动偏移（滚轮隔离真实断言用；Q-245）。
    #[doc(hidden)]
    pub fn reading_scroll_offset(&self) -> f32 {
        self.0.viewport.offset()
    }

    /// 测试钩子：源码/文本编辑器当前滚动偏移（Q-253 cpui 0.5 起无障碍矩形裁到滚动
    /// 视口，画布 rect 不再随滚动上移，改以滚动偏移断言跟随）。
    #[doc(hidden)]
    pub fn source_scroll_offset(&self) -> f32 {
        self.0.source_scroll_offset
    }

    /// 测试钩子：图片 lightbox 当前视图 `(绝对比例, 平移)`，未打开时 `None`
    /// （Q-253 cpui 0.5 起无障碍矩形裁到视口，放大后的图片 rect 只反映视口可见区域）。
    #[doc(hidden)]
    pub fn lightbox_view(&self) -> Option<(f32, (f32, f32))> {
        self.0.lightbox.view()
    }

    /// 测试钩子：当前 toast 消息文案（Q-245）。
    #[doc(hidden)]
    pub fn message(&self) -> Option<&str> {
        self.0.message.as_deref()
    }
}

impl crate::app::App {
    /// 真实后台工作是否仍有在途（测试等待判据）：文档读盘/解析、宫格根与目录加载、
    /// 文件夹摘要、本地图片解码；并行/慢机下测试据此等落地再断言。
    pub(crate) fn background_pending(&self) -> bool {
        !self.units_ready
            || self.load_rx.is_some()
            || self.parse_rx.is_some()
            || self.viewer_rx.is_some()
            || crate::gallery::data::roots_loading(self)
            || crate::gallery::data::dir_loading(self)
            || self.roots_load.is_some()
            || self
                .dir_load
                .as_ref()
                .is_some_and(|inflight| inflight.pending.values().any(|job| !job.is_finished()))
            || self.gallery_folder_summaries.is_pending()
            || self.local_images.has_jobs()
            || self.preview_image_copy.is_some()
            || self.preview_image_save.is_some()
            || self.lightbox.loading()
    }

    /// 宫格缩略图预取是否仍在途（测试等待卡片画面稳定用；不并入 `background_pending`，
    /// 避免改变依赖"预取未完成"状态的单测时序）。
    pub(crate) fn thumbnails_pending(&self) -> bool {
        let thumbs = self.gallery_thumbs.borrow();
        thumbs.prefetch_in_flight() || thumbs.images_pending()
    }
}

/// 离屏自检入口(`examples/shot.rs`,ADR-0002):按页面名构造无窗口 App。
/// 不属于对外 API;正式产物不使用。
#[doc(hidden)]
pub fn offscreen(
    page: &str,
    path: Option<std::path::PathBuf>,
    workspace: Option<std::path::PathBuf>,
    dark: bool,
) -> Offscreen {
    Offscreen(boot::offscreen(page, path, workspace, dark))
}

/// 应用主题(离屏自检与实机同一套 token,截图才可信)。
#[doc(hidden)]
pub fn theme(dark: bool) -> cpui::Theme {
    ui::tokens::app_theme(dark, false)
}

/// 文档字体集(含随包 KaTeX 字体;自检/测试与真实窗口同一份)。
#[doc(hidden)]
pub fn document_fonts() -> cpui::FontSet {
    preview::fonts::document_fonts()
}

/// 默认全局快捷键表（测试用：Harness 不走 `Options::keymap`，由 `tests/common` 补装）。
#[doc(hidden)]
pub fn default_keymap() -> cpui::Keymap {
    shell::shortcuts::keymap(&std::collections::BTreeMap::new())
}
