//! 译文导出与译文缓存清除:覆盖确认弹窗、落盘与用户缓存目录清理。

use std::path::{Path, PathBuf};

use aimio_i18n::{Text, fill, tr};
use aimio_translate::{TranslationCache, export_path, export_translation};

use crate::app::App;

impl App {
    /// 「导出到…」的系统保存对话框(结果在顶栏 `collect_dialogs` 收割)。
    pub(crate) fn prompt_export_to(&mut self, ui: &mut cpui::Ui<'_>) {
        let Some(path) = self.document_path.clone() else {
            return;
        };
        if !self.units_ready {
            self.message = Some(tr(self.locale, Text::Parsing).to_owned());
            return;
        }
        let target = export_path(&path);
        let suggested = target
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("translation.zh.md")
            .to_owned();
        ui.show_file_dialog(
            "export-to",
            cpui::FileDialog::save_file()
                .filter("Markdown", &["md", "markdown"])
                .file_name(suggested),
        );
    }

    /// 导出 `<文档>.zh.md`:目标已存在且不是本次会话刚导出的同一文件时先确认。
    pub(crate) fn export(&mut self) {
        let Some(document_path) = self.document_path.clone() else {
            return;
        };
        if !self.units_ready {
            self.message = Some(tr(self.locale, Text::Parsing).to_owned());
            return;
        }
        let target = export_path(&document_path);
        if target.exists() && !self.export_is_expected(&target) {
            self.export_overwrite = Some(target);
            return;
        }
        self.export_now(target);
    }

    /// 目标是不是本次会话刚导出、且之后没被外部改过的文件(是则不重复确认)。
    fn export_is_expected(&self, target: &Path) -> bool {
        let Some((path, stamp)) = &self.last_export else {
            return false;
        };
        path == target
            && std::fs::metadata(target)
                .and_then(|meta| meta.modified())
                .ok()
                .as_ref()
                == Some(stamp)
    }

    /// 删除用户数据目录里的全部译文缓存,并清空内存缓存(当前视图回到未翻译)。
    pub(crate) fn clear_translation_cache(&mut self) {
        let locale = self.locale;
        let result = match aimio_config::cache_dir() {
            Some(dir) if dir.exists() => clear_cache_directory(&dir),
            Some(_) => Ok(()),
            None => match &self.document_path {
                Some(document) => std::fs::remove_file(aimio_translate::legacy_cache_path(
                    document,
                ))
                .or_else(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(error)
                    }
                }),
                None => Ok(()),
            },
        };
        match result {
            Ok(()) => {
                self.cache = TranslationCache::default();
                self.cache.set_scope(self.cache_scope());
                self.failures.clear();
                // 当前视图回到未译:行数据也要按空缓存重建,否则旧译文还留在阅读区。
                self.rebuild_translation_rows();
                self.message = Some(tr(locale, Text::ClearCacheDone).to_owned());
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::ClearCacheFailed),
                    &[("error", &error.to_string())],
                ));
            }
        }
    }

    /// 真正写译文(默认导出与「导出到」共用)。
    pub(crate) fn export_now(&mut self, target: PathBuf) {
        let text = export_translation(&self.source, &self.units, &self.cache, self.locale);
        let locale = self.locale;
        self.message = Some(match crate::save::write_document(&target, &text) {
            Ok(()) => {
                self.last_export = std::fs::metadata(&target)
                    .and_then(|meta| meta.modified())
                    .ok()
                    .map(|stamp| (target.clone(), stamp));
                fill(
                    tr(locale, Text::Exported),
                    &[("path", &target.display().to_string())],
                )
            }
            Err(error) => fill(
                tr(locale, Text::ExportFailed),
                &[("error", &error.to_string())],
            ),
        });
    }
}

/// 删除缓存目录里的译文 `.json` 文件(保留目录本身与 models.dev 模型目录缓存)。
fn clear_cache_directory(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.file_name() == Some(std::ffi::OsStr::new("models-dev.json")) {
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) == Some("json") {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_cache_directory_preserves_model_catalog() {
        let dir = std::env::temp_dir().join(format!("aimio-clear-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(dir.join("models-dev.json"), "{}").expect("catalog");
        std::fs::write(dir.join("doc-hash.json"), "{}").expect("translation");
        clear_cache_directory(&dir).expect("clear");
        assert!(dir.join("models-dev.json").exists());
        assert!(!dir.join("doc-hash.json").exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
