//! 应用状态体与根界面组装。
//!
//! cpui 是 immediate-mode:没有 Entity / 状态同步,全部状态平铺在 [`App`] 上,
//! 每帧由 [`cpui::App::ui`] 重新声明界面。状态分组与原 Aimio `app.rs` 对齐,
//! 随里程碑逐段落位:翻译(M3)→ 预览渲染(M4)→ 配置镜像(M5)→ 宫格(M6)。

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use aimio_config::Config;
use aimio_translate::{
    CancelToken, OrderedCommitter, TranslationCache, TranslationProvider, TranslationUnit,
};

use crate::gallery::data::Card;
use crate::workspace::document::{self, Document};

/// 侧栏可见所需的最小主区宽(原版 WINDOW_MIN_WIDTH = 480)。
const SIDEBAR_MIN_MAIN: f32 = 480.;

/// 主视图:文档 / 宫格 / 设置(文档与宫格属于资料库内容层;设置页覆盖主区)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum MainView {
    #[default]
    Document,
    Gallery,
    Settings,
}

/// 当前生效的右栏表面:分组与分组内选中决定(强绑定)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActiveSurface {
    Home,
    LibraryOverview,
    LibraryContent,
    Settings,
}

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

/// 应用主状态。单窗口单实例;字段按里程碑逐步加入,保持「声明即全部状态」。
pub(crate) struct App {
    // ===== 启动(boot) =====
    /// 命令行给定的路径:文档直接打开;文件夹加为工作区。
    pub(crate) startup_path: Option<PathBuf>,
    /// 启动恢复已执行(无命令行参数时也能只跑一次)。
    pub(crate) startup_done: bool,
    /// 离屏自检后缀 `+translation` / `+both`：文档就绪后进入译文视图（`Some(true)` = 对照）。
    pub(crate) offscreen_translation: Option<bool>,
    /// 离屏自检页 `wysiwyg`：文档就绪后解锁进入所见即所得编辑页。
    pub(crate) offscreen_unlock: bool,
    /// 自检钩子:首帧文档就绪后自动开始全文翻译(`+translate-run`)。
    pub(crate) debug_translate: bool,
    /// `--mock-translator`:演示引擎走通闭环(M3 用)。
    pub(crate) mock: bool,
    pub(crate) config: Config,
    pub(crate) config_file: Option<PathBuf>,
    pub(crate) config_error: Option<document::ConfigFailure>,
    /// 当前生效的界面语言（宫格缓存按语言重建）。
    pub(crate) locale: aimio_i18n::Locale,
    /// 翻译引擎(启动时构建;M3 消费)。None = 未配置,翻译入口置灰。
    pub(crate) provider: Option<Arc<dyn TranslationProvider>>,
    /// 上次重建 provider 时的配置指纹。
    pub(crate) engine_fingerprint: Option<crate::translate::EngineFingerprint>,
    // ===== 文档(document) =====
    pub(crate) document: Document,
    pub(crate) document_path: Option<PathBuf>,
    /// 编辑器当前值(textarea 直接绑定;防抖镜像 `source` 在 M2 落位)。
    pub(crate) editor: String,
    /// 磁盘基线:dirty = 编辑器值 ≠ saved_text(内容比对,原版口径)。
    pub(crate) saved_text: String,
    /// 载入时的磁盘 mtime:保存前比对,外部编辑器的改动不再被无警告覆盖(审计 18·3)。
    pub(crate) loaded_mtime: Option<std::time::SystemTime>,
    /// 编辑器值上次比对后是否变化(避免每帧全串比较)。
    pub(crate) dirty: bool,
    /// 未保存确认挂起的动作(切换目标 / 关窗),对话框确认后执行(`UnsavedProceed` 见 document.rs)。
    pub(crate) unsaved: Option<crate::workspace::document::UnsavedProceed>,
    /// 系统文件对话框（ADR-0012，应用层 rfd + 线程回传）。
    pub(crate) dialogs: crate::shell::dialogs::Dialogs,
    /// 应用层菜单/下拉面板状态（同一时刻只开一个；`ui/menu_system.rs`）。
    pub(crate) menu: crate::ui::menu_system::MenuSystem,
    /// 文件操作对话框(重命名 / 移动 / 删除确认),prompts.rs 每帧渲染。
    pub(crate) prompt: Option<crate::shell::prompts::Prompt>,
    /// 查找替换状态(编辑器渲染处消费)。
    pub(crate) find: crate::editor::find_replace::FindState,
    pub(crate) editor_response: Option<cpui::Response>,
    pub(crate) source_editor: crate::editor::model::EditorState,
    // ===== 翻译(translate;M3) =====
    /// 编辑器内容的镜像:200ms 防抖后 apply_source,解析/预览/导出都以它为准。
    pub(crate) source: String,
    /// 状态栏字数/行数缓存(非空白字符数, 行数):随 `source` 在内容变更点更新(apply_source / 切文档 / 清文档)。
    pub(crate) source_counts: (usize, usize),
    /// 镜像的解析结果(预览与对照视图共用;原文一变就由后台重解析)。
    pub(crate) source_doc: Option<aimio_md::Document>,
    pub(crate) source_rich: Option<aimio_richtext::RichDoc>,
    pub(crate) base_reading: crate::workspace::reading_base::ReadingBase,
    /// 整篇预览的脚注索引(解析落地时构建一次,Rc 共享给渲染;每帧全树重建是审计 13·21 的 CPU 空烧源)。
    pub(crate) footnote_index: std::rc::Rc<crate::preview::footnote::FootnoteIndex>,
    /// 每个顶层块的译文行(对照/仅译文视图;缓存或单元变化时重建)。
    pub(crate) translation_rows: Vec<String>,
    /// 与 `translation_rows` 平行的解析缓存;行内容变化时置 None，渲染时补解析。
    pub(crate) row_docs: Vec<Option<aimio_md::Document>>,
    /// 译文呈现方式:替换(仅译文)或上下对照(与配置 default_translation 对应,设置页可改)。
    pub(crate) translation_side_by_side: bool,
    /// 图片相对路径基准(当前文档所在目录)。
    pub(crate) image_base: PathBuf,
    /// 编辑器值与镜像不一致的起始时刻(elapsed 秒);防抖期满即 apply_source。
    pub(crate) source_dirty_at: Option<f64>,
    /// 翻译单元(带 range + key)、顶层块范围、标题大纲(后台解析落地)。
    pub(crate) units: Vec<TranslationUnit>,
    pub(crate) block_ranges: Vec<Range<usize>>,
    pub(crate) outline: Vec<aimio_md::Heading>,
    /// 每个大纲标题所在的顶层块索引(与 `outline` 平行;目录跳转与滚动跟随用)。
    pub(crate) outline_blocks: Vec<usize>,
    /// 目录条目的显示纯文本(与 `outline` 平行;`None` = 该项显示原文标题);失效点全量重建。
    pub(crate) outline_titles: Vec<Option<String>>,
    /// 标题缓存脏标记:译文提交 / 缓存清空 / 作用域变化后置位,目录面板渲染时重建一次。
    pub(crate) outline_titles_dirty: bool,
    /// 目录面板开合 / 当前项 / 待跳转项。
    pub(crate) outline_open: bool,
    /// 当前高亮的大纲项(滚动跟随写入)。
    pub(crate) outline_active: Option<usize>,
    /// 待跳转的大纲项(点击条目写入;预览渲染滚动后清空)。
    pub(crate) outline_target: Option<usize>,
    /// 相对 `.md#anchor` 打开的新文档解析落地后要跳的锚点（slug）。
    pub(crate) pending_anchor: Option<String>,
    /// 本帧标题块的(顶层块索引, 屏幕 y),由预览渲染写入。
    pub(crate) outline_tops: Vec<(usize, f32)>,
    pub(crate) units_ready: bool,
    /// 原文代次:编辑器内容一变就 +1,作废全部在途解析与翻译。
    pub(crate) units_generation: u64,
    /// 在途解析的结果通道(单工作线程;收割后置 None)。
    /// 在途解析结果:代次 + 解析后的文档与派生数据。
    pub(crate) parse_rx: Option<std::sync::mpsc::Receiver<(u64, crate::translate::Parsed)>>,
    /// 解析在途时又收到新内容:落地后补跑一次(不为每次防抖叠加线程)。
    pub(crate) parse_pending: bool,
    /// 选区翻译在途结果:(选区尾, 发起时内容字节数, 译文或失败原因);内容快照防旧偏移插入。
    pub(crate) selection_rx: Option<crate::editor::editor_commands::SelectionReceiver>,
    /// 译文缓存与当前文档的缓存文件(配置目录按文档路径哈希)。
    pub(crate) cache: TranslationCache,
    pub(crate) cache_file: Option<PathBuf>,
    /// 译文视图开关(进入译文 / 回原文)。
    pub(crate) translation_on: bool,
    /// 批次进行中(编辑器冻结)。
    pub(crate) running: bool,
    /// (已完成, 本批总数)。
    pub(crate) progress: Option<(usize, usize)>,
    /// 全批流式字符合计(后台累加;顶栏计数读取)。
    pub(crate) streamed: Arc<AtomicUsize>,
    /// 失败段:(内容键, 原因文案)。
    pub(crate) failures: Vec<(String, String)>,
    /// 当前批次的取消令牌。
    pub(crate) cancel: CancelToken,
    /// 并发结果按序回填缓冲(复用逻辑层)。
    pub(crate) commit_queue: OrderedCommitter<crate::translate::translate_run::UnitResult>,
    /// 在飞段注册表(按序);首项是流式视图消费的「当前块」。
    pub(crate) stream_units: BTreeMap<usize, crate::translate::translate_view::StreamingBlock>,
    /// 已上屏的流式字符数(变化才更新行;原版 `TranslationView.drawn`)。
    pub(crate) stream_drawn: usize,
    /// 翻译事件通道(worker 线程 → UI 线程)。
    pub(crate) translate_rx:
        Option<std::sync::mpsc::Receiver<crate::translate::translate_run::TranslateEvent>>,
    /// 可见渲染块范围(滚动视图写入;窗口化翻译消费)。
    /// 可见块范围(顶层块下标):译文视图每帧写入,窗口化翻译按它续译。
    pub(crate) visible_blocks: Option<Range<usize>>,
    /// 上一次按可见窗口续译的范围(未变不重扫单元;原版同)。
    pub(crate) pumped_window: Option<Range<usize>>,
    /// 最近一次导出:(目标, 导出后 mtime);重复导出不重复确认。
    pub(crate) last_export: Option<(PathBuf, std::time::SystemTime)>,
    /// 最近一次译文缓存落盘(帧时钟秒);批次之间节流，避免每 8 段重写整份文件。
    pub(crate) last_cache_save: Option<f64>,
    /// 导出覆盖确认挂起(目标已存在时)。
    pub(crate) export_overwrite: Option<PathBuf>,
    /// 设置页·基座编辑对话框草稿。
    pub(crate) settings_edit: Option<crate::settings::settings_editor::ProviderEdit>,
    /// 清除译文缓存确认挂起。
    pub(crate) clear_cache_confirm: bool,
    // ===== 视图 =====
    pub(crate) main_view: MainView,
    /// 侧栏当前分组(主页 / 资料库;未实现分组后续扩展)。
    pub(crate) active_section: crate::workspace::section::SectionId,
    pub(crate) library_overview: bool,
    pub(crate) library_expanded: bool,
    /// 进设置页前的主视图,离开设置页时恢复(设置不破坏资料库内容状态)。
    pub(crate) settings_return: MainView,
    /// 设置页当前分区(导航;进设置页持久)。
    pub(crate) settings_section: crate::settings::Section,
    /// 「添加服务」对话框打开中(设置·模型页)。
    pub(crate) settings_add_open: bool,
    /// 添加服务对话框的筛选词。
    pub(crate) settings_add_filter: String,
    /// 快捷键录制中(动作 id);下一组按键写入配置。
    pub(crate) shortcut_capture: Option<&'static str>,
    /// 快捷键页搜索词。
    pub(crate) shortcut_query: String,
    /// models.dev 目录（Q-158 懒加载：进入设置·模型页才后台读缓存，离开释放）。
    pub(crate) catalog: aimio_translate::Catalog,
    /// 目录是否已加载/已尝试加载（空目录与未加载区分）。
    pub(crate) catalog_loaded: bool,
    pub(crate) catalog_loading: bool,
    pub(crate) catalog_error: Option<String>,
    /// 设置页后台探测结果通道;每帧收割(目录更新走 `catalog_rx`,共槽会互相覆盖,审计 18·9)。
    pub(crate) probe_rx:
        Option<std::sync::mpsc::Receiver<crate::settings::settings_probe::ProbeEvent>>,
    /// models.dev 目录更新的专用结果通道(`catalog_loading` 只由它复位)。
    pub(crate) catalog_rx:
        Option<std::sync::mpsc::Receiver<crate::settings::settings_probe::ProbeEvent>>,
    /// 代理设置的后台状态(自动检测 / 连通测试;见 settings_proxy)。
    pub(crate) proxy_ui: crate::settings::settings_proxy::ProxyUi,
    /// 宫格的目录栈(栈顶 = 当前目录;面包屑可回退)。
    pub(crate) gallery_stack: Vec<PathBuf>,
    /// 目录变化后的下一帧把宫格滚动归零(进子目录 / 面包屑回退都置位)。
    pub(crate) gallery_scroll_reset: bool,
    /// 缩略图状态管理器（跨宫格页面/视图切换常驻；与转场快照共享的 Rc）。
    pub(crate) gallery_thumbs: crate::gallery::thumb::SharedThumbStore,
    /// 当前目录的卡片缓存:(目录, 扫描代次, 语言, 卡片)；键变时同步重建（审计 20·7）。
    pub(crate) gallery_cards: Option<(PathBuf, u64, aimio_i18n::Locale, Vec<Card>)>,
    /// 宫格滚动偏移(上一帧读取,用于只声明可见行)。
    pub(crate) gallery_scroll: f32,
    /// 宫格槽位布局过渡状态(W3:无限画布式槽位模型;切目录自动重置)。
    pub(crate) gallery_layout: crate::gallery::layout::State,
    /// 工作区扫描代次:每次扫描落地 +1(卡片/缩略失效键)。
    pub(crate) scan_epoch: u64,
    /// 进出转场的状态机(gallery-cards §7:离屏快照 + 双位图合成)。
    pub(crate) transition: crate::gallery::transition::State,
    pub(crate) layout: Layout,
    /// Phase-10：锁/编辑两态（默认锁住阅读页）与解锁编辑页会话状态。
    pub(crate) page_locked: bool,
    pub(crate) rich_editor: crate::richtext::RichEditorState,
    /// 分栏右栏宽度(320..1000;拖动不落盘,原版只存内存)。
    pub(crate) split_pane: f32,
    // ===== 侧栏(sidebar) =====
    pub(crate) workspaces: Vec<PathBuf>,
    /// 侧栏当前显示的工作区(顶部下拉切换;空 = 无工作区)。
    pub(crate) active_workspace: Option<PathBuf>,
    /// (工作区根, 扫描结果)。后台扫描落地后替换;代次丢弃过期结果。
    pub(crate) scanned: Vec<(PathBuf, crate::workspace::ScanOutcome)>,
    /// 内容显示过滤缓存（Q-156）：key 变时由 `workspace::filter::ensure_visible` 重算。
    pub(crate) visibility: crate::workspace::filter::Visibility,
    /// 展开的目录(cpui tree 程序化控制;原版 HashSet 口径改 BTreeSet 以接 tree API)。
    pub(crate) expanded: BTreeSet<PathBuf>,
    /// 侧栏树的选中项(最近点击的行;原版按 document_path 高亮,reveal 随 M4)。
    pub(crate) sidebar_selected: Option<PathBuf>,
    pub(crate) sidebar_open: bool,
    /// 侧栏宽度(240..=800;拖动 350ms 防抖落盘,原版口径)。
    pub(crate) sidebar_width: f32,
    /// 窄窗自动收起(不回写用户开关;宽于 need+40 才恢复,原版回差)。
    pub(crate) sidebar_auto_hidden: bool,
    /// 扫描代次:工作区增删后 +1,丢弃在途扫描结果。
    pub(crate) scan_generation: u64,
    /// 在途扫描结果通道:代次 + (工作区根, 扫描结果) 列表(收割后置 None)。
    #[allow(clippy::type_complexity)]
    pub(crate) scan_rx:
        Option<std::sync::mpsc::Receiver<(u64, Vec<(PathBuf, crate::workspace::ScanOutcome)>)>>,
    /// 扫描在途时又收到重扫请求:落地后补跑一次。
    pub(crate) scan_pending: bool,
    /// 侧栏宽度最近一次变化的时间(elapsed 秒);350ms 无变化即落盘配置。
    pub(crate) sidebar_width_changed_at: Option<f64>,
    /// 阅读排版滑杆最近一次变化的时间(elapsed 秒);防抖落盘配置。
    pub(crate) reading_changed_at: Option<f64>,
    /// 正在拖动侧栏分隔条。
    pub(crate) sidebar_dragging: bool,
    // ===== 消息与通知(原版 notice 的单条镜像;toast 在 M6 接入) =====
    pub(crate) message: Option<String>,
    // ===== 性能(预览窗口化状态) =====
    /// 阅读栏上一帧的滚动偏移(预览窗口化按它决定声明哪些块)。
    pub(crate) preview_scroll: f32,
    pub(crate) preview_scroll_reset: bool,
    /// 预览每顶层块的实测高度(含块间距;换文档时清空,编辑重解析时保留前缀)。
    pub(crate) block_window: crate::preview::md_window::BlockWindow,
    /// 译文行上一帧的滚动偏移(译文视图窗口化按它决定声明哪些行)。
    pub(crate) translation_scroll: f32,
    /// 译文行的高度表(行 = 一个对照/译文块)。
    pub(crate) translation_window: crate::preview::md_window::RowWindow,
    pub(crate) translate_base: crate::translate::translate_base::TranslateViewState,
    /// 上一帧生效的阅读偏好键 `(字号, 行高比 bits)`；变化时清空两个高度表。
    pub(crate) reading_style_key: Option<(u8, u32)>,
    /// 代码块会话状态(折行/复制反馈/高亮缓存;按块记忆,不改配置 schema)。
    pub(crate) code_session: crate::preview::code::CodeSession,
    /// 公式布局缓存(源码+样式;W2)。
    pub(crate) math_cache: crate::preview::math::MathCache,
    /// Mermaid 图表布局缓存(源码+亮暗+宽度;W3)。
    pub(crate) mermaid_cache: crate::preview::mermaid::MermaidCache,
    /// 远程图片会话(后台下载 + 磁盘缓存 + 失败去重;W3)。
    pub(crate) remote_images: crate::preview::md_image::remote::RemoteImages,
    /// 图片 lightbox 会话(遮罩/缩放/平移;W5)。
    pub(crate) lightbox: crate::preview::lightbox::Lightbox,
    /// 本地图片解码缓存(审计 16·11):显式持有,不依附 ui locals 的声明位置。
    pub(crate) image_cache: crate::preview::md_image::ImageCache,
    /// 面包屑链缓存(审计 16·7):键 = (文档路径, 工作区列表)——顶栏每帧渲染
    /// 不再做 2+N 次 `canonicalize`(网络盘上单次可达数十 ms)。
    pub(crate) trail_cache: Option<crate::workspace::document_trail::TrailCacheEntry>,
    /// 高度表对应的文档路径(区分「同一文档重解析」与「换文档」)。
    pub(crate) heights_for: Option<PathBuf>,
    /// 目录/脚注跳转的目标顶层块。
    pub(crate) jump_row: Option<usize>,
    /// 在途的平滑跳转动画。
    pub(crate) scroll_jump: Option<crate::workspace::scroll_motion::ScrollJump>,
    /// 阅读滚动容器的 response(目录跟随/分栏同步读取 offset)与目录当前项入视口标记。
    pub(crate) reading_scroll_response: Option<cpui::Response>,
    pub(crate) outline_reveal: bool,
    /// 分栏同步的防回弹锚点。
    pub(crate) scroll_sync_anchor: crate::workspace::scroll_sync::ScrollSyncAnchor,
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
        let locale = crate::i18n::apply(config.language);
        let side_by_side =
            config.default_translation == aimio_config::DefaultTranslation::SideBySide;
        let workspaces: Vec<PathBuf> = config
            .workspaces
            .iter()
            .map(std::path::PathBuf::from)
            .collect();
        let active_workspace = workspaces.first().cloned();
        let dirty = false;
        let loaded_mtime = None;
        let layout = config.default_layout.into();
        let sidebar_width = config.sidebar_width as f32;
        Self {
            startup_path,
            startup_done: false,
            offscreen_translation: None,
            offscreen_unlock: false,
            debug_translate: false,
            mock,
            config,
            config_file,
            config_error,
            locale,
            provider,
            engine_fingerprint: None,
            document: Document::None,
            document_path: None,
            editor: String::new(),
            saved_text: String::new(),
            dirty,
            loaded_mtime,
            unsaved: None,
            dialogs: Default::default(),
            menu: Default::default(),
            prompt: None,
            main_view: MainView::default(),
            active_section: crate::workspace::section::SectionId::Home,
            library_overview: false,
            library_expanded: false,
            settings_return: MainView::Document,
            gallery_stack: Vec::new(),
            gallery_scroll_reset: false,
            gallery_thumbs: Default::default(),
            gallery_cards: None,
            gallery_scroll: 0.,
            gallery_layout: Default::default(),
            scan_epoch: 0,
            transition: crate::gallery::transition::State::default(),
            settings_section: crate::settings::Section::default(),
            settings_add_open: false,
            settings_add_filter: String::new(),
            shortcut_capture: None,
            shortcut_query: String::new(),
            catalog: aimio_translate::Catalog::default(),
            catalog_loaded: false,
            catalog_loading: false,
            catalog_error: None,
            probe_rx: None,
            catalog_rx: None,
            proxy_ui: Default::default(),
            find: crate::editor::find_replace::FindState::default(),
            editor_response: None,
            source_editor: crate::editor::model::EditorState::default(),
            source: String::new(),
            source_counts: (0, 0),
            source_doc: None,
            source_rich: None,
            base_reading: Default::default(),
            footnote_index: std::rc::Rc::new(crate::preview::footnote::FootnoteIndex::default()),
            translation_rows: Vec::new(),
            row_docs: Vec::new(),
            translation_side_by_side: side_by_side,
            image_base: PathBuf::new(),
            source_dirty_at: None,
            units: Vec::new(),
            block_ranges: Vec::new(),
            outline: Vec::new(),
            outline_blocks: Vec::new(),
            outline_titles: Vec::new(),
            outline_titles_dirty: false,
            outline_open: false,
            outline_active: None,
            outline_target: None,
            pending_anchor: None,
            outline_tops: Vec::new(),
            units_ready: true,
            units_generation: 0,
            parse_rx: None,
            parse_pending: false,
            selection_rx: None,
            cache: TranslationCache::new(),
            cache_file: None,
            translation_on: false,
            running: false,
            progress: None,
            streamed: Arc::new(AtomicUsize::new(0)),
            failures: Vec::new(),
            cancel: CancelToken::new(),
            commit_queue: OrderedCommitter::new(),
            stream_units: BTreeMap::new(),
            stream_drawn: 0,
            translate_rx: None,
            visible_blocks: None,
            pumped_window: None,
            last_export: None,
            last_cache_save: None,
            export_overwrite: None,
            settings_edit: None,
            clear_cache_confirm: false,
            layout,
            page_locked: true,
            rich_editor: Default::default(),
            split_pane: 620.,
            workspaces,
            active_workspace,
            scanned: Vec::new(),
            visibility: Default::default(),
            expanded: BTreeSet::new(),
            sidebar_selected: None,
            sidebar_open: true,
            sidebar_width,
            sidebar_auto_hidden: false,
            scan_generation: 0,
            scan_rx: None,
            scan_pending: false,
            sidebar_width_changed_at: None,
            reading_changed_at: None,
            sidebar_dragging: false,
            message: None,
            preview_scroll: 0.,
            preview_scroll_reset: false,
            block_window: crate::preview::md_window::BlockWindow::default(),
            translation_scroll: 0.,
            translation_window: crate::preview::md_window::RowWindow::default(),
            translate_base: Default::default(),
            reading_style_key: None,
            code_session: crate::preview::code::CodeSession::default(),
            math_cache: crate::preview::math::MathCache::default(),
            mermaid_cache: crate::preview::mermaid::MermaidCache::default(),
            remote_images: crate::preview::md_image::remote::RemoteImages::default(),
            lightbox: crate::preview::lightbox::Lightbox::default(),
            image_cache: crate::preview::md_image::ImageCache::new(),
            trail_cache: None,
            heights_for: None,
            jump_row: None,
            scroll_jump: None,
            reading_scroll_response: None,
            outline_reveal: false,
            scroll_sync_anchor: crate::workspace::scroll_sync::ScrollSyncAnchor::default(),
        }
    }

    /// 当前配置推导的阅读区排版规格（原文 / 译文 / 分栏共用）。
    /// 侧栏是否可见:用户开着、没被窄窗收起、且窗口宽够放下侧栏 + 最小主区。
    /// (原版 `sidebar_visible`:need = rail_width + WINDOW_MIN_WIDTH)
    pub(crate) fn sidebar_visible(&self, window_width: f32) -> bool {
        self.sidebar_open
            && !self.sidebar_auto_hidden
            && window_width >= self.sidebar_width + SIDEBAR_MIN_MAIN
    }

    /// 窄窗自动收起:宽 < need 收起;宽 > need + 40 恢复(回差防抖)。
    /// 不改写 `sidebar_open`(原版口径,用户开关不被自动逻辑修改)。
    fn sync_sidebar_auto_hide(&mut self, window_width: f32) {
        let need = self.sidebar_width + SIDEBAR_MIN_MAIN;
        if window_width < need {
            self.sidebar_auto_hidden = true;
        } else if window_width > need + 40. {
            self.sidebar_auto_hidden = false;
        }
    }
}

impl cpui::App for App {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        self.menu.begin_frame();
        self.image_cache.begin_frame();
        self.gallery_thumbs.borrow_mut().begin_frame();
        // 聚焦态只反映本帧渲染出的源码编辑器；切到预览/主页/设置/宫格后不能残留
        // 旧焦点让全局快捷键改到看不见的编辑器（审计 20·3 / 25·1）。
        self.source_editor.focused = false;
        // 全局消息位置:固定中下(cpui toast 默认右下,这里统一)。
        ui.set_toast_position(cpui::ToastPosition::BottomCenter);

        // 转场快照链路:上一帧的导航 press 在帧首兑现(离屏捕获旧/新画面,§7.1);
        // poll 必须每帧跑(Live 起表与补捕获依赖它);设置整页替换时取消在途转场。
        let view = crate::gallery::snapshot::view_source(self, ui);
        crate::gallery::transition::poll(self, ui, &view);
        if self.active_surface() == ActiveSurface::Settings {
            crate::gallery::transition::cancel_all(self);
        }

        // 窄窗自动收起侧栏(need = 侧栏宽 + 最小窗宽;宽于 need+40 才恢复)。
        self.sync_sidebar_auto_hide(ui.window_size().0);

        // 启动恢复 / 命令行打开:只跑一次(用 startup_path 是否已清空判定)。
        crate::boot::apply_startup(self, ui);

        // 侧栏扫描结果落地(每帧收割一次后台扫描)。
        crate::workspace::sidebar::poll_scan(self);
        // 宫格缩略图按当前目录按需加载（Q-158；审计 20·5 校验已移后台线程）。
        crate::gallery::rebuild::poll_rebuild(self, ui);
        // 设置页后台探测结果(测试连接 / 拉取模型 / 目录更新)。
        crate::settings::settings_probe::poll(self);
        // 代理自动检测与连通测试的结果收割(及自动模式首次检测)。
        crate::settings::settings_proxy::poll(self, ui);
        // 阅读排版滑杆的防抖落盘。
        crate::settings::reading::poll_save(self, ui);
        // 后台解析结果落地 + 编辑器 200ms 防抖 apply_source。
        self.poll_parse();
        self.poll_selection();
        self.debounce_source(ui);
        // 翻译事件收割(批次进行中挂 150ms 流式节拍)。
        self.poll_translation(ui);
        // 自检:文档就绪后自动开始全文翻译(offscreen 的 `+translate-run`)。
        if self.debug_translate && self.units_ready {
            self.debug_translate = false;
            self.toggle_translation(ui);
        }
        // 自检:文档就绪后切到译文 / 对照视图(offscreen 的 `+translation` / `+both`)。
        if let Some(side) = self.offscreen_translation
            && self.units_ready
        {
            self.offscreen_translation = None;
            self.set_translation_view(side, ui);
        }
        // 自检：文档就绪后自动解锁进入编辑页（offscreen 的 `wysiwyg`）。
        crate::richtext::poll_offscreen_unlock(self);
        // 窗口化翻译的滚动轮询节拍(进入译文期间)。
        self.poll_scroll_window(ui);

        // 窗口标题:文档名 + 应用名,脏标记加 `*`(原版 window_title 口径)。
        ui.set_title(crate::workspace::document::window_title(
            &self.document,
            self.dirty,
        ));

        // 根界面:顶栏 + 正文(侧栏列 + 内容区);对话框与通知在根层之上。
        crate::shell::title_bar::root(self, ui);
        // 图片 lightbox(W5):最顶层遮罩层;打开时模态,动作快捷键不穿透。
        crate::preview::lightbox::render(self, ui);
        // 富编辑页本帧未渲染（锁定/主页/设置/宫格）时清掉旧焦点，动作快捷键前生效；
        // 编辑页可见时由 `handle_input` 写入 canvas 实际焦点（审计 25·1，仿 source_editor）。
        if !self.is_editing_page() {
            self.rich_editor.blur();
        }
        // 录制中不消费动作键:否则录制 Ctrl+S 会先存盘。
        if self.shortcut_capture.is_none() && !self.lightbox.is_open() {
            crate::shell::shortcuts::handle_actions(self, ui);
        }
        crate::shell::shortcuts::handle_capture(self, ui);
        self.menu.end_frame();
    }

    /// 位图层（转场 / 编辑页图片）：`App::paint` 直通渲染器画像素（`custom_area` 的 tag 分发）。
    fn paint(&mut self, tag: u32, frame: &mut cpui::Frame<'_>, rect: cpui::Rect) {
        crate::paint_layer::paint(self, tag, frame, rect);
    }

    /// 关窗拦截:有未保存改动先确认;否则落盘缓存与防抖中的配置后放行。
    fn close_requested(&mut self, _window: cpui::Window) -> bool {
        crate::files::save::handle_close_request(self)
    }
}
