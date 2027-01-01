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

/// 启动组装（`App::new`）拆在独立文件守 600 行（审计 28·13）。
#[path = "app_init.rs"]
mod init;

/// cpui 运行入口与多窗口派发（`cpui::App` 实现）拆在独立文件守 600 行。
#[path = "app_runner.rs"]
mod runner;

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
    LibraryRoots,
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
            // Edit 是 Preview 页的未锁编辑态，布局本身落在 Preview（解锁由打开流程接线）。
            aimio_config::DefaultLayout::Preview | aimio_config::DefaultLayout::Edit => {
                Layout::Preview
            }
        }
    }
}

/// 宫格/列表当前目录缓存键：(目录, 扫描代次, 语言, 生效排序, 数据)。
type GalleryCache<T> = Option<(
    PathBuf,
    u64,
    aimio_i18n::Locale,
    aimio_gallery::SortSpec,
    Vec<T>,
)>;

/// 根视图摘要后台加载的回传通道（审计 35·14）：(扫描代次, 语言, 排序, 已排序条目)。
pub(crate) type RootsLoadRx = std::sync::mpsc::Receiver<(
    u64,
    aimio_i18n::Locale,
    aimio_gallery::SortSpec,
    Vec<aimio_gallery::GalleryEntry>,
)>;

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
    /// 统一文本真源：源码文本、选区、撤销历史与行索引（Phase-29 M2）。
    pub(crate) text: aimio_editor::TextDoc,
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
    /// 上一帧源码编辑器是否聚焦（`source_editor.focused` 每帧开头清零，绘制期用它判断平滑）。
    pub(crate) editor_was_focused: bool,
    /// Phase-28：非 Markdown 只读查看器会话（文本/图片；`Document::Viewer` 时有效）。
    pub(crate) viewer: Option<crate::workspace::viewer::ViewerSession>,
    /// 查看器后台读取结果通道（帧首收割后清空）。
    pub(crate) viewer_rx: Option<std::sync::mpsc::Receiver<crate::workspace::viewer::ViewerLoad>>,
    // ===== 翻译(translate;M3) =====
    /// 编辑器内容的镜像:200ms 防抖后 apply_source,解析/预览/导出都以它为准。
    pub(crate) source: String,
    /// 状态栏字数/行数缓存(非空白字符数, 行数):随 `source` 在内容变更点更新(apply_source / 切文档 / 清文档)。
    pub(crate) source_counts: (usize, usize),
    pub(crate) base_reading: crate::workspace::reading_base::ReadingBase,
    /// 本地/data 图片后台解码队列（Q-211）。
    pub(crate) local_images: crate::md_base::local::LocalImages,
    /// 最近一帧的 UI 唤醒器：后台解析完成后唤醒下一帧收割（静止阅读页也能刷新）。
    pub(crate) ui_waker: Option<cpui::Waker>,
    /// 新建文档载入后要自动进入编辑态的路径（`create_document` 设置，`switch_to` 消费）。
    pub(crate) edit_on_load: Option<PathBuf>,
    /// 当前文档是尚未落盘的新建草稿（仅内存；首次保存才创建文件/进侧栏/最近）。
    pub(crate) draft_new: bool,
    /// 整篇预览的脚注索引(解析落地时构建一次,Rc 共享给渲染;每帧全树重建是审计 13·21 的 CPU 空烧源)。
    pub(crate) footnote_index: std::rc::Rc<aimio_markdown::semantic::footnote::FootnoteIndex>,
    /// 译文结构保持投影：原活文档块结构不变、只替换译文文本（同基座排版）。
    pub(crate) translation_projection: Option<aimio_markdown::document::RichDoc>,
    /// 投影重建版本号：译文视图据此决定是否丢弃旧交互态/选区。
    pub(crate) translation_revision: u64,
    /// 译文呈现方式:替换(仅译文)或上下对照(与配置 default_translation 对应,设置页可改)。
    pub(crate) translation_side_by_side: bool,
    /// 图片相对路径基准(当前文档所在目录)。
    pub(crate) image_base: PathBuf,
    pub(crate) wiki_links: crate::workspace::wiki::WikiLinksState,
    /// 编辑器值与镜像不一致的起始时刻(elapsed 秒);防抖期满即 apply_source。
    pub(crate) source_dirty_at: Option<f64>,
    /// 编辑器值有变化信号(富编辑回写/外部改写置位;源码编辑走 rev 比对):
    /// 防抖检查的代次门控,无信号帧 O(1) 早退(审计 27·14)。
    pub(crate) editor_mutated: bool,
    /// 防抖上次见过的源码编辑器修订号。
    pub(crate) debounce_rev_seen: u64,
    /// 翻译单元(带 range + key)、顶层块范围、标题大纲(后台解析落地)。
    pub(crate) units: Vec<TranslationUnit>,
    pub(crate) block_ranges: Vec<Range<usize>>,
    pub(crate) outline: Vec<aimio_markdown::parse::Heading>,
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
    /// 经 IPC 收到的 GUI-bridge 动作队列（Q-206；每帧由 `apply_pending_bridge` 消费）。
    pub(crate) pending_bridge: Vec<String>,
    /// 本帧标题块的(顶层块索引, 屏幕 y),由预览渲染写入。
    pub(crate) outline_tops: Vec<(usize, f32)>,
    pub(crate) units_ready: bool,
    /// 原文代次:编辑器内容一变就 +1,作废全部在途解析与翻译。
    pub(crate) units_generation: u64,
    /// 在途解析的结果通道(单工作线程;收割后置 None):前缀首屏先回填、整篇完成后替换。
    pub(crate) parse_rx: Option<std::sync::mpsc::Receiver<crate::translate::ParseUpdate>>,
    /// 解析在途时又收到新内容:落地后补跑一次(不为每次防抖叠加线程)。
    pub(crate) parse_pending: bool,
    /// 后台解析取消令牌：切文档/内容变更时写入新代次，解析线程在阶段间检查让位。
    pub(crate) parse_token: Arc<std::sync::atomic::AtomicU64>,
    /// 文档打开代次：递增即作废旧的后台读盘/解析结果。
    pub(crate) document_generation: u64,
    /// 后台异步读盘结果通道（原文 + 译文缓存）；None = 无在途。
    pub(crate) load_rx: Option<std::sync::mpsc::Receiver<crate::workspace::document::DocumentLoad>>,
    /// 选区翻译在途结果:(选区尾, 发起时内容字节数, 译文或失败原因);内容快照防旧偏移插入。
    pub(crate) selection_rx: Option<crate::editor::editor_commands::SelectionReceiver>,
    /// 选区翻译在途取消句柄(审计 43·28):与结果通道同生命周期,关闭文档时一并作废。
    pub(crate) selection_cancel: Option<aimio_translate::CancelToken>,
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
    /// 文档子窗口（编辑页 Ctrl/点击本地 md 新窗口打开；独立 App 会话，十一轮）。
    pub(crate) doc_windows: crate::doc_windows::DocWindows,
    /// 最近一帧 `App::ui` 所属窗口（`App::paint` 据此取根/子会话的转场位图计划）。
    pub(crate) paint_window: Option<cpui::Window>,
    // ===== 视图 =====
    pub(crate) main_view: MainView,
    /// 侧栏当前分组(主页 / 资料库;未实现分组后续扩展)。
    pub(crate) active_section: crate::workspace::section::SectionId,
    pub(crate) library_roots: bool,
    pub(crate) library_expanded: bool,
    /// 工作区详情页的侧栏模式：Some(工作区根) 时左栏隐藏主页/资料库，只显示该工作区文件树。
    /// 仅 UI 瞬态，不持久化。
    pub(crate) workspace_detail: Option<PathBuf>,
    /// 页面导航历史（左上主页/后退/前进按钮共用）。
    pub(crate) history: crate::workspace::history::History,
    /// 菜单「定位到侧栏」的待处理请求(Q-188);树渲染帧内消费(展开祖先链 +
    /// 选中 + 滚动到可见),消费即清空。
    pub(crate) sidebar_reveal: Option<PathBuf>,
    /// 进设置页前的主视图,离开设置页时恢复(设置不破坏资料库内容状态)。
    pub(crate) settings_return: MainView,
    /// 设置页左导航宽度快照(进入设置页时取主侧栏宽度,会话内不变;Q-189)。
    pub(crate) settings_nav_width: f32,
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
    // ===== 快速打开弹层（Phase-17）=====
    /// 弹层是否打开（打开时阻断其它全局快捷键）。
    pub(crate) quick_open_open: bool,
    /// 输入框内容（cpui TextInput 直接绑定）。
    pub(crate) quick_open_query: String,
    /// 当前键盘选中行下标。
    pub(crate) quick_open_selected: usize,
    /// 结果列表滚动偏移（上一帧读取）。
    pub(crate) quick_open_scroll: f32,
    /// 首次渲染需强制重算命中（打开后查询为空且缓存查询也为空）。
    pub(crate) quick_open_dirty: bool,
    /// 已收集的当前条目表（打开或扫描代次变化时重建）。
    pub(crate) quick_open_entries: Vec<aimio_workspace::QuickOpenEntry>,
    /// 条目表对应的扫描代次与工作区数。
    pub(crate) quick_open_entries_gen: u64,
    pub(crate) quick_open_entries_workspaces: usize,
    /// 当前命中结果（缓存；查询/代次变化时重算）。
    pub(crate) quick_open_hits: Vec<aimio_workspace::QuickOpenHit>,
    /// 命中总数超过上限（显示截断提示）。
    pub(crate) quick_open_truncated: bool,
    /// 当前结果是否是空查询的「最近」分组。
    pub(crate) quick_open_group: bool,
    /// 命中结果对应的查询串。
    pub(crate) quick_open_cache_query: String,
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
    /// 设置页「存储与清理」状态（占用缓存 + 待确认清除项）。
    pub(crate) storage: crate::settings::settings_storage::StorageUi,
    /// 设置页「关于 › 应用更新」状态机与后台任务通道。
    pub(crate) update_ui: crate::settings::settings_update::UpdateUi,
    /// 宫格的目录栈(栈顶 = 当前目录;面包屑可回退)。
    pub(crate) gallery_stack: Vec<PathBuf>,
    /// 目录变化后的下一帧把宫格滚动归零(进子目录 / 面包屑回退都置位)。
    pub(crate) gallery_scroll_reset: bool,
    /// 缩略图状态管理器（跨宫格页面/视图切换常驻；与转场快照共享的 Rc）。
    pub(crate) gallery_thumbs: crate::gallery::thumb::SharedThumbStore,
    /// 当前目录的卡片缓存与列表行缓存；键变时同步重建（审计 20·7 / Phase-16）。
    pub(crate) gallery_cards: GalleryCache<Card>,
    pub(crate) gallery_rows: GalleryCache<aimio_gallery::ListRow>,
    /// 资料库根视图的工作区条目缓存（Q-187，已排序）；键 = (扫描代次, 语言, 排序)。
    pub(crate) gallery_roots: Option<(
        u64,
        aimio_i18n::Locale,
        aimio_gallery::SortSpec,
        Vec<aimio_gallery::GalleryEntry>,
    )>,
    /// 宫格滚动偏移(上一帧读取,用于只声明可见行)。
    pub(crate) gallery_scroll: f32,
    /// 目录访问记录待落盘时刻（审计 28·4：导航只改内存，帧首防抖落盘）。
    pub(crate) gallery_access_dirty_at: Option<std::time::Instant>,
    /// 宫格槽位布局状态（即时几何 + 可见行窗口化；切目录自动重置）。
    pub(crate) gallery_layout: crate::gallery::layout::State,
    /// 可见文件夹卡摘要懒加载（Q-211；进入目录不批量扫描子目录）。
    pub(crate) gallery_folder_summaries: crate::gallery::folder_summary::FolderSummaries,
    /// 工作区扫描代次:每次扫描落地 +1(卡片/缩略失效键)。
    pub(crate) scan_epoch: u64,
    /// 进出转场的状态机(gallery-cards §7:离屏快照 + 双位图合成)。
    pub(crate) transition: crate::gallery::transition::State,
    /// 离开宫格后的空闲工作集回收（Q-166）。
    pub(crate) gallery_memory: crate::gallery::memory::State,
    pub(crate) layout: Layout,
    /// 从宫格/列表页打开文档时暂不联动侧栏（仅侧栏/主页等入口保持联动）。
    pub(crate) suppress_sidebar_sync: bool,
    /// Phase-10：锁/编辑两态（默认锁住阅读页）与解锁编辑页会话状态。
    pub(crate) page_locked: bool,
    pub(crate) rich_editor: crate::richtext::RichEditorState,
    /// Phase-29 共享显示状态（源码展开 / 标记固定显隐）；预览/编辑/分栏共用，切文档清空。
    pub(crate) display: aimio_markdown::typeset::SourceDisplay,
    /// 分栏右栏宽度(320..1000;拖动不落盘,原版只存内存)。
    pub(crate) split_pane: f32,
    // ===== 侧栏(sidebar) =====
    pub(crate) workspaces: Vec<PathBuf>,
    /// 侧栏当前显示的工作区(顶部下拉切换;空 = 无工作区)。
    pub(crate) active_workspace: Option<PathBuf>,
    /// (工作区根, 扫描结果)。完整扫描仅手动重扫/快速打开时触发；日常按需用 `dir_cache`。
    pub(crate) scanned: Vec<(PathBuf, crate::workspace::ScanOutcome)>,
    /// 分层目录节点缓存（Phase-21）：目录路径 → 该目录两层渲染视图（只读本层 + 直接子目录节点）。
    pub(crate) dir_cache: std::collections::HashMap<PathBuf, aimio_workspace::DirListing>,
    /// 目录缓存最近访问 tick（Q-211 回收：超上限时从最久未访问/离当前页最远的目录开始回收）。
    pub(crate) dir_cache_used: std::collections::HashMap<PathBuf, u64>,
    pub(crate) dir_cache_clock: u64,
    /// 已写入侧栏扫描占位树的目录（侧栏按需加载；宫格导航不写它，侧栏保持静止）。
    pub(crate) sidebar_loaded: std::collections::HashSet<PathBuf>,
    /// 侧栏展开等待目录数据落地的目录（后台读盘在途时登记，落地时同步侧栏树；审计 35·14）。
    pub(crate) sidebar_wants: std::collections::BTreeSet<PathBuf>,
    /// 目录视图在途后台加载（审计 35·14：动作帧 live 读目录一层在映射盘/SMB 断连时
    /// 可能阻塞数秒，后台线程读取 + 帧内收割回填，首帧短暂等待本地盘结果等效同步）。
    pub(crate) dir_load: Option<crate::workspace::sidebar::DirLoadInflight>,
    /// 根视图摘要在途后台加载（审计 35·14：根摘要帧内同步读每工作区根一层，同款后台化）。
    pub(crate) roots_load: Option<RootsLoadRx>,
    /// 是否已发起/完成一次全量扫描（仅快速打开 / 手动重扫使用，不在启动/进入目录时全扫）。
    pub(crate) full_scan_done: bool,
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
    /// 本次在途扫描是否为全量（false = 单工作区刷新，回填只合并目标根；Q-234）。
    pub(crate) scan_full: bool,
    /// 侧栏宽度最近一次变化的时间(elapsed 秒);350ms 无变化即落盘配置。
    pub(crate) sidebar_width_changed_at: Option<f64>,
    /// 阅读排版滑杆最近一次变化的时间(elapsed 秒);防抖落盘配置。
    pub(crate) reading_changed_at: Option<f64>,
    /// 文档/代码字体下拉的系统字体目录（后台预扫 + 运行期缓存，Q-225-B）。
    pub(crate) font_prefs: crate::settings::fonts::FontPrefs,
    /// 正在拖动侧栏分隔条。
    pub(crate) sidebar_dragging: bool,
    // ===== 消息与通知(原版 notice 的单条镜像;toast 在 M6 接入) =====
    pub(crate) message: Option<String>,
    // ===== 性能(预览窗口化状态) =====
    /// 预览/编辑/译文共用的唯一文档视口（偏移 + 锚点）。
    pub(crate) viewport: crate::workspace::doc_viewport::DocViewport,
    pub(crate) translate_base: crate::translate::translate_base::TranslateViewState,
    /// 上一帧生效的阅读偏好键 `(字号, 行高比 bits, 段落间距 bits)`；变化时清基座交互态。
    pub(crate) reading_style_key: Option<(u8, u32, u32)>,
    /// 默认显示为「编辑」：新文档解析就绪后自动解锁进入编辑页（Phase-27）。
    pub(crate) pending_open_edit: bool,
    /// GIF 播放状态（阅读/译文共享，按解码内容实例键控）。
    pub(crate) gifs: aimio_markdown::media::image::GifPlayer,
    /// 远程图片会话(后台下载 + 磁盘缓存 + 失败去重;W3)。
    pub(crate) remote_images: crate::md_base::remote::RemoteImages,
    /// 图片 lightbox 会话(遮罩/缩放/平移;W5)。
    pub(crate) lightbox: crate::preview::lightbox::Lightbox,
    /// 预览图片复制到剪贴板的后台 PNG 编码结果通道（Q-245）。
    pub(crate) preview_image_copy: Option<std::sync::mpsc::Receiver<Result<Vec<u8>, String>>>,
    /// 图片另存为后台写盘结果通道（审计 45·17：UI 帧内不再同步读/编码/写盘）。
    pub(crate) preview_image_save: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    /// 图片另存为待写内容（保存对话框返回前暂存；Q-245）。
    pub(crate) pending_image_save: Option<crate::preview::image_actions::PendingImageSave>,
    /// 主页最近条目缓存（key, 刷新时刻, 条目）：避免每帧同步 stat 最近路径
    /// （离线网络盘/断映射盘整页卡死；审计 45 附录；TTL 内且配置签名未变即复用）。
    #[allow(clippy::type_complexity)]
    pub(crate) home_recent_cache:
        std::cell::RefCell<Option<(u64, std::time::Instant, Vec<aimio_workspace::RecentEntry>)>>,
    /// 面包屑链缓存(审计 16·7):键 = (文档路径, 工作区列表)——顶栏每帧渲染
    /// 不再做 2+N 次 `canonicalize`(网络盘上单次可达数十 ms)。
    pub(crate) trail_cache: Option<crate::workspace::TrailCacheEntry>,
    /// 目录/脚注跳转的目标顶层块。
    pub(crate) jump_row: Option<usize>,
    /// 在途的平滑跳转动画。
    pub(crate) scroll_jump: Option<crate::workspace::scroll_motion::ScrollJump>,
    /// 阅读滚动容器的 response(目录跟随/分栏同步读取 offset)与目录当前项入视口标记。
    pub(crate) reading_scroll_response: Option<cpui::Response>,
    pub(crate) outline_reveal: bool,
    /// 目录面板当前项跟随的平滑滚动动画(瞬态)。
    pub(crate) outline_follow: Option<crate::workspace::outline::OutlineFollow>,
    /// 分栏同步的防回弹锚点（源码字节位置）。
    pub(crate) scroll_sync_anchor: crate::workspace::scroll_sync::ScrollSyncAnchor,
    /// 源码编辑器上一帧滚动偏移（分栏切入选中位置用）。
    pub(crate) source_scroll_offset: f32,
    /// 进入分栏时源码编辑器下一帧要定位到的源码字节（按锚点换算）。
    pub(crate) source_scroll_byte: Option<usize>,
}

impl App {
    /// 侧栏是否可见:用户开着、没被窄窗收起、且窗口宽够放下侧栏 + 最小主区。
    /// (原版 `sidebar_visible`:need = rail_width + WINDOW_MIN_WIDTH)
    pub(crate) fn sidebar_visible(&self, window_width: f32) -> bool {
        self.sidebar_open
            && !self.sidebar_auto_hidden
            && window_width >= self.sidebar_width + SIDEBAR_MIN_MAIN
    }

    /// 设置页左导航是否可见:与 `sidebar_visible` 同口径,宽度用进入时快照(Q-189)。
    pub(crate) fn settings_nav_visible(&self, window_width: f32) -> bool {
        self.sidebar_open
            && !self.sidebar_auto_hidden
            && window_width >= self.settings_nav_width + SIDEBAR_MIN_MAIN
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

impl App {
    /// 单窗口界面构建（根窗口与文档子窗口共用；调用方已按 `ui.window()` 选定会话）。
    pub(crate) fn ui_inner(&mut self, ui: &mut cpui::Ui<'_>) {
        self.ui_waker = Some(ui.waker());
        self.remote_images.set_frame_now(ui.elapsed());
        self.remote_images.begin_frame();
        self.menu.begin_frame();
        // 聚焦态只反映本帧渲染出的源码编辑器；切到预览/主页/设置/宫格后不能残留
        // 旧焦点让全局快捷键改到看不见的编辑器（审计 20·3 / 25·1）。
        self.editor_was_focused = self.source_editor.focused;
        self.source_editor.focused = false;
        // Phase-29 M4：`TextDoc.selection` 是唯一选区；非解锁编辑页（源码页/分栏/锁定阅读）
        // 的点击与右栏点选需把派生规划器选区副本同步回来；编辑页内由 `handle_input`
        // /`with_editor` 自己维护两份选区，帧首不得覆盖页内对象/浮层选区。
        if !self.is_editing_page()
            && self.rich_editor.source_focus.is_none()
            && let Some(editor) = self.rich_editor.editor.as_mut()
        {
            editor.selection = self.text.selection().snapped(&editor.doc.source);
        }
        // 全局消息位置:固定中下(cpui toast 默认右下,这里统一)。
        ui.set_toast_position(cpui::ToastPosition::BottomCenter);

        // 转场快照链路:上一帧的导航 press 在帧首兑现(离屏捕获旧/新画面,§7.1);
        // poll 必须每帧跑(Live 起表与补捕获依赖它);设置页也接入页面转场(Q-189)。
        let view = crate::gallery::snapshot::view_source(self, ui);
        crate::gallery::transition::poll(self, ui, &view);

        // 窄窗自动收起侧栏(need = 侧栏宽 + 最小窗宽;宽于 need+40 才恢复)。
        self.sync_sidebar_auto_hide(ui.window_size().0);

        // 启动恢复 / 命令行打开:只跑一次(用 startup_path 是否已清空判定)。
        crate::boot::apply_startup(self);

        // 侧栏扫描结果落地(每帧收割一次后台扫描)。
        crate::workspace::sidebar::poll_scan(self);
        // 后台目录读盘结果一到就回填（文档页/转场期间也照常落地）。
        crate::workspace::sidebar::poll_dir_load(self);
        // 宫格缩略图按当前目录按需加载（Q-158；审计 20·5 校验已移后台线程）。
        crate::gallery::rebuild::poll_rebuild(self, ui);
        // 目录访问记录的防抖落盘（审计 28·4）。
        crate::gallery::poll_access_save(self);
        // 离开宫格后的空闲工作集回收（Q-166）。
        crate::gallery::memory::poll(self, ui);
        // 设置页后台探测结果(测试连接 / 拉取模型 / 目录更新)。
        crate::settings::settings_probe::poll(self);
        // 代理自动检测与连通测试的结果收割(及自动模式首次检测)。
        crate::settings::settings_proxy::poll(self, ui);
        // 应用内更新：启动自动检查 / 检查与下载结果收割 / 安装退出。
        crate::settings::settings_update::poll(self, ui);
        // 阅读排版滑杆的防抖落盘。
        crate::settings::reading::poll_save(self, ui);
        // 系统字体目录后台预扫与结果收割。
        crate::settings::fonts::poll(self, ui);
        // 后台读盘结果落地（先出文档骨架，读盘/缓存读取完成再回填）+ 后台解析结果落地 + 编辑器 200ms 防抖 apply_source。
        self.poll_document_load();
        self.poll_viewer_load();
        self.poll_image_copy(ui);
        self.poll_image_save();
        self.poll_parse();
        crate::richtext::poll_session(self);
        crate::md_base::local::poll(self, ui);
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
        self.sync_wiki_links();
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
            crate::single_instance::apply_pending_bridge(self, ui);
        }
        crate::shell::shortcuts::handle_capture(self, ui);
        self.sync_nav_history();
        self.menu.end_frame();
        self.remote_images.end_frame(ui);
    }
}
