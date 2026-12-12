//! 主窗口状态与组装（Q-005 预览 + Q-006 编辑器 + Q-007 翻译与对照视图 + Q-008 主题与多语言
//! + Q-012 文件夹侧栏与多文档切换）。
//!
//! 视觉走 gpui-kit 主题 token（standards/10 §2）；状态按 §4 覆盖正常态、空态（未打开文档）、
//! 错误态（读取失败）与"未配置 provider"（翻译入口禁用并引导）；加载是同步读文件，无加载态。
//! 本文件只留状态与组装：启动与配置在 `boot.rs`，文档载入与切换在 `document.rs`，
//! 侧栏在 `sidebar.rs`，顶栏在 `title_bar.rs`，文档视图在 `panes.rs`，翻译控制在 `translate.rs`，
//! 保存在 `save.rs`。

use std::collections::{BTreeMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize};
use std::time::{Duration, SystemTime};

use aimio_config::{Config, Startup};
use aimio_i18n::{Locale, Text, fill, tr};
use aimio_translate::{
    CancelToken, OrderedCommitter, TranslationCache, TranslationProvider, TranslationUnit,
};
use gpui_fps::fps_monitor;
use gpui_kit::component::{
    ActiveTheme as _, h_flex, highlighter::Language, input::EditorState, input::InputState,
    slider::SliderState, text::TextViewState, v_flex,
};
use gpui_kit::gpui::{
    Anchor, Context, DragMoveEvent, Entity, Focusable as _, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement as _, Render, SharedString, Styled as _, Task, Window,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AppContext as _, gpui};

use crate::boot::{ConfigFailure, Engine, ui_locale};
use crate::document::{Document, load};
use crate::panes::{Layout, MainView, TranslationMode};
use crate::save::confirm_close;
use crate::settings_view::{SettingsMirror, SettingsPageId};
use crate::translate_view::{StreamingBlock, TranslationView};
use crate::workspace::{self, Entry};

/// 滚动帧耗预算（Q-002 定案：60FPS 一帧）。HUD 图表按此刻度分级，读数可直接对照预算。
const FRAME_BUDGET: Duration = Duration::from_micros(16_700);

/// 预览同步的防抖窗口：停止输入这么久之后才把整篇文档重新解析进预览。
///
/// 不防抖时每次按键都全量重解析——10 万字文档实测单帧 37ms、P95 91ms，超出 A4 的 33ms 预算。
pub(crate) const PREVIEW_SYNC_DELAY: Duration = Duration::from_millis(200);

pub(crate) struct App {
    pub(crate) editor_state: Entity<EditorState>,
    pub(crate) preview_state: Entity<TextViewState>,
    /// 译文视图：块级列表 + 流式回填状态（Q-037）。
    pub(crate) translation: TranslationView,
    pub(crate) document: Document,
    pub(crate) document_path: Option<PathBuf>,
    /// 当前原文（编辑器内容）。
    pub(crate) source: String,
    /// 磁盘基线（上次读入或写出的内容）；与编辑器内容不一致即 `dirty`。
    pub(crate) saved_text: String,
    pub(crate) dirty: bool,
    /// 上一次设给窗口的标题，避免每帧重复设置。
    last_title: String,
    pub(crate) units: Vec<TranslationUnit>,
    /// 顶层块范围（与 TextView 的块一一对应，探针已验证四个文档全部吻合）。
    pub(crate) block_ranges: Vec<Range<usize>>,
    /// 译文窗口化：当前可见渲染块与滚动轮询任务（400ms）。
    pub(crate) visible_blocks: Option<Range<usize>>,
    pub(crate) scroll_watch: Option<Task<()>>,
    /// 分屏滚动同步（Q-069）：轮询任务与两侧锚点（`scroll_sync.rs`）。
    pub(crate) scroll_sync_task: Option<Task<()>>,
    pub(crate) sync_anchor: crate::scroll_sync::ScrollSyncAnchor,
    /// 目录状态：标题树、开关、当前项；`outline_watch` 轮询滚动，`outline_list` 是列表状态。
    pub(crate) outline: Vec<aimio_md::Heading>,
    pub(crate) outline_open: bool,
    pub(crate) outline_active: Option<usize>,
    /// 目录滚动跟随与平滑跳转的任务。
    pub(crate) outline_watch: Option<Task<()>>,
    pub(crate) outline_scroll_task: Option<Task<()>>,
    pub(crate) outline_list: crate::outline::OutlineList,
    /// `units` 是否与当前 `source` 同步——后台解析完成前为 `false`。
    pub(crate) units_ready: bool,
    /// 每次原文变化自增；后台解析结果回来时序号对不上就丢弃。
    pub(crate) units_generation: u64,
    pub(crate) cache: TranslationCache,
    pub(crate) cache_file: Option<PathBuf>,
    /// 配置与配置文件路径（主题 / 语言 / provider）。
    pub(crate) config: Config,
    pub(crate) config_file: Option<PathBuf>,
    /// 正在录制的快捷键动作 id（设置页等你按键时非空）。
    pub(crate) shortcut_capture: Option<&'static str>,
    /// 设置页的焦点：录制时按键沿它冒泡到根节点。
    pub(crate) shortcut_focus: gpui_kit::gpui::FocusHandle,
    /// 设置 › 快捷键的搜索框。
    pub(crate) shortcut_query: Entity<InputState>,
    pub(crate) config_error: Option<ConfigFailure>,
    /// 界面文案语言（由 `config.language` 派生）。
    pub(crate) locale: Locale,
    pub(crate) provider: Option<Arc<dyn TranslationProvider>>,
    pub(crate) cancel: CancelToken,
    pub(crate) running: bool,
    pub(crate) progress: Option<(usize, usize)>,
    /// 本批已接收的字符数（provider 的流式增量合计）；只给顶栏进度做"还在生成"的信号。
    pub(crate) streamed: Arc<AtomicUsize>,
    /// 在飞段注册表（Q-068）：序号 → 流式块；`translation.streaming` 恒指向序最小者。
    pub(crate) stream_units: BTreeMap<usize, StreamingBlock>,
    /// 按块序提交缓冲（Q-068）：乱序完成的结果在这里等前缀解锁（见 `translate_run.rs`）。
    pub(crate) commit_queue: OrderedCommitter<crate::translate_run::UnitResult>,
    /// 进行中的「翻译选区」任务（Q-070，`editor_commands.rs`）；同刻只允许一个。
    pub(crate) selection_translation: Option<Task<()>>,
    pub(crate) failures: Vec<(String, String)>,
    /// 本次会话最近一次成功导出的文件（路径 + 导出后的 mtime）；用于区分预期覆盖与外部改动。
    pub(crate) last_export: Option<(PathBuf, SystemTime)>,
    pub(crate) message: Option<String>,
    pub(crate) layout: Layout,
    /// 译文是否已开启（顶栏「翻译」开关）。关闭时右栏显示原文预览。
    pub(crate) translation_on: bool,
    pub(crate) translation_mode: TranslationMode,
    /// 顶栏「更多」面板是否展开（受控：点条目后由这里关掉）。
    pub(crate) more_menu_open: bool,
    /// 「更多」面板里的二级面板（页面设置 → 正文宽度三档）是否展开。
    pub(crate) more_submenu_open: bool,
    /// 布局切换滑块的上一个位置：切换时从它滑到当前选中项。
    pub(crate) layout_thumb_from: usize,
    pub(crate) show_fps: bool,
    /// 尚未同步进预览的最新编辑器内容。
    pub(crate) pending_text: Option<SharedString>,
    /// 待触发的防抖同步任务；被新输入顶掉时 drop 即取消。
    pub(crate) sync_task: Option<Task<()>>,
    /// 已添加的工作区文件夹（与 `config.workspaces` 同步）。
    pub(crate) workspaces: Vec<PathBuf>,
    /// 最近一次扫描结果；渲染侧栏树时不必重扫磁盘。
    pub(crate) scanned: Vec<(PathBuf, Vec<Entry>)>,
    /// 用户展开的目录；渲染时按它决定哪些子树可见。
    pub(crate) expanded: HashSet<PathBuf>,
    /// 正在播放收起过渡的目录：子行多渲染到过渡结束为止。
    pub(crate) collapsing: HashSet<PathBuf>,
    pub(crate) hovered_dir: Option<PathBuf>,
    /// 侧栏是否处于展开状态（窄窗口另按宽度判定，带滞回）。
    pub(crate) sidebar_open: bool,
    pub(crate) sidebar_auto_hidden: bool,
    /// 正在拖侧栏右边缘：(按下时的指针横坐标, 按下时的栏宽)。松手即清空（Q-022）。
    pub(crate) rail_drag: Option<(f32, f32)>,
    pub(crate) rail_save_task: Option<Task<()>>,
    pub(crate) settings_save_task: Option<Task<()>>,
    pub(crate) scan_generation: u64,
    pub(crate) session_generation: u64,
    /// 主区当前显示文档还是设置页（Q-015）。
    pub(crate) main_view: MainView,
    /// 文档库宫格状态（Q-018）。
    pub(crate) gallery: crate::gallery::GalleryState,
    /// 宫格导航缩放过场（Q-078）：上一帧主区快照与动画时钟。
    pub(crate) gallery_snap: Option<crate::gallery_transition::Snapshot>,
    /// 过渡代次：快速连点时旧动画循环看到代次变化即退出。
    pub(crate) gallery_gen: u64,
    /// 宫格卡点击待打开的文档；由根视图的 `OpenGalleryDocument` 动作消费。
    pub(crate) pending_gallery_document: Option<PathBuf>,
    /// 设置页字段的镜像值（渲染期间读它，不读 `App`）。
    pub(crate) mirror: SettingsMirror,
    /// models.dev 目录（手动更新；启动只读缓存）。
    pub(crate) catalog: aimio_translate::Catalog,
    pub(crate) catalog_path: Option<PathBuf>,
    pub(crate) catalog_loading: bool,
    pub(crate) catalog_error: Option<String>,
    /// 设置页：当前分区与自绘控件的状态（Q-017）。
    pub(crate) settings_page: SettingsPageId,
    pub(crate) settings_dropdown: Option<String>,
    /// 应用内更新与全局网络代理（状态与方法分别在 `update.rs` / `settings_proxy.rs`）。
    pub(crate) update: crate::update::UpdateState,
    pub(crate) update_progress: Arc<AtomicU64>,
    pub(crate) update_cancel: aimio_update::CancelToken,
    pub(crate) proxy_ui: crate::settings_proxy::ProxyUi,
    /// 全局通知面板（列表 / 待发队列 / 常驻条目都在 `notice.rs`）。
    pub(crate) notice: crate::notice::NoticeState,
    /// 已应用到窗口的毛玻璃状态；配置变化时才调 DWM，避免每帧调用。
    pub(crate) applied_glass: Option<bool>,
    pub(crate) opacity_slider: Entity<SliderState>,
    /// segmented 滑块上一位置：切换时从这里滑到当前选中项。
    pub(crate) seg_theme_from: usize,
    pub(crate) seg_layout_from: usize,
    pub(crate) seg_translation_from: usize,
    pub(crate) seg_body_width_from: usize,
    pub(crate) seg_outline_from: usize,
    pub(crate) seg_engine_from: usize,
    pub(crate) seg_concurrency_from: usize,
    /// 翻译页「测试连接」是否在跑（结果走通知面板）。
    pub(crate) testing: bool,
    /// 是否以 `--mock-translator` 启动（此时设置页不重建 provider）。
    pub(crate) mock: bool,
    pub(crate) menu_ui: crate::menu::MenuUi,
}

impl App {
    pub(crate) fn new(
        path: Option<PathBuf>,
        mut config: Config,
        config_file: Option<PathBuf>,
        config_error: Option<ConfigFailure>,
        engine: Engine,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let locale = ui_locale(config.language);

        // 工作区与最近文档统一成绝对路径并去重：相对路径的语义依赖启动目录，
        // 实测配置里残留的 `tmp\samples` 与 `F:\...\tmp\samples` 并存时，侧栏会出现两个同名工作区。
        let mut config_changed = workspace::normalize_config_paths(&mut config);

        // 启动参数：文件夹 → 加为工作区；文件 → 只打开它（外部双击属于临时阅读，
        // 不把所在目录记进工作区）；没给参数 → 按「启动时打开」恢复上次文档。
        // 参数可能是相对路径：必须先绝对化，否则同一个目录会以相对写法再进一次工作区。
        let path = path.map(|path| workspace::absolute(&workspace::native(&path)));
        let launch_file = path.as_ref().is_some_and(|path| !path.is_dir());
        let document_path = match path {
            Some(path) if path.is_dir() => {
                config_changed |= config.add_workspace(&path.display().to_string());
                None
            }
            Some(path) => Some(path),
            None => match config.startup {
                Startup::LastDocument => config
                    .last_document()
                    .map(|recent| workspace::absolute(&workspace::native(Path::new(&recent.path)))),
                Startup::LastWorkspace | Startup::Empty => None,
            },
        };
        let workspaces: Vec<PathBuf> = config.workspaces.iter().map(PathBuf::from).collect();
        // 单独打开文档（文件关联 / 命令行）默认收起侧栏，把窗口还给阅读区。
        let hide_sidebar = launch_file && config.opened_file_hides_sidebar;

        let document = load(document_path.as_deref());
        let text = match &document {
            Document::Loaded { text, .. } => text.as_str(),
            Document::Failed { .. } | Document::None => "",
        };
        let source = text.to_owned();

        let editor_state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(Language::Markdown)
                .line_number(true)
                // 编辑器内置查找替换面板（Q-070）：Ctrl+F 查找、Ctrl+H 展开替换。
                .searchable(true)
                .placeholder(tr(locale, Text::EditorPlaceholder))
                .default_value(text)
        });
        let preview_state = cx.new(|cx| TextViewState::markdown(text, cx));
        // 配置里的默认值要在 `config` 被移进结构体之前取出来。
        let default_layout: Layout = config.default_layout.into();
        let default_translation: TranslationMode = config.default_translation.into();

        let (cache, cache_file) = match &document_path {
            Some(document_path) => {
                let (cache, cache_file) = aimio_translate::load_cache(
                    &crate::document::cache_dir_for(document_path),
                    document_path,
                );
                (cache, Some(cache_file))
            }
            None => (TranslationCache::new(), None),
        };

        // 编辑器内容变化 → 防抖后同步预览与对照视图（见 PREVIEW_SYNC_DELAY）。
        cx.observe(&editor_state, |this: &mut Self, editor, cx| {
            let text = editor.read(cx).value();
            // 按内容比对而不是按事件计数：observe 也会因选区 / 焦点变化触发（P-004）。
            let dirty = this.save_target().is_some() && text != this.saved_text;
            if dirty != this.dirty {
                this.dirty = dirty;
                cx.notify();
            }
            this.pending_text = Some(text);
            this.sync_task = None;
            this.sync_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PREVIEW_SYNC_DELAY).await;
                this.update(cx, |this, cx| {
                    if let Some(text) = this.pending_text.take() {
                        this.apply_source(text.to_string(), cx);
                    }
                })
                .ok();
            }));
        })
        .detach();

        // 有未保存改动时拦下关闭，交给确认对话框决定去留。
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let Some(app) = weak.upgrade() else {
                return true;
            };
            // 关窗前把内存里的派生数据落盘：进行中翻译的已译段落（缓存）与还没到
            // 350ms 防抖的侧栏宽度（配置）。放在确认对话框之前：点「取消」留在窗口时
            // 多落一次盘无害；「不保存」与 dirty 直通两条关闭路径的数据已经安全。
            app.update(cx, |this, cx| this.flush_before_close(cx));
            if !app.read(cx).dirty {
                return true;
            }
            confirm_close(&app.downgrade(), window, cx);
            false
        });

        // 焦点给编辑器：打开即可输入，IME 不用先点一下。
        let focus_handle = editor_state.focus_handle(cx);
        window.defer(cx, move |window, cx| {
            focus_handle.focus(window, cx);
        });

        let mirror = SettingsMirror::new(&config, false);
        // 模型目录缓存归 `cache/models/` 子目录（Q-076 布局；旧位置文件由启动迁移搬运）。
        let catalog_path =
            aimio_config::cache_dir().map(|dir| dir.join("models").join("models-dev.json"));
        let catalog = catalog_path
            .as_deref()
            .map(aimio_translate::load_catalog_cache)
            .unwrap_or_default();
        let opacity_slider = Self::new_opacity_slider(config.rail_opacity, cx);
        let seg_theme_from = crate::settings_view::theme_index(config.theme);
        let seg_layout_from = crate::settings_view::layout_index(config.default_layout);
        let seg_translation_from =
            crate::settings_view::translation_index(config.default_translation);
        let seg_body_width_from = crate::settings_view::body_width_index(config.body_width);
        let seg_outline_from = crate::settings_view::outline_side_index(config.outline_side);
        let seg_engine_from =
            crate::settings_view::engine_index(config.features.translation.engine);
        let seg_concurrency_from =
            crate::settings_view::concurrency_index(config.translation_concurrency());
        let proxy_ui = crate::settings_proxy::ProxyUi::new(&config, locale, window, cx);
        let Engine { provider, mock } = engine;

        let mut app = Self {
            editor_state,
            preview_state,
            translation: TranslationView::default(),
            document,
            document_path,
            source: source.clone(),
            saved_text: source,
            dirty: false,
            last_title: String::new(),
            units: Vec::new(),
            block_ranges: Vec::new(),
            visible_blocks: None,
            scroll_watch: None,
            scroll_sync_task: None,
            sync_anchor: crate::scroll_sync::ScrollSyncAnchor::default(),
            outline: Vec::new(),
            outline_open: false,
            outline_active: None,
            outline_watch: None,
            outline_scroll_task: None,
            outline_list: crate::outline::OutlineList::default(),
            units_ready: false,
            units_generation: 0,
            cache,
            cache_file,
            config,
            config_file,
            shortcut_capture: None,
            shortcut_focus: cx.focus_handle(),
            shortcut_query: cx.new(|cx| {
                InputState::new(window, cx).placeholder(tr(locale, Text::SettingsShortcutsSearch))
            }),
            config_error,
            locale,
            provider,
            cancel: CancelToken::new(),
            running: false,
            progress: None,
            streamed: Arc::new(AtomicUsize::new(0)),
            stream_units: BTreeMap::new(),
            commit_queue: OrderedCommitter::new(),
            selection_translation: None,
            failures: Vec::new(),
            last_export: None,
            message: None,
            layout: default_layout,
            translation_on: false,
            translation_mode: default_translation,
            more_menu_open: false,
            more_submenu_open: false,
            layout_thumb_from: 0,
            show_fps: false,
            pending_text: None,
            sync_task: None,
            workspaces,
            scanned: Vec::new(),
            expanded: HashSet::new(),
            collapsing: HashSet::new(),
            hovered_dir: None,
            sidebar_open: !hide_sidebar,
            sidebar_auto_hidden: false,
            rail_drag: None,
            rail_save_task: None,
            settings_save_task: None,
            scan_generation: 0,
            session_generation: 0,
            main_view: MainView::Document,
            gallery: crate::gallery::GalleryState::default(),
            gallery_snap: None,
            gallery_gen: 0,
            pending_gallery_document: None,
            mirror,
            catalog,
            catalog_path,
            catalog_loading: false,
            catalog_error: None,
            settings_page: SettingsPageId::General,
            settings_dropdown: None,
            update: crate::update::UpdateState::Idle,
            update_progress: Arc::new(AtomicU64::new(0)),
            update_cancel: aimio_update::CancelToken::new(),
            proxy_ui,
            notice: crate::notice::NoticeState::new(window, cx),
            applied_glass: None,
            opacity_slider,
            seg_theme_from,
            seg_layout_from,
            seg_translation_from,
            seg_body_width_from,
            seg_outline_from,
            seg_engine_from,
            seg_concurrency_from,
            testing: false,
            mock,
            menu_ui: crate::menu::MenuUi::new(cx),
        };
        app.watch_opacity(cx);
        app.init_proxy(cx);
        app.apply_cache_scope();
        app.reparse_units(cx);
        app.rescan_workspaces(cx);
        app.schedule_startup_update_check(window, cx);
        if config_changed {
            app.save_config(cx);
        }
        app
    }

    /// 写回配置文件；写入失败时在状态栏给原因（不中断当前操作）。
    pub(crate) fn save_config(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.config_file.clone() else {
            return;
        };
        if let Err(error) = self.config.save(&path) {
            self.message = Some(fill(
                tr(self.locale, Text::ConfigWriteFailed),
                &[("error", &error.to_string())],
            ));
        }
        cx.notify();
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 远程图通道（Q-073/Q-074）：绑定刷新目标与代理快照，并补发行内闭包入队
        // 的新 URL。必须挂在顶层渲染入口——宫格视图与未打开文档时右栏渲染不跑，
        // 缩略图行内图的下载请求会滞留队列。
        let weak = cx.weak_entity();
        let proxy = self.effective_proxy();
        crate::remote_image::bind_refresh(cx, weak.clone(), proxy);
        crate::remote_image::flush(cx);
        // 快照管线（Q-075）：生成完成后经 weak 通知宫格重建贴图。
        crate::thumb_shot::bind_app(weak);
        // 窄窗自动收起带滞回：避免窗口在阈值附近拉宽/拉窄时反复收放（文件树闪）。
        self.sync_sidebar_auto_hide(window);
        // 宫格卡点击只登记路径（卡片实体拿不到窗口）；放到本轮渲染结束后处理，
        // 避免在 render 里弹未保存确认 / 切换编辑器内容。
        if let Some(path) = self.pending_gallery_document.take() {
            let entity = cx.entity();
            window.defer(cx, move |window, cx| {
                entity.update(cx, |app, cx| app.open_gallery_document(path, window, cx));
            });
        }
        // 窗口层毛玻璃（同 quiet-md 的 Windows DWM Acrylic）：配置变化时才调一次 DWM。
        // 主区铺不透明底色，只有侧栏的半透明底色透出模糊。
        let glass = self.config.rail_glass;
        if self.applied_glass != Some(glass) {
            crate::glass::apply(window, glass, cx);
            self.applied_glass = Some(glass);
        }
        crate::notice::tick(self, window, cx);
        let title = self.window_title();
        if title != self.last_title {
            window.set_window_title(&title);
            self.last_title = title;
        }

        let main_bg = cx.theme().background;
        let main = match self.main_view {
            MainView::Document | MainView::Gallery => {
                let gallery = self.main_view == MainView::Gallery;
                // 宫格的行实体随目录 / 列宽 / 语言变化重建；文档页没有这一步。
                if gallery {
                    self.ensure_gallery(window, cx);
                }
                let rail_open = self.sidebar_visible(window);
                let rail_motion = self.rail_motion_for_view(gallery, window);
                let rail_width = self.rail_width();
                let bar = if gallery {
                    self.render_gallery_title_bar(window, cx)
                } else {
                    self.render_title_bar(window, cx)
                };
                let body = if gallery {
                    self.render_gallery_body(cx)
                } else {
                    self.render_body(window, cx)
                };
                gpui::div()
                    .relative()
                    .size_full()
                    .child(
                        h_flex()
                            .size_full()
                            // 占位是否跟弹簧由 `rail_motion` 判定（Q-020）：能跟进时不重排、
                            // 两边同步；不能跟进时一次让位，由面板补底色（见 `rail_spacer`）。
                            .child(crate::rail::rail_spacer(
                                "rail-spacer-doc",
                                rail_open,
                                rail_motion,
                                rail_width,
                            ))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    // 毛玻璃窗口下主区必须不透明，只让侧栏透出模糊背景。
                                    .bg(main_bg)
                                    .child(bar)
                                    .child(body),
                            ),
                    )
                    // 侧栏是贴边浮层：宽度弹簧收放，位置不参与正文布局。
                    .child(self.render_sidebar(window, cx))
                    // 侧栏的拖拽把手骑在边界外侧（Q-022）：放在这里而不是侧栏内部，
                    // 是为了躲开侧栏滚动条的命中带（它悬停即浮现，会吃掉边界上的按下）。
                    .when(rail_open, |this| {
                        this.child(crate::rail::rail_edge(rail_width, cx))
                    })
                    .into_any_element()
            }
            // 设置页整页替换主区：文档侧栏与顶栏都不画，返回入口在设置页自己的顶栏。
            MainView::Settings => self.render_settings(window, cx),
        };

        let root = gpui::div()
            .relative()
            .size_full()
            // 窗口为 Blurred 时根不能铺不透明底，否则挡住 DWM Acrylic。
            .when(!glass, |this| this.bg(main_bg))
            .text_color(cx.theme().foreground)
            // 侧栏拖拽（Q-022）：指针会被拖出把手带，只有根节点始终在指针底下，
            // 所以位移在根上接（`on_drag_move` 走 capture 阶段，根先于子收到）。
            // 按下位置在把手容器的 `on_mouse_down` 里记（见 `rail_edge`）。
            .on_drag_move(cx.listener(
                |this, event: &DragMoveEvent<crate::rail::RailDrag>, window, cx| {
                    this.drag_rail_to(f32::from(event.event.position.x), window, cx);
                },
            ))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.finish_rail_drag(cx);
                }),
            )
            // 录制快捷键时，按键在这里变成新键位（动作 handler 已空转）。
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.on_shortcut_key(event, window, cx);
            }))
            .child(main)
            .child(crate::notice::layer(self))
            .children(self.render_menu_layer(cx))
            // HUD 锚在右下：默认的右上会盖住顶栏的开关按钮。
            .when(self.show_fps, |this| {
                this.child(
                    fps_monitor(window, cx)
                        .anchor(Anchor::BottomRight)
                        .frame_budget(FRAME_BUDGET),
                )
            });
        // 全部快捷键动作在 `shortcuts.rs` 注册（app.rs 有 600 行上限）。
        crate::shortcuts::attach_actions(root, cx)
    }
}
