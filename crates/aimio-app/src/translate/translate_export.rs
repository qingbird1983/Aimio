//! 译文导出与译文缓存清除:覆盖确认弹窗、落盘与用户缓存目录清理。

use aimio_i18n::t;
use std::path::PathBuf;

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
        self.dialogs.open(
            ui,
            crate::shell::dialogs::FileAction::ExportTo,
            crate::shell::dialogs::FileRequest::SaveMarkdown { name: suggested },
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
        if target.exists()
            && !aimio_translate::export_is_expected(&target, self.last_export.as_ref())
        {
            self.export_overwrite = Some(target);
            return;
        }
        self.export_now(target);
    }

    /// 删除用户数据目录里的全部译文缓存,并清空内存缓存(当前视图回到未翻译)。
    pub(crate) fn clear_translation_cache(&mut self) {
        // legacy 文件(文档目录的 `<doc>.zh.cache.json`)尽力而为地删(审计 43·8):
        // `load_cache` 已不回读 legacy,残留只是死数据;按最近文档列表批量删 +
        // 当前文档兜底,释放空间。NotFound 视为没有 legacy。
        let recent_paths: Vec<PathBuf> = self
            .config
            .recent
            .iter()
            .map(|recent| PathBuf::from(&recent.path))
            .collect();
        let mut legacy = self.delete_legacy_cache_for(&self.document_path.clone());
        for path in recent_paths {
            let result = self.delete_legacy_cache_for(&Some(path));
            if legacy.is_ok() {
                legacy = result;
            }
        }
        let result = match aimio_config::cache_dir() {
            Some(dir) if dir.exists() => aimio_translate::clear_cache_directory(&dir).and(legacy),
            Some(_) => legacy,
            None => legacy,
        };
        match result {
            Ok(()) => {
                self.cache = TranslationCache::default();
                self.storage.usage = None;
                // 与 setup / 切文档同款:scope 与 fallback 一起设;只设 scope 会
                // 丢掉旧作用域的只读回退,升级用户的旧译文从此全部 miss。
                self.apply_cache_scope();
                self.failures.clear();
                // 当前视图回到未译:行数据也要按空缓存重建,否则旧译文还留在阅读区。
                self.rebuild_translation_projection();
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

    /// 删除一个文档的 legacy 译文缓存文件(`NotFound` 视为没有)。
    fn delete_legacy_cache_for(&self, document: &Option<PathBuf>) -> std::io::Result<()> {
        match document {
            Some(document) => std::fs::remove_file(aimio_translate::legacy_cache_path(document))
                .or_else(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(error)
                    }
                }),
            None => Ok(()),
        }
    }

    /// 真正写译文(默认导出与「导出到」共用)。
    pub(crate) fn export_now(&mut self, target: PathBuf) {
        // 「导出到」的对话框结果直通落地：目标是当前文档本身时拒绝——导出只
        // 产出派生文件，原文仅由「保存」写回；静默覆盖还会绕过未保存提示
        // （editor/saved_text 均不变，审计 16·3）。
        if aimio_translate::is_source_target(&target, self.document_path.as_deref()) {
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

#[cfg(test)]
mod tests {
    use super::*;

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
