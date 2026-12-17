//! 译文导出与译文缓存清除:覆盖确认弹窗、落盘与用户缓存目录清理。

use aimio_i18n::t;
use std::path::{Path, PathBuf};

use aimio_translate::{TranslationCache, export_path, export_translation};

use crate::app::App;

impl App {
    /// 「导出到…」的系统保存对话框(结果在顶栏 `collect_dialogs` 收割)。
    pub(crate) fn prompt_export_to(&mut self, ui: &mut cpui::Ui<'_>) {
        let Some(path) = self.document_path.clone() else {
            return;
        };
        if !self.units_ready {
            self.message = Some(t!("commands-parsing").to_string());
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
            self.message = Some(t!("commands-parsing").to_string());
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
        // legacy 文件(文档目录的 `<doc>.zh.cache.json`)在哪个分支都要删:留着的话
        // `load_cache` 在新位置为空时回读它,旧译文在下次打开文档时全部「复活」,
        // 清除功能名不副实(审计 18·6)。NotFound 视为没有 legacy。
        let legacy = match &self.document_path {
            Some(document) => std::fs::remove_file(aimio_translate::legacy_cache_path(document))
                .or_else(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(error)
                    }
                }),
            None => Ok(()),
        };
        let result = match aimio_config::cache_dir() {
            Some(dir) if dir.exists() => clear_cache_directory(&dir).and(legacy),
            Some(_) => legacy,
            None => legacy,
        };
        match result {
            Ok(()) => {
                self.cache = TranslationCache::default();
                // 与 setup / 切文档同款:scope 与 fallback 一起设;只设 scope 会
                // 丢掉旧作用域的只读回退,升级用户的旧译文从此全部 miss。
                self.apply_cache_scope();
                self.failures.clear();
                // 当前视图回到未译:行数据也要按空缓存重建,否则旧译文还留在阅读区。
                self.rebuild_translation_rows();
                // 缓存清空后标题命中的译文也没了,目录标题缓存作废。
                crate::workspace::outline::invalidate_titles(self);
                self.message = Some(t!("commands-clear-cache-done").to_string());
            }
            Err(error) => {
                self.message =
                    Some(t!("commands-clear-cache-failed", error = error.to_string()).to_string());
            }
        }
    }

    /// 真正写译文(默认导出与「导出到」共用)。
    pub(crate) fn export_now(&mut self, target: PathBuf) {
        // 「导出到」的对话框结果直通落地：目标是当前文档本身时拒绝——导出只
        // 产出派生文件，原文仅由「保存」写回；静默覆盖还会绕过未保存提示
        // （editor/saved_text 均不变，审计 16·3）。
        if Some(&target) == self.document_path.as_ref() {
            self.message = Some(t!("commands-export-target-is-source").to_string());
            return;
        }
        // 导出时顺手落盘当前译文缓存，别让刚译好的段只留在内存里。
        let _ = self.save_cache();
        let text = export_translation(&self.source, &self.units, &self.cache);
        self.message = Some(match crate::files::save::write_document(&target, &text) {
            Ok(()) => {
                self.last_export = std::fs::metadata(&target)
                    .and_then(|meta| meta.modified())
                    .ok()
                    .map(|stamp| (target.clone(), stamp));
                t!("commands-exported", path = target.display().to_string()).to_string()
            }
            Err(error) => t!("commands-export-failed", error = error.to_string()).to_string(),
        });
    }
}

/// 删除缓存目录里的译文缓存：根下散落的历史 `*.json`（Q-076 之前的布局）与
/// `translation/` 子目录（Q-076 起的真实位置）都清；`models-dev.json` 与其他
/// 子目录（缩略图 / 远程图片等）不动。
fn clear_cache_directory(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if path.file_name() == Some(std::ffi::OsStr::new("translation")) {
                clear_cache_directory(&path)?;
            }
            continue;
        }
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
    fn clear_cache_removes_translation_subdir_and_stray_json() {
        let dir = std::env::temp_dir().join(format!(
            "aimio-clear-cache-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        // Q-076 真实布局:译文缓存在 translation/ 子目录;根下另放一份历史散落文件。
        std::fs::create_dir_all(dir.join("translation")).expect("layout");
        std::fs::write(dir.join("translation").join("doc-hash.json"), "{}").expect("real cache");
        std::fs::write(dir.join("doc-hash.json"), "{}").expect("stray legacy cache");
        std::fs::write(dir.join("models-dev.json"), "{}").expect("catalog");
        clear_cache_directory(&dir).expect("clear");

        assert!(dir.join("models-dev.json").exists(), "catalog must survive");
        assert!(
            !dir.join("translation").join("doc-hash.json").exists(),
            "real cache (translation/) must go"
        );
        assert!(!dir.join("doc-hash.json").exists(), "stray cache must go");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 审计 16·3：「导出到」指向当前文档本身必须拒绝——原文只由「保存」写回，
    /// 静默覆盖还会绕过未保存提示（editor/saved_text 均不变）。
    #[test]
    fn export_now_rejects_the_source_document_itself() {
        let dir = std::env::temp_dir().join(format!("aimio-export-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let source = dir.join("doc.md");
        std::fs::write(
            &source,
            "# original
",
        )
        .expect("source");
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.document_path = Some(source.clone());
        app.saved_text = "# original
"
        .to_owned();
        app.export_now(source.clone());
        assert_eq!(
            std::fs::read_to_string(&source).expect("read back"),
            "# original
",
            "the source file must stay untouched"
        );
        assert!(app.message.is_some(), "the user gets a rejection notice");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
