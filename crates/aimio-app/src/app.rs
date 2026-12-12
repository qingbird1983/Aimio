//! 应用状态体与根界面组装。
//!
//! cpui 是 immediate-mode:没有 Entity / 状态同步,全部状态平铺在 [`App`] 上,
//! 每帧由 [`cpui::App::ui`] 重新声明界面。状态分组与原 Aimio `app.rs` 对齐,
//! 随里程碑逐段落位:翻译(M3)→ 预览渲染(M4)→ 配置镜像(M5)→ 宫格(M6)。

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use aimio_config::Config;
use aimio_i18n::Locale;
use aimio_translate::TranslationProvider;

use crate::document::{self, Document};
use crate::workspace::Entry;

/// 在途扫描的结果:代次 + (工作区根, 扫描树) 列表。
pub(crate) type ScanResults = std::sync::mpsc::Receiver<(u64, Vec<(PathBuf, Vec<Entry>)>)>;

/// 布局三态:源码 / 分栏 / 预览。与配置 `default_layout` 对应(M1 起用)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Layout {
    Source,
    #[default]
    Split,
    Preview,
}

impl From<aimio_config::DefaultLayout> for Layout {
    fn from(value: aimio_config::DefaultLayout) -> Self {
        match value {
            aimio_config::DefaultLayout::Source => Layout::Source,
            aimio_config::DefaultLayout::Split => Layout::Split,
            aimio_config::DefaultLayout::Preview => Layout::Preview,
        }
    }
}

/// 未保存确认确认后的落点:切换到另一篇,或关闭窗口。
#[derive(Debug)]
pub(crate) enum UnsavedProceed {
    Switch(PathBuf),
    CloseWindow,
}

/// 应用主状态。单窗口单实例;字段按里程碑逐步加入,保持「声明即全部状态」。
pub(crate) struct App {
    // ===== 启动(boot) =====
    /// 命令行给定的路径:文档直接打开;文件夹加为工作区。
    pub(crate) startup_path: Option<PathBuf>,
    /// `--mock-translator`:演示引擎走通闭环(M3 用)。
    pub(crate) mock: bool,
    pub(crate) config: Config,
    pub(crate) config_file: Option<PathBuf>,
    pub(crate) config_error: Option<document::ConfigFailure>,
    pub(crate) locale: Locale,
    /// 翻译引擎(启动时构建;M3 消费)。None = 未配置,翻译入口置灰。
    pub(crate) provider: Option<Arc<dyn TranslationProvider>>,

    // ===== 文档(document) =====
    pub(crate) document: Document,
    pub(crate) document_path: Option<PathBuf>,
    /// 编辑器当前值(textarea 直接绑定;防抖镜像 `source` 在 M2 落位)。
    pub(crate) editor: String,
    /// 磁盘基线:dirty = 编辑器值 ≠ saved_text(内容比对,原版口径)。
    pub(crate) saved_text: String,
    /// 编辑器值上次比对后是否变化(避免每帧全串比较)。
    pub(crate) dirty: bool,
    /// 未保存确认挂起的动作(切换目标 / 关窗),对话框确认后执行。
    pub(crate) unsaved: Option<UnsavedProceed>,
    /// 文件操作对话框(重命名 / 移动 / 删除确认),prompts.rs 每帧渲染。
    pub(crate) prompt: Option<crate::prompts::Prompt>,
    /// 查找替换状态(编辑器渲染处消费)。
    pub(crate) find: crate::find_replace::FindState,
    /// 上一帧编辑器的 response(选区命令与查找替换的当帧操作对象)。
    pub(crate) editor_response: Option<cpui::Response>,

    // ===== 视图 =====
    pub(crate) layout: Layout,

    // ===== 侧栏(sidebar) =====
    pub(crate) workspaces: Vec<PathBuf>,
    /// (工作区根, 扫描树)。后台扫描落地后替换;代次丢弃过期结果。
    pub(crate) scanned: Vec<(PathBuf, Vec<Entry>)>,
    /// 展开的目录(cpui tree 程序化控制;原版 HashSet 口径改 BTreeSet 以接 tree API)。
    pub(crate) expanded: BTreeSet<PathBuf>,
    /// 侧栏树的选中项(最近点击的行;原版按 document_path 高亮,reveal 随 M4)。
    pub(crate) sidebar_selected: Option<PathBuf>,
    pub(crate) sidebar_open: bool,
    /// 侧栏宽度(240..=800;拖动 350ms 防抖落盘,原版口径)。
    pub(crate) sidebar_width: f32,
    /// 扫描代次:工作区增删后 +1,丢弃在途扫描结果。
    pub(crate) scan_generation: u64,
    /// 在途扫描的结果通道(单工作线程;收割后置 None)。
    pub(crate) scan_rx: Option<ScanResults>,
    /// 侧栏宽度最近一次变化的时间(elapsed 秒);350ms 无变化即落盘配置。
    pub(crate) sidebar_width_changed_at: Option<f64>,

    // ===== 消息与通知(原版 notice 的单条镜像;toast 在 M6 接入) =====
    pub(crate) message: Option<String>,
}

impl App {
    /// 启动组装:boot.rs 构建完配置与引擎后调用;窗口打开后首帧前触发一次启动恢复。
    pub(crate) fn new(
        startup_path: Option<PathBuf>,
        mock: bool,
        config: Config,
        config_file: Option<PathBuf>,
        config_error: Option<document::ConfigFailure>,
        provider: Option<Arc<dyn TranslationProvider>>,
    ) -> Self {
        let locale = document::ui_locale(config.language);
        let workspaces: Vec<PathBuf> = config
            .workspaces
            .iter()
            .map(std::path::PathBuf::from)
            .collect();
        let dirty = false;
        let layout = config.default_layout.into();
        let sidebar_width = config.sidebar_width as f32;
        Self {
            startup_path,
            mock,
            config,
            config_file,
            config_error,
            locale,
            provider,
            document: Document::None,
            document_path: None,
            editor: String::new(),
            saved_text: String::new(),
            dirty,
            unsaved: None,
            prompt: None,
            find: crate::find_replace::FindState::default(),
            editor_response: None,
            layout,
            workspaces,
            scanned: Vec::new(),
            expanded: BTreeSet::new(),
            sidebar_selected: None,
            sidebar_open: true,
            sidebar_width,
            scan_generation: 0,
            scan_rx: None,
            sidebar_width_changed_at: None,
            message: None,
        }
    }

    /// 界面文案翻译(短名,减少调用处噪音;与原版 `tr(locale, …)` 同义)。
    pub(crate) fn tr(&self, text: aimio_i18n::Text) -> &'static str {
        aimio_i18n::tr(self.locale, text)
    }
}

impl cpui::App for App {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        // 启动恢复 / 命令行打开:只跑一次(用 startup_path 是否已清空判定)。
        crate::boot::apply_startup(self, ui);

        // 侧栏扫描结果落地(每帧收割一次后台扫描)。
        crate::sidebar::poll_scan(self);

        // 窗口标题:文档名 + 应用名,脏标记加 `*`(原版 window_title 口径)。
        ui.title(crate::document::window_title(
            &self.document,
            self.locale,
            self.dirty,
        ));

        // 根界面:顶栏 + 正文(侧栏列 + 内容区);对话框与通知在根层之上。
        crate::title_bar::root(self, ui);
        crate::shortcuts::handle_actions(self, ui);
    }

    /// 关窗拦截:有未保存改动先确认;否则落盘缓存与防抖中的配置后放行。
    fn close_requested(&mut self, _window: cpui::Window) -> bool {
        crate::save::handle_close_request(self)
    }
}
