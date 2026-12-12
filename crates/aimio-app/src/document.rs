//! 文档载入与切换:当前打开的是哪一篇、切换时重置什么、有未保存改动时怎么拦。
//!
//! 切换文档与关闭窗口共用同一个「保存 / 不保存 / 取消」对话框
//! ([`crate::save::confirm_unsaved`]),只是确认后的落点不同:
//! 关闭 → 关闭窗口;切换 → 载入另一篇。
//!
//! 与原 Aimio 的差异只有一处:窗口标题的应用名(Aimio → Aimio-MD)。
//! 翻译字段(units / cache / 代次)随 M3 落位,迁移时保持原版口径。

use std::path::{Path, PathBuf};

use aimio_config::Language as UiLanguage;
use aimio_i18n::{Locale, Text, fill, tr};

use crate::app::App;
use crate::app::UnsavedProceed;

/// 应用显示名(窗口标题、任务栏;与配置目录同名)。
pub(crate) const APP_NAME: &str = "Aimio-MD";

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
pub(crate) fn window_title(document: &Document, locale: Locale, dirty: bool) -> String {
    let title = match document {
        Document::Loaded { name, .. } => format!("{name} — {APP_NAME}"),
        Document::Failed { name, .. } => {
            format!("{name} — {APP_NAME}{}", tr(locale, Text::TitleReadFailed))
        }
        Document::None => APP_NAME.to_owned(),
    };
    if dirty { format!("*{title}") } else { title }
}

/// 配置里的语言 → 界面文案语言。
pub(crate) fn ui_locale(language: UiLanguage) -> Locale {
    match language {
        UiLanguage::ZhCn => Locale::ZhCn,
        UiLanguage::EnUs => Locale::EnUs,
    }
}

/// 配置读取失败的原因;文案按界面语言生成,所以这里只存结构化信息。
#[derive(Clone)]
pub(crate) enum ConfigFailure {
    DirUnavailable,
    Read(String),
}

impl App {
    /// 切换到另一篇文档;与当前文档相同时什么都不做。
    ///
    /// 有未保存改动时先挂起确认(对话框在下一帧由 `save::render_unsaved` 声明):
    /// 取消 → 留在原文档(仍脏);保存 / 不保存 → 继续切换。
    pub(crate) fn open_document(&mut self, path: PathBuf) {
        if self.document_path.as_deref() == Some(path.as_path()) {
            return;
        }
        if !self.dirty {
            self.switch_to(path);
            return;
        }
        self.unsaved = Some(UnsavedProceed::Switch(path));
    }

    /// 真正切换:载入新文档并重置全部派生状态(M1 口径;翻译/解析字段随 M3 扩)。
    pub(crate) fn switch_to(&mut self, path: PathBuf) {
        let document = load(Some(&path));
        let text = match &document {
            Document::Loaded { text, .. } => text.clone(),
            Document::Failed { .. } | Document::None => String::new(),
        };
        self.document = document;
        self.document_path = Some(path.clone());
        self.editor = text.clone();
        self.saved_text = text;
        self.dirty = false;
        self.message = None;
        self.layout = self.config.default_layout.into();
        // 打开文档时收起侧栏(配置开关;原版 opened_file_hides_sidebar 口径)。
        if self.config.opened_file_hides_sidebar {
            self.sidebar_open = false;
        }
        self.remember_document(&path);
    }

    /// 清空到「未打开文档」:删除当前文档后回到空态。
    pub(crate) fn clear_document(&mut self) {
        self.document = Document::None;
        self.document_path = None;
        self.editor.clear();
        self.saved_text.clear();
        self.dirty = false;
        self.message = None;
        self.layout = self.config.default_layout.into();
    }

    pub(crate) fn document_name(&self) -> String {
        match &self.document {
            Document::Loaded { name, .. } | Document::Failed { name, .. } => name.clone(),
            Document::None => tr(self.locale, Text::NoDocumentName).to_owned(),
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
        crate::config_store::save_config(self);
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
    if ui.dialog_dismissed("unsaved") {
        app.unsaved = None;
        return;
    }
    if !ui.is_dialog_open("unsaved") {
        ui.open_dialog("unsaved");
    }
    let locale = app.locale;
    let name = app.document_name();
    let mut proceed: Option<UnsavedProceed> = app.unsaved.take();
    ui.dialog("unsaved")
        .title(tr(locale, Text::UnsavedTitle))
        .children(|ui| {
            ui.text(fill(
                tr(locale, Text::UnsavedDescription),
                &[("name", &name)],
            ))
            .muted();
            ui.row().justify_end().gap(8).children(|ui| {
                if ui.button(tr(locale, Text::UnsavedCancel)).ghost().clicked() {
                    ui.close_dialog("unsaved");
                    proceed = None;
                }
                if ui
                    .button(tr(locale, Text::UnsavedDiscard))
                    .danger()
                    .clicked()
                {
                    ui.close_dialog("unsaved");
                }
                if ui.button(tr(locale, Text::Save)).primary().clicked() && app.save() {
                    ui.close_dialog("unsaved");
                }
            });
        });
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
