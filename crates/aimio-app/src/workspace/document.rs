//! 文档载入与切换:当前打开的是哪一篇、切换时重置什么、有未保存改动时怎么拦。
//!
//! 切换文档与关闭窗口共用同一个「保存 / 不保存 / 取消」对话框
//! ([`crate::files::save::confirm_unsaved`]),只是确认后的落点不同:
//! 关闭 → 关闭窗口;切换 → 载入另一篇。
//!
//! 与原 Aimio 的差异只有一处:窗口标题的应用名(Aimio → Aimio-MD)。

use aimio_i18n::t;
use std::path::{Path, PathBuf};

use aimio_translate::{FREE_FORMAT_VERSION, PROMPT_VERSION};

use crate::app::App;
use crate::settings::config_store::save_config;

/// 应用显示名(窗口标题、任务栏;与配置目录同名)。
pub(crate) const APP_NAME: &str = "Aimio-MD";

/// 未保存确认后的落点:切换到另一篇,或关闭窗口(app.rs 的 `unsaved` 字段类型)。
#[derive(Debug)]
pub(crate) enum UnsavedProceed {
    Switch(PathBuf),
    CloseWindow,
}

/// 译文缓存目录:配置目录下的 `cache/`;配置目录不可用时退回文档同目录(旧行为)。
pub(crate) fn cache_dir_for(document: &Path) -> PathBuf {
    aimio_config::cache_dir()
        .or_else(|| document.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 载入的文档。
pub(crate) enum Document {
    Loaded { name: String, text: String },
    Failed { name: String, error: String },
    None,
}

/// 同步读入文档;路径为空或读取失败都只是状态,不 panic。
pub(crate) fn load(path: Option<&Path>) -> Document {
    let Some(path) = path else {
        return Document::None;
    };
    let name = path.display().to_string();
    match std::fs::read_to_string(path) {
        Ok(text) => Document::Loaded { name, text },
        Err(error) => Document::Failed {
            name,
            error: error.to_string(),
        },
    }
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
        Document::Loaded { name, .. } => format!("{} — {APP_NAME}", label(name)),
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
            crate::shell::dialogs::FileRequest::OpenMarkdown,
        );
    }

    /// 切换到另一篇文档;与当前文档相同时什么都不做。
    ///
    /// 有未保存改动时先挂起确认(对话框在下一帧由 `save::render_unsaved` 声明):
    /// 取消 → 留在原文档(仍脏);保存 / 不保存 → 继续切换。
    pub(crate) fn open_document(&mut self, path: PathBuf) {
        self.enter_library_content();
        // 相同路径短路只对已加载的文档生效（审计 18·11）：读取失败的文档（临时占用、
        // 网络盘瞬断）再次点击要能重载，而不是永远卡在失败页。
        if self.document_path.as_deref() == Some(path.as_path())
            && matches!(self.document, Document::Loaded { .. })
        {
            self.main_view = crate::app::MainView::Document;
            return;
        }
        if !self.dirty {
            self.switch_to(path);
            return;
        }
        self.unsaved = Some(UnsavedProceed::Switch(path));
    }

    /// 真正切换:载入新文档并重置全部派生状态。
    pub(crate) fn switch_to(&mut self, path: PathBuf) {
        // 上一篇的翻译任务可能还在跑:让它停下,并让它的结果失效——
        // 否则它会把译文写进新文档的缓存文件。
        self.cancel.cancel();
        self.cancel = aimio_translate::CancelToken::new();
        self.translate_rx = None;
        // 选区翻译的在途结果同属上一篇:留着会把译文按旧偏移插进新文档正文。
        self.selection_rx = None;
        // 远程图片的会话缓存(解码位图)同属上一篇:切文档即释放,内存不随浏览单调增长
        // (审计 13·22);磁盘缓存还在,重新打开同一文档不费网络。
        self.remote_images.clear();
        self.lightbox.close();
        // 收尾的 `finish_translation` 认 session,切换后不会再替上一篇落盘:
        // 已译段落必须在换缓存之前自己存下来。
        let cache_error = self.save_cache();

        let document = load(Some(&path));
        let text = match &document {
            Document::Loaded { text, .. } => text.clone(),
            Document::Failed { .. } | Document::None => String::new(),
        };

        let (cache, cache_file) = aimio_translate::load_cache(&cache_dir_for(&path), &path);
        self.cache = cache;
        // 换缓存后按当前默认模型重建作用域:旧文档缓存文件里的键带自己的 scope,互不串扰。
        self.apply_cache_scope();
        self.cache_file = Some(cache_file);

        self.document = document;
        self.document_path = Some(path.clone());
        // 外部修改检测基线（审计 18·3）：载入成功时记下磁盘 mtime，保存前比对——
        // 外部编辑器在同一文件上的改动不再被 Ctrl+S 无警告覆盖。
        self.loaded_mtime = std::fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .ok();
        // 图片相对路径基准 = 文档所在目录(预览的本地图片解析)。
        self.image_base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        self.source = text.clone();
        // 状态栏字数/行数随内容变更点更新(状态栏每帧只读缓存)。
        self.source_counts = crate::workspace::status_bar::counts(&self.source);
        self.editor = text.clone();
        self.saved_text = text;
        self.dirty = false;
        self.source_editor.reset(&self.editor);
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
        // 旧文档的译文行不能留到新文档(译文列表按行渲染)。
        self.translation_rows.clear();
        self.translation_scroll = 0.;
        self.preview_scroll = 0.;
        self.preview_scroll_reset = true;
        self.jump_row = None;
        self.scroll_jump = None;
        self.reading_scroll_response = None;
        self.scroll_sync_anchor = crate::workspace::scroll_sync::ScrollSyncAnchor::default();
        self.stream_drawn = 0;
        self.source_dirty_at = None;
        self.message = cache_error
            .map(|error| t!("cmd-cache-write-failed", error = error.to_string()).to_string());
        self.page_locked = true;
        self.rich_editor.clear();
        self.layout = self.config.default_layout.into();
        self.translation_on = false;
        self.enter_library_content();
        self.main_view = crate::app::MainView::Document;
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
        self.outline_tops.clear();
        self.units_ready = false;
        self.units_generation += 1;
        self.reparse_units();

        // 侧栏:切到文档所在工作区、高亮该文件并展开父链(文件树 reveal)。
        self.sidebar_selected = Some(path.clone());
        if let Some(root) = self
            .workspaces
            .iter()
            .filter(|root| path.starts_with(root))
            .max_by_key(|root| root.components().count())
            .cloned()
        {
            self.active_workspace = Some(root.clone());
            let mut ancestor = path.parent();
            while let Some(dir) = ancestor {
                self.expanded.insert(dir.to_path_buf());
                if dir == root {
                    break;
                }
                ancestor = dir.parent();
            }
        }
        self.remember_document(&path);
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
        self.cancel.cancel();
        self.cancel = aimio_translate::CancelToken::new();
        self.translate_rx = None;
        // 与 `switch_to` 同款:选区翻译的在途结果不能再落地(没有文档可插)。
        self.selection_rx = None;
        // 远程图片会话缓存随文档释放(审计 13·22)。
        self.remote_images.clear();
        self.lightbox.close();
        self.document = Document::None;
        self.document_path = None;
        self.source.clear();
        self.source_counts = (0, 0);
        self.editor.clear();
        self.saved_text.clear();
        self.dirty = false;
        self.source_editor.reset("");
        self.find.reset_matches();
        self.running = false;
        self.progress = None;
        self.failures.clear();
        self.message = None;
        self.cache = aimio_translate::TranslationCache::new();
        self.cache_file = None;
        self.page_locked = true;
        self.rich_editor.clear();
        self.layout = self.config.default_layout.into();
        self.translation_on = false;
        self.preview_scroll = 0.;
        self.translation_scroll = 0.;
        self.preview_scroll_reset = true;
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
        self.outline_tops.clear();
        self.visible_blocks = None;
        self.pumped_window = None;
        self.translation_rows.clear();
        self.stream_drawn = 0;
        self.stream_units.clear();
        self.source_dirty_at = None;
    }

    pub(crate) fn document_name(&self) -> String {
        match &self.document {
            Document::Loaded { name, .. } | Document::Failed { name, .. } => name.clone(),
            Document::None => t!("common-no-document-name").to_string(),
        }
    }

    /// 记入最近打开并写回配置(「启动时打开」与「最近访问」共用这份数据)。
    pub(crate) fn remember_document(&mut self, path: &Path) {
        let opened_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0);
        self.config
            .remember_document(&path.display().to_string(), opened_at);
        save_config(self);
    }

    /// 缓存作用域:免费源 `free/{id}/fmt-v{N}`;模型 `{provider_id}/{model_id}/prompt-v{N}`。
    ///
    /// 带上实例 ID,同预设的两个账号即使模型同名也互不命中;mock provider 用独立作用域,
    /// 演示产物不污染真实模型的缓存。免费源与模型各自独立,切回旧引擎仍命中旧译文。
    pub(crate) fn cache_scope(&self) -> String {
        if self.mock {
            return format!("mock/prompt-v{PROMPT_VERSION}");
        }
        if let Some(source) = self.free_source() {
            return format!(
                "translation/free/{}/fmt-v{FREE_FORMAT_VERSION}",
                source.id()
            );
        }
        let selection = self
            .config
            .translation_selection()
            .map(|(provider, model)| (provider.id.as_str(), model.id.as_str()));
        let env_model = std::env::var(aimio_translate::ENV_MODEL)
            .ok()
            .filter(|value| !value.is_empty());
        model_cache_scope(selection, env_model.as_deref())
    }

    /// 当前选择的免费源(配置;M5 设置页可改)。
    fn free_source(&self) -> Option<aimio_translate::FreeSource> {
        use aimio_config::TranslationEngine;
        if self.config.features.translation.engine != TranslationEngine::Free {
            return None;
        }
        self.config
            .features
            .translation
            .free_source
            .as_deref()
            .and_then(aimio_translate::FreeSource::from_id)
    }

    /// 迁移前的旧作用域,只读回退(新译文仍写当前作用域):
    /// - 免费源:`free/{id}/fmt-v{N}`;
    /// - 模型:`{provider}/{model}/prompt-v{N}` 与 v1 的 `{model}/prompt-v{N}`。
    ///
    /// 选免费源时不回退旧模型缓存——不能拿模型译文冒充免费源译文。
    pub(crate) fn legacy_cache_scopes(&self) -> Vec<String> {
        use aimio_config::TranslationEngine;
        if self.mock {
            return Vec::new();
        }
        let mut scopes = Vec::new();
        if self.config.features.translation.engine == TranslationEngine::Free {
            if let Some(source) = self.free_source() {
                scopes.push(format!("free/{}/fmt-v{FREE_FORMAT_VERSION}", source.id()));
            }
            return scopes;
        }
        if let Some((provider, model)) = self.config.translation_selection() {
            scopes.push(format!(
                "{}/{}/prompt-v{PROMPT_VERSION}",
                provider.id, model.id
            ));
        }
        if let Some(legacy) = self.config.features.translation.legacy_scope_model.as_ref()
            && self.config.features.translation.model.as_ref() == Some(legacy)
        {
            scopes.push(format!("{}/prompt-v{PROMPT_VERSION}", legacy.model_id));
        }
        scopes
    }

    /// 按当前翻译引擎 / 模型重设缓存作用域(启动、切文档、切换配置后调用)。
    pub(crate) fn apply_cache_scope(&mut self) {
        self.cache.set_scope(self.cache_scope());
        self.cache.set_fallback_scopes(self.legacy_cache_scopes());
    }
}

/// 模型作用域:env 模型覆盖时进 `env/` 段(与配置模型隔离;原版口径)。
fn model_cache_scope(selection: Option<(&str, &str)>, env_model: Option<&str>) -> String {
    let env_model = env_model.filter(|model| !model.is_empty());
    match (selection, env_model) {
        (Some((provider_id, _)), Some(model_id)) => {
            format!("translation/{provider_id}/{model_id}/prompt-v{PROMPT_VERSION}")
        }
        (None, Some(model_id)) => format!("translation/env/{model_id}/prompt-v{PROMPT_VERSION}"),
        (Some((provider_id, model_id)), None) => {
            format!("translation/{provider_id}/{model_id}/prompt-v{PROMPT_VERSION}")
        }
        (None, None) => format!("translation/unconfigured/prompt-v{PROMPT_VERSION}"),
    }
}

/// 未保存确认的三选对话框(保存 / 不保存 / 取消;与原版同语义,通用 dialog 自绘三按钮)。
///
/// 确认后按 `unsaved` 落点走:切换 → 载入另一篇;关闭 → 放行关窗。
/// Esc / 点遮罩 = 取消:清掉挂起动作,留在原文档(仍脏)。
pub(crate) fn render_unsaved(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.unsaved.is_none() {
        return;
    }
    if !ui.is_dialog_open("unsaved") {
        ui.open_dialog("unsaved");
    }
    let name = app.document_name();
    let mut proceed: Option<UnsavedProceed> = app.unsaved.take();
    ui.dialog("unsaved")
        .title(t!("common-unsaved-title"))
        .children(|ui| {
            ui.text(t!("common-unsaved-description", name = name).to_string())
                .muted();
            ui.row().justify_end().gap(8).children(|ui| {
                if ui.button(t!("common-unsaved-cancel")).ghost().clicked() {
                    ui.close_dialog("unsaved");
                    proceed = None;
                }
                if ui.button(t!("common-unsaved-discard")).danger().clicked() {
                    ui.close_dialog("unsaved");
                }
                if ui.button(t!("menu-save")).primary().clicked() && app.save() {
                    ui.close_dialog("unsaved");
                }
            });
        });
    // Esc / 点遮罩:取消,挂起动作不执行(必须在 dialog 声明之后问)。
    if ui.dialog_dismissed("unsaved") {
        app.unsaved = None;
        return;
    }
    // 「不保存」与「保存成功」两条路径继续落点;「取消」或保存失败留在原文档。
    if ui.is_dialog_open("unsaved") {
        app.unsaved = proceed;
        return;
    }
    match proceed {
        Some(UnsavedProceed::Switch(path)) => app.switch_to(path),
        Some(UnsavedProceed::CloseWindow) => {
            // 放行关窗:先清脏标记(基线对齐编辑器值),`close_requested` 直接放行。
            app.dirty = false;
            app.saved_text = app.editor.clone();
            ui.request_close();
        }
        None => {}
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
mod scope_tests {
    use super::*;

    #[test]
    fn env_model_override_changes_cache_scope() {
        let with_cfg = model_cache_scope(Some(("deepseek", "deepseek-flash")), Some("custom-m"));
        assert!(with_cfg.contains("custom-m"), "{with_cfg}");
        let env_only = model_cache_scope(None, Some("custom-m"));
        assert!(env_only.contains("custom-m"), "{env_only}");
    }

    #[test]
    fn unconfigured_scope_is_isolated() {
        let scope = model_cache_scope(None, None);
        assert!(scope.contains("unconfigured"), "{scope}");
    }

    #[test]
    fn external_open_hides_sidebar_but_in_app_open_keeps_it() {
        let dir = std::env::temp_dir().join(format!(
            "aimio-external-open-{}-{}",
            std::process::id(),
            "q155"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("first.md");
        let second = dir.join("second.md");
        std::fs::write(&first, "# first\n").unwrap();
        std::fs::write(&second, "# second\n").unwrap();

        let mut app = crate::boot::offscreen("empty", None, None, false);
        app.config.opened_file_hides_sidebar = true;
        app.sidebar_open = true;
        app.open_external_file(first.clone());
        assert!(!app.sidebar_open, "external document collapses the sidebar");
        assert_eq!(app.document_path.as_deref(), Some(first.as_path()));
        assert!(
            app.workspaces.is_empty(),
            "external document must not join the library"
        );
        assert!(app.config.workspaces.is_empty());
        assert_eq!(
            app.config.recent.first().map(|item| item.path.clone()),
            Some(first.display().to_string())
        );

        app.sidebar_open = true;
        app.open_document(second.clone());
        assert!(
            app.sidebar_open,
            "in-app open must not collapse the sidebar"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
