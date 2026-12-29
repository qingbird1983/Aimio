//! 文档载入与切换:当前打开的是哪一篇、切换时重置什么、有未保存改动时怎么拦。
//!
//! 切换文档与关闭窗口共用同一个「保存 / 不保存 / 取消」对话框
//! ([`crate::files::save::confirm_unsaved`]),只是确认后的落点不同:
//! 关闭 → 关闭窗口;切换 → 载入另一篇。
//!
//! 与原 Aimio 的差异只有一处:窗口标题的应用名(Aimio → Aimio)。

use aimio_i18n::t;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use crate::app::App;
use crate::settings::config_store::save_config;

pub(crate) use aimio_workspace::{Document, cache_dir_for};

/// 后台异步读盘结果（原文 + mtime + 译文缓存；读盘/缓存读取都不占 UI 动作帧）。
pub(crate) struct DocumentLoad {
    pub(crate) generation: u64,
    pub(crate) path: PathBuf,
    pub(crate) outcome: Result<LoadedDocument, String>,
}

pub(crate) struct LoadedDocument {
    pub(crate) text: String,
    pub(crate) modified: Option<std::time::SystemTime>,
    pub(crate) cache: aimio_translate::TranslationCache,
    pub(crate) cache_file: PathBuf,
    /// 读盘时捕获的引擎域与工作区列表：落地时比对，在途期间切过引擎/工作区
    /// 则按当前值重读缓存（审计 35·6：否则旧域缓存按新 scope 全 miss 且跨域混写）。
    pub(crate) domain: aimio_workspace::TranslationDomain,
    pub(crate) workspaces: Vec<PathBuf>,
}

/// 应用显示名(窗口标题、任务栏;与配置目录同名)。
pub(crate) const APP_NAME: &str = "Aimio";

/// 未保存确认后的落点:切换到另一篇,或关闭窗口(app.rs 的 `unsaved` 字段类型)。
#[derive(Debug)]
pub(crate) enum UnsavedProceed {
    Switch(PathBuf),
    CloseWindow,
}

/// 窗口标题:文档名 + 应用名;读取失败时加后缀;脏标记加 `*` 前缀。
pub(crate) fn window_title(document: &Document, dirty: bool) -> String {
    // `name` 存的是完整路径(改名映射用);标题只显示文件名。
    let label = |name: &str| {
        Path::new(name)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(name)
            .to_owned()
    };
    let title = match document {
        Document::Loaded { name } | Document::Loading { name } | Document::Viewer { name } => {
            format!("{} — {APP_NAME}", label(name))
        }
        Document::Failed { name, .. } => {
            format!(
                "{} — {APP_NAME}{}",
                label(name),
                t!("common-title-read-failed")
            )
        }
        Document::None => APP_NAME.to_owned(),
    };
    if dirty { format!("*{title}") } else { title }
}

/// 配置读取失败的原因;文案按界面语言生成,所以这里只存结构化信息。
#[derive(Clone)]
pub(crate) enum ConfigFailure {
    DirUnavailable,
    Read(String),
}

impl App {
    /// 「打开文件」系统对话框(结果在顶栏 `collect_dialogs` 收割)。
    pub(crate) fn prompt_open_file(&mut self, ui: &mut cpui::Ui<'_>) {
        self.dialogs.open(
            ui,
            crate::shell::dialogs::FileAction::OpenFile,
            crate::shell::dialogs::FileRequest::OpenSupported,
        );
    }

    /// 切换到另一篇文档;与当前文档相同时什么都不做。
    ///
    /// 有未保存改动时先挂起确认(对话框在下一帧由 `save::render_unsaved` 声明):
    /// 取消 → 留在原文档(仍脏);保存 / 不保存 → 继续切换。
    pub(crate) fn open_document(&mut self, path: PathBuf) {
        // Phase-28：未开放格式不开（与扫描/过滤同口径的单一真源）。
        if aimio_workspace::document_kind(&path).is_none() {
            return;
        }
        self.enter_library_content();
        // 相同路径短路只对已加载/读盘中的文档生效（审计 18·11）：读取失败的文档（临时占用、
        // 网络盘瞬断）再次点击要能重载，而不是永远卡在失败页。只读查看器同路径也短路。
        if self
            .document_path
            .as_deref()
            .is_some_and(|current| crate::workspace::path_eq(current, &path))
            && match &self.document {
                Document::Loaded { .. } | Document::Loading { .. } => true,
                // 查看器失败态（损坏/临时读失败）再次点击要能重载重试。
                Document::Viewer { .. } => !matches!(
                    self.viewer.as_ref().map(|viewer| &viewer.state),
                    Some(crate::workspace::viewer::ViewerState::Failed(_))
                ),
                _ => false,
            }
        {
            self.main_view = crate::app::MainView::Document;
            // 同路径早退不触发 switch_to，消费掉宫格入口登记的「不联动侧栏」（审计 36 Should 20）。
            self.suppress_sidebar_sync = false;
            return;
        }
        if !self.dirty {
            self.switch_to(path);
            return;
        }
        self.unsaved = Some(UnsavedProceed::Switch(path));
    }

    /// 真正切换入口（Phase-28）：按文档类型分派到 Markdown 文档管线或只读查看器。
    pub(crate) fn switch_to(&mut self, path: PathBuf) {
        match aimio_workspace::document_kind(&path) {
            Some(aimio_workspace::DocumentKind::Markdown) => self.switch_to_markdown(path),
            Some(aimio_workspace::DocumentKind::Text) => {
                self.open_viewer(path, aimio_workspace::DocumentKind::Text)
            }
            Some(aimio_workspace::DocumentKind::Image) => {
                self.open_viewer(path, aimio_workspace::DocumentKind::Image)
            }
            None => {}
        }
    }

    /// Markdown 文档切换:载入新文档并重置全部派生状态。
    fn switch_to_markdown(&mut self, path: PathBuf) {
        self.viewer = None;
        self.viewer_rx = None;
        let edit_on_load = self.edit_on_load.take().filter(|pending| pending == &path);
        // 上一篇的翻译任务可能还在跑:让它停下,并让它的结果失效——
        // 否则它会把译文写进新文档的缓存文件。
        self.cancel.cancel();
        self.cancel = aimio_translate::CancelToken::new();
        self.translate_rx = None;
        // 选区翻译的在途结果同属上一篇:留着会把译文按旧偏移插进新文档正文。
        self.selection_rx = None;
        // 远程图片的会话缓存(解码位图)同属上一篇:切文档即释放,内存不随浏览单调增长
        // (审计 13·22);磁盘缓存还在,重新打开同一文档不费网络。
        // 注入式缓存一并置换(审计 33·2):它无预算,跨文档存活会随浏览无界增长。
        self.remote_images.clear();
        self.local_images.clear();
        self.base_reading.clear_remote_images();
        self.lightbox.close();
        // 收尾的 `finish_translation` 认 session,切换后不会再替上一篇落盘:
        // 已译段落必须在换缓存之前自己存下来。
        let cache_error = self.save_cache();

        let new_draft = edit_on_load.is_some();
        // 文档打开代次 +1：旧的后台读盘/解析结果全部作废（切文档立即让位新动作）。
        self.document_generation += 1;
        self.load_rx = None;
        self.units_generation += 1;
        self.parse_token
            .store(self.units_generation, std::sync::atomic::Ordering::Relaxed);
        self.parse_rx = None;
        self.parse_pending = false;

        // 先释放上一篇文档派生的大对象（不等到新文档解析完），页面骨架先出。
        self.base_reading.clear_document_cache();
        self.translate_base.clear();
        self.rich_editor.clear();
        self.cache = aimio_translate::TranslationCache::new();
        self.cache_file = None;
        self.source.clear();
        self.editor.clear();
        self.saved_text.clear();
        self.source_counts = (0, 0);
        self.dirty = false;
        self.source_editor.reset("");
        self.source_editor.set_highlight_language("markdown");
        self.source_editor.scroll_top = true;
        // 查找命中是上一份文档的字节范围，不能带到新文档。
        self.find.reset_matches();
        self.running = false;
        self.progress = None;
        self.failures.clear();
        self.stream_units.clear();
        self.commit_queue = aimio_translate::OrderedCommitter::new();
        self.visible_blocks = None;
        self.pumped_window = None;
        // 旧文档的译文投影不能留到新文档。
        self.translation_projection = None;
        self.translation_revision += 1;
        self.viewport.reset();
        // 上一篇文档的待跳锚点不带到新文档（审计 36 Nice）。
        self.pending_anchor = None;
        self.jump_row = None;
        self.scroll_jump = None;
        self.reading_scroll_response = None;
        self.scroll_sync_anchor = crate::workspace::scroll_sync::ScrollSyncAnchor::default();
        self.source_scroll_offset = 0.0;
        self.source_scroll_byte = None;
        self.stream_drawn = 0;
        self.source_dirty_at = None;
        self.message = cache_error
            .map(|error| t!("cmd-cache-write-failed", error = error.to_string()).to_string());
        self.page_locked = true;
        self.layout = self.config.default_layout.into();
        // 默认显示为「编辑」：非草稿文档解析就绪后解锁进入编辑页（草稿自己走编辑入口）。
        self.pending_open_edit =
            !new_draft && self.config.default_layout == aimio_config::DefaultLayout::Edit;
        self.translation_on = false;
        self.units.clear();
        self.block_ranges.clear();
        self.outline.clear();
        // 标题纯文本缓存属上一篇文档,一并作废(新大纲由解析落地时重建)。
        self.outline_titles.clear();
        self.outline_titles_dirty = true;
        // 大纲消费状态同样属上一篇(审计 27·17):延迟跳转的落点/高亮/行位表
        // 不清会把上一篇文档的索引带到新文档。
        self.outline_target = None;
        self.outline_active = None;
        self.outline_reveal = false;
        self.outline_follow = None;
        self.outline_tops.clear();
        self.units_ready = false;

        let name = path.display().to_string();
        // 新建草稿只存在于内存：首次保存才写盘（不提前创建空文件）；普通文档先进
        // `Loading` 骨架，原文与译文缓存由后台线程读入后回填（打开动作帧不读盘）。
        self.document = if new_draft {
            Document::Loaded { name }
        } else {
            Document::Loading { name }
        };
        self.document_path = Some(path.clone());
        self.loaded_mtime = None;
        self.draft_new = new_draft;
        // 图片相对路径基准 = 文档所在目录(预览的本地图片解析)。
        self.image_base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        self.enter_library_content();
        self.main_view = crate::app::MainView::Document;

        // 当前文档所属工作区切换(文档链路的一部分,不受侧栏联动分档影响)。
        let workspace_root =
            crate::workspace::workspace_root_for_normalized(&path, &self.workspaces);
        if let Some(root) = workspace_root.clone() {
            self.active_workspace = Some(root.clone());
            // 打开工作区下的文档也刷新该工作区的最近使用（Phase-17；落盘由下方 remember_document 触发）。
            aimio_workspace::remember_workspace(&mut self.config, &root);
        }
        // 详情侧栏模式绑定当前工作区：打开其他工作区的文档即退出详情模式。
        if let Some(detail) = self.workspace_detail.clone() {
            let inside = workspace_root
                .as_deref()
                .is_some_and(|root| crate::workspace::same_path(root, &detail));
            if !inside {
                self.leave_workspace_detail();
            }
        }
        // 侧栏联动分档(ADR-0018):资料库分组展开（或工作区详情树可见）时才高亮该文件
        // 并展开父链(文件树 reveal);收起时打开文档不惊动侧栏。宫格/列表页操作不联动侧栏（Phase-21）。
        let follow_sidebar = !std::mem::take(&mut self.suppress_sidebar_sync);
        if follow_sidebar && (self.library_expanded || self.workspace_detail.is_some()) {
            self.sidebar_selected = Some(path.clone());
            if let Some(root) = workspace_root {
                let mut ancestor = path.parent();
                while let Some(dir) = ancestor {
                    self.expanded.insert(dir.to_path_buf());
                    if crate::workspace::path_eq(dir, &root) {
                        break;
                    }
                    ancestor = dir.parent();
                }
            }
        }
        if new_draft {
            // 草稿未落盘：不记最近打开（避免指向不存在文件），保存成功时再登记。
            self.reparse_units();
            self.enter_new_document_editing();
        } else {
            self.remember_document(&path);
            self.spawn_document_load(path);
        }
    }

    /// 后台读盘 + 读译文缓存；动作帧只登记在途并先显示骨架，不阻塞 UI 线程。
    fn spawn_document_load(&mut self, path: PathBuf) {
        let generation = self.document_generation;
        let workspaces = self.workspaces.clone();
        let domain = self.translation_domain();
        let cache_dir = cache_dir_for(&path);
        let waker = self.ui_waker.clone();
        let (tx, rx) = mpsc::channel();
        self.load_rx = Some(rx);
        std::thread::spawn(move || {
            let outcome = aimio_workspace::read_text(&path).map(|text| {
                let modified = std::fs::metadata(&path)
                    .and_then(|meta| meta.modified())
                    .ok();
                let (cache, cache_file) =
                    aimio_workspace::load_document_cache(&cache_dir, &path, &workspaces, domain);
                LoadedDocument {
                    text,
                    modified,
                    cache,
                    cache_file,
                    domain,
                    workspaces: workspaces.clone(),
                }
            });
            let _ = tx.send(DocumentLoad {
                generation,
                path,
                outcome,
            });
            if let Some(waker) = waker {
                waker.wake();
            }
        });
    }

    /// 帧首收割后台读盘结果：只接受当前代次与当前路径；落地后启动首屏渐进解析。
    pub(crate) fn poll_document_load(&mut self) {
        let Some(result) = self.load_rx.as_ref().map(|rx| rx.try_recv()) else {
            return;
        };
        let loaded = match result {
            Ok(loaded) => loaded,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.load_rx = None;
                // 读盘线程意外死亡（线程体 panic）：页面永久骨架，且同路径重载
                // 入口被 `open_document` 的 Loading 短路拦住，只有打开别的文档才能
                // 逃出。转成读失败态兜底（审计 35·9：正常 IO 错误都有 Failed 兜底，
                // 唯独此分支没有）；用户已切走（代次/路径变化）时不打断新文档。
                if matches!(self.document, Document::Loading { .. }) {
                    let name = self
                        .document_path
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default();
                    self.document = Document::Failed {
                        name,
                        error: t!("errors-load-interrupted").to_string(),
                    };
                    // 没有后续解析任务：结束“解析中”态，避免加载指示常驻。
                    self.units_ready = true;
                }
                return;
            }
        };
        self.load_rx = None;
        if loaded.generation != self.document_generation
            || self.document_path.as_deref() != Some(loaded.path.as_path())
        {
            return;
        }
        let name = loaded.path.display().to_string();
        match loaded.outcome {
            Ok(document) => {
                let text = document.text;
                // 读盘在途期间切过引擎域或工作区列表：按当前值重读缓存（一次本地读），
                // 否则旧域/旧桶缓存按当前 scope 全 miss（重翻）且新条目写进旧域文件（审计 35·6）。
                let (cache, cache_file) = if document.domain == self.translation_domain()
                    && document.workspaces == self.workspaces
                {
                    (document.cache, document.cache_file)
                } else {
                    aimio_workspace::load_document_cache(
                        &cache_dir_for(&loaded.path),
                        &loaded.path,
                        &self.workspaces,
                        self.translation_domain(),
                    )
                };
                self.document = Document::Loaded { name };
                self.loaded_mtime = document.modified;
                self.cache = cache;
                self.cache_file = Some(cache_file);
                // 换缓存后按当前默认模型重建作用域:旧文档缓存文件里的键带自己的 scope,互不串扰。
                self.apply_cache_scope();
                // 状态栏字数/行数随内容变更点更新(状态栏每帧只读缓存)。
                self.source_counts = crate::workspace::status_bar::counts(&text);
                self.source = text.clone();
                self.editor = text.clone();
                self.saved_text = text;
                self.source_editor.reset(&self.editor);
                self.source_editor.scroll_top = true;
                self.dirty = false;
                // 首屏渐进解析：前缀先回填首屏，整篇解析随后在后台替换（规范 12）。
                self.reparse_units_progressive();
            }
            Err(error) => {
                self.document = Document::Failed { name, error };
                // 没有后续解析任务：结束“解析中”态，避免加载指示常驻。
                self.units_ready = true;
            }
        }
    }

    /// 外部打开单个文档（双击、文件关联、命令行或已运行实例转交）：
    /// 不进资料库/工作区，只记最近打开；按开关收起侧栏。
    /// 应用内打开（侧栏、宫格、最近打开、文件对话框）走 [`Self::open_document`]，不收侧栏。
    pub(crate) fn open_external_file(&mut self, path: PathBuf) {
        if self.config.opened_file_hides_sidebar {
            self.sidebar_open = false;
        }
        self.open_document(path);
    }

    /// 清空到「未打开文档」:删除当前文档后回到空态。
    ///
    /// 与 [`Self::switch_to`] 的重置是同一组派生状态;这里没有新文档,
    /// 所以不再 `remember_document`。
    pub(crate) fn clear_document(&mut self) {
        self.viewer = None;
        self.viewer_rx = None;
        self.edit_on_load = None;
        self.draft_new = false;
        self.cancel.cancel();
        self.cancel = aimio_translate::CancelToken::new();
        self.translate_rx = None;
        // 与 `switch_to` 同款:选区翻译的在途结果不能再落地(没有文档可插)。
        self.selection_rx = None;
        // 在途读盘/解析结果随文档作废（代次递增 + 取消令牌）。
        self.document_generation += 1;
        self.load_rx = None;
        self.units_generation += 1;
        self.parse_token
            .store(self.units_generation, std::sync::atomic::Ordering::Relaxed);
        self.parse_rx = None;
        self.parse_pending = false;
        // 远程图片会话缓存随文档释放(审计 13·22);注入式缓存一并置换(审计 33·2)。
        self.remote_images.clear();
        self.local_images.clear();
        self.base_reading.clear_document_cache();
        self.translate_base.clear();
        self.lightbox.close();
        self.document = Document::None;
        self.document_path = None;
        self.source.clear();
        self.source_counts = (0, 0);
        self.editor.clear();
        self.saved_text.clear();
        self.dirty = false;
        self.source_editor.reset("");
        self.source_editor.set_highlight_language("markdown");
        self.find.reset_matches();
        self.running = false;
        self.progress = None;
        self.failures.clear();
        self.message = None;
        self.cache = aimio_translate::TranslationCache::new();
        self.cache_file = None;
        self.page_locked = true;
        self.pending_open_edit = false;
        self.rich_editor.clear();
        self.layout = self.config.default_layout.into();
        self.translation_on = false;
        self.viewport.reset();
        self.units.clear();
        // 空文档没有要解析的内容:置 ready,否则「解析中…」常驻通知没有解析任务来关掉它。
        self.units_ready = true;
        self.block_ranges.clear();
        self.outline.clear();
        self.outline_titles.clear();
        self.outline_titles_dirty = true;
        // 大纲消费状态随文档释放(审计 27·17)。
        self.outline_target = None;
        self.outline_active = None;
        self.outline_reveal = false;
        self.outline_follow = None;
        self.outline_tops.clear();
        self.source_scroll_offset = 0.0;
        self.source_scroll_byte = None;
        self.pending_anchor = None;
        self.visible_blocks = None;
        self.pumped_window = None;
        self.translation_projection = None;
        self.translation_revision += 1;
        self.stream_drawn = 0;
        self.stream_units.clear();
        self.source_dirty_at = None;
    }

    pub(crate) fn document_name(&self) -> String {
        match &self.document {
            Document::Loaded { name }
            | Document::Loading { name }
            | Document::Viewer { name }
            | Document::Failed { name, .. } => name.clone(),
            Document::None => t!("common-no-document-name").to_string(),
        }
    }

    /// 记入最近打开并写回配置(「启动时打开」与「最近访问」共用这份数据)。
    pub(crate) fn remember_document(&mut self, path: &Path) {
        aimio_workspace::remember_document(&mut self.config, path);
        // 访问记录变了要失效宫格/列表缓存：键不含 recent，不清则「最近访问」排序
        // 在「打开文档 → 返回」后不更新（审计 28·2）。
        crate::gallery::data::invalidate_recent_cache(self);
        save_config(self);
    }

    /// 缓存作用域:免费源/模型作用域规则在 `aimio-workspace::document::cache_scope`。
    pub(crate) fn cache_scope(&self) -> String {
        let env_model = std::env::var(aimio_translate::ENV_MODEL)
            .ok()
            .filter(|value| !value.is_empty());
        aimio_workspace::cache_scope(&self.config, self.mock, env_model.as_deref())
    }

    /// 迁移前的旧作用域,只读回退(规则在 `aimio-workspace::document::legacy_cache_scopes`)。
    pub(crate) fn legacy_cache_scopes(&self) -> Vec<String> {
        aimio_workspace::legacy_cache_scopes(&self.config, self.mock)
    }

    /// 按当前翻译引擎 / 模型重设缓存作用域(启动、切文档、切换配置后调用)。
    pub(crate) fn apply_cache_scope(&mut self) {
        self.cache.set_scope(self.cache_scope());
        self.cache.set_fallback_scopes(self.legacy_cache_scopes());
    }

    /// 当前翻译引擎的缓存域（免费源 / 大模型）。
    pub(crate) fn translation_domain(&self) -> aimio_workspace::TranslationDomain {
        aimio_workspace::translation_domain(&self.config, self.mock)
    }

    /// 文档在当前工作区与引擎域下的译文缓存文件路径。
    pub(crate) fn translation_cache_file(&self, path: &Path) -> PathBuf {
        aimio_workspace::translation_cache_path(
            &cache_dir_for(path),
            path,
            &self.workspaces,
            self.translation_domain(),
        )
    }
}

/// 翻译确认对话框(导出覆盖 / 清缓存)的根层渲染。
pub(crate) fn render_translate_prompts(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if let Some(target) = app.export_overwrite.clone() {
        let name = target
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        if !ui.is_dialog_open("export-overwrite") {
            ui.open_dialog("export-overwrite");
        }
        let confirmed = ui
            .alert_dialog("export-overwrite", t!("commands-export-overwrite-title"))
            .description(t!("commands-export-overwrite-description", name = name).to_string())
            .cancel(t!("common-unsaved-cancel"))
            .confirm(t!("commands-export-confirm"))
            .confirmed();
        // 取消按钮:alert 的取消走 dismiss,必须在声明之后问(P-012)。
        if ui.dialog_dismissed("export-overwrite") {
            app.export_overwrite = None;
            return;
        }
        if confirmed {
            app.export_overwrite = None;
            app.export_now(target);
        }
        return;
    }
    if app.clear_cache_confirm {
        if !ui.is_dialog_open("clear-cache") {
            ui.open_dialog("clear-cache");
        }
        let confirmed = ui
            .alert_dialog("clear-cache", t!("commands-clear-cache-title"))
            .description(t!("commands-clear-cache-desc"))
            .cancel(t!("common-unsaved-cancel"))
            .confirm(t!("commands-clear-cache-confirm"))
            .danger()
            .confirmed();
        // 取消按钮同上:声明之后问。
        if ui.dialog_dismissed("clear-cache") {
            app.clear_cache_confirm = false;
            return;
        }
        if confirmed {
            app.clear_cache_confirm = false;
            app.clear_translation_cache();
        }
    }
}

#[cfg(test)]
#[path = "document_tests.rs"]
mod tests;
