//! 文档载入与切换：当前打开的是哪一篇、切换时重置什么、有未保存改动时怎么拦。
//!
//! 切换文档与关闭窗口共用同一个「保存 / 不保存 / 取消」对话框（[`crate::save::confirm_unsaved`]），
//! 只是确认后的落点不同：关闭 → 移除窗口；切换 → 载入另一篇。

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use aimio_config::TranslationEngine;
use aimio_i18n::{Locale, Text, fill, tr};
use aimio_translate::{FREE_FORMAT_VERSION, PROMPT_VERSION, TranslationCache};
use gpui_kit::gpui::{Context, Window};

use crate::app::App;
use crate::save::confirm_unsaved;

/// 译文缓存目录：配置目录下的 `cache/`；配置目录不可用时退回文档同目录（旧行为）。
pub(crate) fn cache_dir_for(document: &Path) -> PathBuf {
    aimio_config::cache_dir()
        .or_else(|| document.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 译文缓存文件数上限：唯一此前无治理的缓存类（thumbs 600 文件上限、
/// remote-images 30 天/200MB LRU），超限按 mtime 从最旧删。
const TRANSLATION_CACHE_MAX_FILES: usize = 500;

/// 缓存目录布局迁移（启动时跑一次，幂等；Q-076）：`cache/` 根只留四个分类
/// 子目录——散落的译文缓存 json（`<16位十六进制>.json`）搬进 `translation/`，
/// `models-dev.json` 搬进 `models/`。旧位置与新布局的读取路径不一致，不搬会被
/// 当作缓存丢失。迁移完顺带给 `translation/` 做数量上限治理。
pub(crate) fn migrate_cache_layout() {
    let Some(cache) = aimio_config::cache_dir() else {
        return;
    };
    // models-dev.json → models/（重命名失败按复制兜底没有必要：同盘 rename 只在
    // 目标占用时失败，此时下一次启动会再试）。
    let legacy_catalog = cache.join("models-dev.json");
    if legacy_catalog.is_file() {
        let _ = std::fs::create_dir_all(cache.join("models"));
        let _ = std::fs::rename(&legacy_catalog, cache.join("models").join("models-dev.json"));
    }
    let Ok(entries) = std::fs::read_dir(&cache) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_str().unwrap_or("");
        // 旧译文缓存文件名 = 16 位十六进制 + ".json"（共 21 字节，纯 ASCII）。
        // 先验 ASCII 再切片，避免多字节文件名切出字符边界 panic。
        if !name.is_ascii() || name.len() != 21 || !name.ends_with(".json") {
            continue;
        }
        if !name[..16].chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let target = cache.join("translation").join(name);
        let _ = std::fs::create_dir_all(cache.join("translation"));
        if target.exists() {
            // 新位置已存在（少见：迁移过又留下旧文件）——保留新位置，清掉旧文件。
            let _ = std::fs::remove_file(entry.path());
        } else {
            let _ = std::fs::rename(entry.path(), &target);
        }
    }
    prune_translation_cache(&cache);
}

/// 译文缓存数量治理：超上限按修改时间从最旧删（近期翻译过的留存）。
fn prune_translation_cache(cache: &Path) {
    let Ok(entries) = std::fs::read_dir(cache.join("translation")) else {
        return;
    };
    let mut files: Vec<(PathBuf, SystemTime)> = Vec::new();
    for entry in entries.flatten() {
        if entry.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("json"))
            && let Ok(modified) = entry.metadata().and_then(|m| m.modified())
        {
            files.push((entry.path(), modified));
        }
    }
    if files.len() <= TRANSLATION_CACHE_MAX_FILES {
        return;
    }
    files.sort_by_key(|(_, modified)| *modified);
    let excess = files.len() - TRANSLATION_CACHE_MAX_FILES;
    for (path, _) in files.into_iter().take(excess) {
        let _ = std::fs::remove_file(path);
    }
}

/// 移除工作区时连带清理它派生的全部缓存（Q-076）：先同步摘除工作区根（在途
/// worker 的落盘前归属校验立即生效，不等异步重扫），再逐文档删除译文缓存
/// （文档路径哈希键）与宫格快照（内容哈希键，顺带出队）。磁盘上的文档本身
/// （用户文件）不动；remote-images 按 URL 哈希存取、与工作区无键关联，由其
/// 自身 LRU 治理。尽力而为：扫描树里没有的文档清不到（移除前还没扫完），
/// 由治理上限兜底。
pub(crate) fn purge_workspace_cache(root: &Path, entries: &[crate::workspace::Entry]) {
    crate::thumb_shot::remove_root(root);
    let Some(cache) = aimio_config::cache_dir() else {
        return;
    };
    let mut docs = Vec::new();
    collect_documents(entries, &mut docs);
    for doc in docs {
        let _ = std::fs::remove_file(aimio_translate::cache_path(&cache, &doc));
        crate::thumb_shot::purge(&doc);
    }
}

/// 递归收集树里的全部文档路径（工作区移除清理用）。
fn collect_documents(entries: &[crate::workspace::Entry], out: &mut Vec<PathBuf>) {
    for entry in entries {
        if entry.kind == crate::workspace::Kind::File {
            out.push(entry.path.clone());
        } else {
            collect_documents(&entry.children, out);
        }
    }
}

/// 载入的文档。
pub(crate) enum Document {
    Loaded { name: String, text: String },
    Failed { name: String, error: String },
    None,
}

/// 同步读入文档；路径为空或读取失败都只是状态，不 panic。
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

/// 窗口标题：文档名 + 应用名；读取失败时加后缀。
pub(crate) fn window_title(document: &Document, locale: Locale) -> String {
    match document {
        Document::Loaded { name, .. } => format!("{name} — Aimio"),
        Document::Failed { name, .. } => {
            format!("{name} — Aimio{}", tr(locale, Text::TitleReadFailed))
        }
        Document::None => "Aimio".to_owned(),
    }
}

impl App {
    /// 切换到另一篇文档；与当前文档相同时什么都不做。
    ///
    /// 有未保存改动时先弹确认：取消 → 留在原文档（仍脏）；保存 / 不保存 → 继续切换。
    pub(crate) fn open_document(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.document_path.as_deref() == Some(path.as_path()) {
            // 同一篇文档在宫格视图下点击时，只切回文档视图。
            self.main_view = crate::panes::MainView::Document;
            cx.notify();
            return;
        }
        if !self.dirty {
            self.switch_to(path, window, cx);
            return;
        }
        let app = cx.weak_entity();
        confirm_unsaved(
            &app,
            window,
            cx,
            self.locale,
            self.document_name(),
            Rc::new(
                move |this: &mut App, window: &mut Window, cx: &mut Context<App>| {
                    this.switch_to(path.clone(), window, cx);
                },
            ),
        );
    }

    /// 真正切换：载入新文档并重置全部派生状态。
    fn switch_to(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.main_view = crate::panes::MainView::Document;
        // 上一篇的翻译任务可能还在跑：让它停下，并让它的结果失效——
        // 否则它会把译文写进新文档的缓存文件。
        self.session_generation += 1;
        self.cancel.cancel();
        self.cancel = aimio_translate::CancelToken::new();
        // 收尾的 `finish_translation` 认 session，切换后不会再替上一篇落盘：
        // 已译段落必须在换缓存之前自己存下来。
        let cache_error = self.save_cache();

        let document = load(Some(&path));
        let text = match &document {
            Document::Loaded { text, .. } => text.clone(),
            Document::Failed { .. } | Document::None => String::new(),
        };

        let (cache, cache_file) = aimio_translate::load_cache(&cache_dir_for(&path), &path);
        self.cache = cache;
        // 换缓存后按当前默认模型重建作用域：旧文档缓存文件里的键带自己的 scope，互不串扰。
        self.apply_cache_scope();
        self.cache_file = Some(cache_file);

        self.document = document;
        self.document_path = Some(path.clone());
        self.source = text.clone();
        self.saved_text = text.clone();
        self.dirty = false;
        self.running = false;
        self.progress = None;
        self.failures.clear();
        self.message = cache_error.map(|error| {
            fill(
                tr(self.locale, Text::CacheWriteFailed),
                &[("error", &error)],
            )
        });
        self.layout = self.config.default_layout.into();
        self.translation_on = false;
        self.pending_text = None;
        self.sync_task = None;
        self.units = Vec::new();
        self.outline = Vec::new();
        self.outline_open = false;
        self.outline_active = None;
        self.outline_watch = None;
        self.outline_list = crate::outline::OutlineList::default();
        self.block_ranges = Vec::new();
        self.visible_blocks = None;
        self.scroll_watch = None;

        // `set_value` 会清空撤销栈：换文档后 Ctrl+Z 不会撤回到上一篇的内容。
        self.editor_state
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.translation.list.reset(0);
        self.translation.rows.borrow_mut().clear();
        self.translation.streaming = None;
        self.translation.drawn = 0;
        self.preview_state
            .update(cx, |state, cx| state.set_text(&self.source, cx));

        self.reparse_units(cx);
        self.remember_document(&path, cx);
        self.reveal_document();
        cx.notify();
    }

    /// 清空到「未打开文档」：删除当前文档后回到空态（Q-052）。
    ///
    /// 与 [`Self::switch_to`] 的重置是同一组派生状态；这里没有新文档，
    /// 所以不再 `remember_document`，也不请求译文缓存。
    pub(crate) fn clear_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.main_view = crate::panes::MainView::Document;
        self.session_generation += 1;
        self.cancel.cancel();
        self.cancel = aimio_translate::CancelToken::new();
        self.document = Document::None;
        self.document_path = None;
        self.source.clear();
        self.saved_text.clear();
        self.dirty = false;
        self.running = false;
        self.progress = None;
        self.failures.clear();
        self.message = None;
        self.cache = TranslationCache::new();
        self.cache_file = None;
        self.layout = self.config.default_layout.into();
        self.translation_on = false;
        self.pending_text = None;
        self.sync_task = None;
        self.units.clear();
        // 空文档没有要解析的内容：置 ready，否则「解析中…」常驻通知没有解析任务来关掉它。
        self.units_ready = true;
        self.block_ranges.clear();
        self.outline.clear();
        self.outline_open = false;
        self.outline_active = None;
        self.outline_watch = None;
        self.outline_list = crate::outline::OutlineList::default();
        self.visible_blocks = None;
        self.scroll_watch = None;
        self.editor_state
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.translation.list.reset(0);
        self.translation.rows.borrow_mut().clear();
        self.translation.streaming = None;
        self.translation.drawn = 0;
        self.preview_state
            .update(cx, |state, cx| state.set_text("", cx));
        cx.notify();
    }

    /// 缓存作用域：免费源 `free/{id}/fmt-v{N}`；模型 `{provider_id}/{model_id}/prompt-v{N}`。
    ///
    /// 带上实例 ID，同预设的两个账号即使模型同名也互不命中；mock provider 用独立作用域，
    /// 演示产物不污染真实模型的缓存。免费源与模型各自独立，切回旧引擎仍命中旧译文。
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

    /// 迁移前的旧作用域，只读回退（新译文仍写当前作用域）：
    /// - 免费源：`free/{id}/fmt-v{N}`；
    /// - 模型：`{provider}/{model}/prompt-v{N}` 与 v1 的 `{model}/prompt-v{N}`。
    ///
    /// 选免费源时不回退旧模型缓存——不能拿模型译文冒充免费源译文。
    pub(crate) fn legacy_cache_scopes(&self) -> Vec<String> {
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

    /// 按当前翻译引擎 / 模型重设缓存作用域（启动、切文档、切换配置后调用）。
    pub(crate) fn apply_cache_scope(&mut self) {
        self.cache.set_scope(self.cache_scope());
        self.cache.set_fallback_scopes(self.legacy_cache_scopes());
        self.outline_list.invalidate();
    }

    pub(crate) fn document_name(&self) -> String {
        match &self.document {
            Document::Loaded { name, .. } | Document::Failed { name, .. } => name.clone(),
            Document::None => tr(self.locale, Text::NoDocumentName).to_owned(),
        }
    }

    /// 窗口标题：文档名 + 应用名；有未保存改动时加 `*` 前缀；设置页只显示「设置」。
    pub(crate) fn window_title(&self) -> String {
        if self.main_view == crate::panes::MainView::Settings {
            return format!("{} — Aimio", tr(self.locale, Text::Settings));
        }
        let title = window_title(&self.document, self.locale);
        if self.dirty {
            format!("*{title}")
        } else {
            title
        }
    }

    /// 记入最近打开并写回配置（「启动时打开」与「最近访问」共用这份数据）。
    pub(crate) fn remember_document(&mut self, path: &Path, cx: &mut Context<Self>) {
        let opened_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0);
        self.config
            .remember_document(&path.display().to_string(), opened_at);
        self.save_config(cx);
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_model_override_changes_cache_scope() {
        let with_cfg = model_cache_scope(Some(("deepseek", "deepseek-flash")), Some("custom-m"));
        assert!(with_cfg.contains("custom-m"), "{with_cfg}");
        let env_only = model_cache_scope(None, Some("custom-m"));
        assert!(env_only.contains("custom-m"), "{env_only}");
    }

    /// Q-076 移除清理的核心闭环：工作区下每份文档的译文缓存（路径哈希键）与
    /// 宫格快照（内容哈希键，亮暗两键）都被删，隔壁工作区的缓存毫发无损。
    /// `APPDATA` 指向临时目录——`aimio_config::cache_dir()` 每次现读环境变量。
    #[test]
    fn purge_workspace_removes_translation_and_snapshot_caches() {
        let base = std::env::temp_dir().join(format!("aimio-purge-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let appdata = base.join("AppData").join("Roaming");
        // SAFETY: 测试进程刚启动、其余测试不并发读 APPDATA；cache_dir() 每次现读，
        // 不改这里就无法把缓存指到临时目录。
        unsafe { std::env::set_var("APPDATA", &appdata) };

        let ws_a = base.join("ws-a");
        let ws_b = base.join("ws-b");
        std::fs::create_dir_all(&ws_a).unwrap();
        std::fs::create_dir_all(&ws_b).unwrap();
        let doc_a = ws_a.join("note.md");
        std::fs::write(&doc_a, "# alpha").unwrap();
        let doc_b = ws_b.join("other.md");
        std::fs::write(&doc_b, "# beta").unwrap();

        let fnv = |data: &[u8]| -> String {
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for &b in data {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
            format!("{hash:016x}")
        };

        let cache = aimio_config::cache_dir().unwrap();
        let thumbs = cache.join("thumbs");
        std::fs::create_dir_all(&thumbs).unwrap();
        // 工作区 A：亮暗两键 + 译文缓存；工作区 B（对照组）：同构一套。
        let files = [
            (thumbs.join(format!("{}-v3-l.jpg", fnv(b"# alpha"))), b"a-l".to_vec()),
            (thumbs.join(format!("{}-v3-d.jpg", fnv(b"# alpha"))), b"a-d".to_vec()),
            (
                aimio_translate::cache_path(&cache, &doc_a),
                br#"{"version":1,"entries":{}}"#.to_vec(),
            ),
            (thumbs.join(format!("{}-v3-l.jpg", fnv(b"# beta"))), b"b-l".to_vec()),
            (thumbs.join(format!("{}-v3-d.jpg", fnv(b"# beta"))), b"b-d".to_vec()),
            (
                aimio_translate::cache_path(&cache, &doc_b),
                br#"{"version":1,"entries":{}}"#.to_vec(),
            ),
        ];
        for (path, bytes) in &files {
            aimio_config::write_atomic(path, bytes).unwrap();
        }

        let entries_a = vec![crate::workspace::Entry {
            path: doc_a.clone(),
            name: "note.md".into(),
            kind: crate::workspace::Kind::File,
            children: Vec::new(),
        }];
        purge_workspace_cache(&ws_a, &entries_a);

        for (path, _) in files.iter().take(3) {
            assert!(!path.exists(), "workspace A cache should be removed: {path:?}");
        }
        for (path, _) in files.iter().skip(3) {
            assert!(path.exists(), "workspace B cache must survive: {path:?}");
        }
        // 快照 purge 顺带出队：再次入队同一路径会重新入队（queued 已清）。
        std::fs::remove_dir_all(&base).ok();
    }
}
