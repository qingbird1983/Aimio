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
}
