//! 保存:把编辑器内容写回原文件、判定未保存改动、关闭前确认。
//!
//! 保存是所有者显式动作,也是唯一会写原文的路径——翻译与导出只产出派生文件
//! (见 roadmap §4 决策日志;与原 Aimio 口径一致)。

use std::path::{Path, PathBuf};

use aimio_i18n::{Text, fill, tr};

use crate::app::App;
use crate::workspace::document::Document;

/// 把 `text` 写到 `path`。保存原文与导出译文共用。
///
/// 走 `aimio_config::write_atomic`(同目录唯一临时文件 → fsync → 改名覆盖):
/// 保存是唯一写原文的路径,不能先截断再写,也不能多窗口共用固定临时名。
pub(crate) fn write_document(path: &Path, text: &str) -> std::io::Result<()> {
    aimio_config::write_atomic(path, text.as_bytes())
}

impl App {
    /// 「另存为」的系统保存对话框(结果在顶栏 `collect_dialogs` 收割)。
    pub(crate) fn prompt_save_as(&mut self, ui: &mut cpui::Ui<'_>) {
        let Some(path) = self.document_path.clone() else {
            return;
        };
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("untitled.md")
            .to_owned();
        ui.show_file_dialog(
            "save-as",
            cpui::FileDialog::save_file()
                .filter("Markdown", &["md", "markdown"])
                .file_name(name),
        );
    }

    /// 保存目标:只有成功读入的文档才有——读取失败时保存等于用空内容覆盖原文件。
    pub(crate) fn save_target(&self) -> Option<PathBuf> {
        match (&self.document, &self.document_path) {
            (Document::Loaded { .. }, Some(path)) => Some(path.clone()),
            _ => None,
        }
    }

    /// 保存:把编辑器当前内容写回原文件,成功返回 `true`。
    pub(crate) fn save(&mut self) -> bool {
        let Some(path) = self.save_target() else {
            return false;
        };
        // 编辑器值即当前值(cpui textarea 直接绑定;M2 落位防抖镜像时保持同一口径)。
        let text = self.editor.clone();
        let locale = self.locale;
        match write_document(&path, &text) {
            Ok(()) => {
                self.saved_text = text;
                self.dirty = false;
                self.message = Some(tr(locale, Text::Saved).to_owned());
                true
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::SaveFailed),
                    &[("error", &error.to_string())],
                ));
                false
            }
        }
    }

    /// 另存为:写新文件并把它作为当前文档(原版 `save_as` 口径)。
    ///
    /// 内容取编辑器当前值;扩展名不是 markdown 时补 `.md`。
    pub(crate) fn save_as(&mut self, path: PathBuf) {
        let mut path = path;
        let markdown = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown")
            });
        if !markdown {
            path.set_extension("md");
        }
        let text = self.editor.clone();
        let locale = self.locale;
        match write_document(&path, &text) {
            Ok(()) => {
                self.document = Document::Loaded {
                    name: path.display().to_string(),
                    text: text.clone(),
                };
                self.document_path = Some(path.clone());
                self.saved_text = text;
                self.dirty = false;
                // 新文档的路径派生状态：缓存、图片基准、最近访问都要跟着走，
                // 否则后续译文会写进旧文档的缓存。
                self.cache_file = Some(aimio_translate::cache_path(
                    &crate::workspace::document::cache_dir_for(&path),
                    &path,
                ));
                self.image_base = path.parent().map(Path::to_path_buf).unwrap_or_default();
                if let Some(cache_file) = &self.cache_file {
                    let _ = self.cache.save(cache_file);
                }
                self.sidebar_selected = Some(path.clone());
                self.reparse_units();
                self.remember_document(&path);
                self.message = Some(tr(locale, Text::Saved).to_owned());
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::SaveFailed),
                    &[("error", &error.to_string())],
                ));
            }
        }
    }
}

/// 关窗拦截:`close_requested` 回调。
///
/// 有未保存改动时挂起三选确认(`render_unsaved` 声明)并返回 `false` 拦下;
/// 不脏则直接放行(翻译不写原文,通常不脏;译文缓存落盘随 M3 补)。
pub(crate) fn handle_close_request(app: &mut App) -> bool {
    if app.dirty {
        // 点窗控 X 就是关窗：若已有切换文档的确认框，把落点改成关窗，
        // 复用同一个保存 / 不保存 / 取消三选，而不是让 X 静默失效。
        app.unsaved = Some(crate::app::UnsavedProceed::CloseWindow);
        return false;
    }
    // 关窗前最后一次落盘:译文缓存(已译段只在内存里,不落盘就随窗口没了)
    // 与防抖中的配置(侧栏宽 / 设置页编辑)。
    let _ = app.save_cache();
    crate::settings::config_store::save_config(app);
    true
}
