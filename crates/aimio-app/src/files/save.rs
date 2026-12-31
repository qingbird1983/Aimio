//! 保存:把编辑器内容写回原文件、判定未保存改动、关闭前确认。
//!
//! 保存是所有者显式动作,也是唯一会写原文的路径——翻译与导出只产出派生文件
//! (见 roadmap §4 决策日志;与原 Aimio 口径一致)。

use aimio_i18n::t;
use std::path::{Path, PathBuf};

use crate::app::App;
use crate::workspace::document::Document;

/// 把 `text` 写到 `path`（实现与原子写规则在 `aimio-workspace::save`；导出译文共用）。
pub(crate) use aimio_workspace::write_document;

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
        self.dialogs.open(
            ui,
            crate::shell::dialogs::FileAction::SaveAs,
            crate::shell::dialogs::FileRequest::SaveMarkdown { name },
        );
    }

    /// 保存目标:只有成功读入的文档才有——读取失败时保存等于用空内容覆盖原文件。
    pub(crate) fn save_target(&self) -> Option<PathBuf> {
        aimio_workspace::save_target(&self.document, self.document_path.as_deref())
    }

    /// 保存:把编辑器当前内容写回原文件,成功返回 `true`。
    pub(crate) fn save(&mut self) -> bool {
        let Some(path) = self.save_target() else {
            return false;
        };
        let was_draft = self.draft_new;
        // 草稿没有载入基线（`loaded_mtime = None`，`modified_since` 恒放行）：
        // 落点在草稿窗口期被外部（另一程序/同步盘）创建同名文件时，直接覆盖
        // 是无警告的数据损失——提示改走另存为（审计 35·10）。
        if was_draft && path.exists() {
            self.message = Some(t!("common-save-draft-exists").to_string());
            return false;
        }
        // 目标被外部删除（审计 43·33）：非草稿的原路径保存不静默重建——用户
        // 以为在覆盖既有文件，实际「复活」出内容完整的同名文件，行为意外；
        // 提示改用另存为确认。草稿（首次落盘）目标本就不存在，不受此限。
        if !was_draft && !path.exists() {
            self.message = Some(t!("common-save-target-gone").to_string());
            return false;
        }
        // 外部修改检测（审计 18·3）：磁盘 mtime 与载入基线不一致时拒绝覆盖——
        // 外部编辑器在同一文件上的改动被无警告覆盖是数据损失；用户可另存为
        // 或关闭后重开。保存成功 / 另存成功都会刷新基线。
        if aimio_workspace::modified_since(&path, self.loaded_mtime) {
            self.message = Some(t!("common-save-external-change").to_string());
            return false;
        }
        // 编辑器值即当前值(cpui textarea 直接绑定;M2 落位防抖镜像时保持同一口径)。
        let text = self.text.text().to_owned();
        match write_document(&path, &text) {
            Ok(()) => {
                self.saved_text = text;
                self.dirty = false;
                self.draft_new = false;
                // 写盘后的 mtime 成为新基线（原子写 rename 后取，同一时刻读）。
                self.loaded_mtime = std::fs::metadata(&path)
                    .and_then(|meta| meta.modified())
                    .ok();
                if was_draft {
                    // 草稿首次保存：增量插入扫描树并写回快照（不进最近前先刷新树）。
                    crate::workspace::sidebar::apply_tree_change(
                        self,
                        crate::workspace::sidebar::TreeChange::Insert { path: path.clone() },
                    );
                    self.sidebar_selected = Some(path.clone());
                    self.remember_document(&path);
                }
                self.message = Some(t!("common-saved").to_string());
                true
            }
            Err(error) => {
                self.message =
                    Some(t!("common-save-failed", error = error.to_string()).to_string());
                false
            }
        }
    }

    /// 另存为:写新文件并把它作为当前文档(原版 `save_as` 口径)。
    ///
    /// 内容取编辑器当前值;扩展名不是 markdown 时补 `.md`。
    pub(crate) fn save_as(&mut self, path: PathBuf) {
        // 另存目标规整（非 Markdown 自动补 `.md`；改写后目标已存在则拒绝，不静默覆盖）。
        let path = match aimio_workspace::plan_save_as(path) {
            Ok(path) => path,
            Err(_) => {
                self.message = Some(t!("common-save-target-exists").to_string());
                return;
            }
        };
        let text = self.text.text().to_owned();
        match write_document(&path, &text) {
            Ok(()) => {
                self.draft_new = false;
                crate::workspace::sidebar::apply_tree_change(
                    self,
                    crate::workspace::sidebar::TreeChange::Insert { path: path.clone() },
                );
                self.document = Document::Loaded {
                    name: path.display().to_string(),
                };
                self.document_path = Some(path.clone());
                self.saved_text = text;
                self.dirty = false;
                // 另存成功后基线切到新路径（审计 18·3）。
                self.loaded_mtime = std::fs::metadata(&path)
                    .and_then(|meta| meta.modified())
                    .ok();
                // 新文档的路径派生状态：缓存、图片基准、最近访问都要跟着走，
                // 否则后续译文会写进旧文档的缓存。
                self.cache_file = Some(self.translation_cache_file(&path));
                let image_base = path.parent().map(Path::to_path_buf).unwrap_or_default();
                self.image_base = image_base;
                if let Some(cache_file) = &self.cache_file {
                    let _ = self.cache.save(cache_file);
                }
                self.sidebar_selected = Some(path.clone());
                self.reparse_units();
                self.remember_document(&path);
                self.message = Some(t!("common-saved").to_string());
            }
            Err(error) => {
                self.message =
                    Some(t!("common-save-failed", error = error.to_string()).to_string());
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
        app.edit_on_load = None;
        app.unsaved = Some(crate::workspace::document::UnsavedProceed::CloseWindow);
        return false;
    }
    // 关窗前最后一次落盘:译文缓存(已译段只在内存里,不落盘就随窗口没了)
    // 与防抖中的配置(侧栏宽 / 设置页编辑)。
    let cache_error = app.save_cache();
    crate::settings::config_store::save_config(app);
    // 窗口即将销毁,UI 通道没有下一帧了:落盘失败用系统消息框兜底告知
    // (审计 18·备忘——此前 `let _` 完全吞掉,丢的是已花费翻译成本的缓存)。
    if let Some(error) = cache_error {
        let text = t!("cmd-cache-write-failed", error = error.to_string());
        crate::single_instance::message_box(&text, true);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_as_does_not_overwrite_rewritten_extension_target() {
        let dir = std::env::temp_dir().join(format!("aimio-save-as-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let existing = dir.join("notes.md");
        std::fs::write(&existing, "keep me").unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.set_source_text("new content");
        let source = dir.join("orig.md");
        app.document_path = Some(source.clone());
        app.document = Document::Loaded {
            name: source.display().to_string(),
        };
        app.save_as(dir.join("notes.txt"));
        assert_eq!(std::fs::read_to_string(&existing).unwrap(), "keep me");
        assert_eq!(
            app.message.as_deref(),
            Some(t!("common-save-target-exists"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 写盘失败时 dirty 必须保持 true、message 带原因(审计 18·14)——否则关窗
    /// 守卫会放行未保存内容,静默丢文。
    #[test]
    fn save_failure_keeps_the_dirty_state_and_reports() {
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        // write_atomic 会自建父目录,所以用「文件被当目录」的路径保证失败:
        // file.md 不是目录,其下的 sub.md 无法创建父目录。
        let dir = std::env::temp_dir().join(format!("aimio-save-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("file.md");
        std::fs::write(&file, "x").unwrap();
        let bad = file.join("sub.md");
        app.document_path = Some(bad);
        app.document = Document::Loaded {
            name: "doc.md".to_owned(),
        };
        app.set_source_text("unsaved changes");
        app.saved_text = String::new();
        app.dirty = true;

        assert!(!app.save(), "save under a file-as-directory must fail");
        assert!(app.dirty, "dirty must survive a failed save");
        assert!(
            app.message.is_some(),
            "the failure must be reported, not swallowed"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 外部修改守卫（审计 18·3 / 27·7）：磁盘 mtime 与载入基线不一致时拒绝
    /// 覆盖——dirty 保持、原文件字节不变。守卫被重构打掉时此处必须红灯。
    #[test]
    fn save_refuses_to_overwrite_external_change() {
        let dir = std::env::temp_dir().join(format!("aimio-save-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("doc.md");
        std::fs::write(&file, "external edit").unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.document_path = Some(file.clone());
        app.document = Document::Loaded {
            name: file.display().to_string(),
        };
        app.set_source_text("mine");
        app.saved_text = String::new();
        app.dirty = true;
        // 过期基线（UNIX_EPOCH 必然早于任何真实 mtime）
        app.loaded_mtime = Some(std::time::SystemTime::UNIX_EPOCH);

        assert!(!app.save(), "stale baseline must block the save");
        assert!(app.dirty, "dirty must survive the blocked save");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "external edit",
            "the file on disk must stay untouched"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 保存成功后基线刷新为写后 mtime（审计 27·7）：紧接的二次保存不误报。
    #[test]
    fn save_refreshes_baseline_and_allows_immediate_resave() {
        let dir = std::env::temp_dir().join(format!("aimio-save-baseline-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("doc.md");
        std::fs::write(&file, "old").unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.document_path = Some(file.clone());
        app.document = Document::Loaded {
            name: file.display().to_string(),
        };
        app.set_source_text("v1");
        app.saved_text = String::new();
        app.dirty = true;
        app.loaded_mtime = None; // 新文档无基线，不拦截首次保存

        assert!(app.save());
        assert!(!app.dirty);
        assert!(app.loaded_mtime.is_some(), "baseline refreshed after save");

        app.dirty = true;
        assert!(
            app.save(),
            "second save right after a successful one must not be blocked"
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "v1");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 草稿落点已存在外部同名文件时拒绝覆盖（审计 35·10）：草稿无载入基线，
    /// `modified_since` 恒放行，无这条守卫首次保存会无警告覆盖外部文件。
    #[test]
    fn draft_save_refuses_to_overwrite_a_preexisting_target() {
        let dir = std::env::temp_dir().join(format!("aimio-save-draft-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("未命名.md");
        std::fs::write(&file, "external sync content").unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.document_path = Some(file.clone());
        app.document = Document::Loaded {
            name: file.display().to_string(),
        };
        app.set_source_text("my draft");
        app.saved_text = String::new();
        app.dirty = true;
        app.draft_new = true;
        app.loaded_mtime = None; // 草稿无基线

        assert!(!app.save(), "draft save over an existing file must block");
        assert!(app.dirty, "dirty must survive the blocked save");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "external sync content",
            "the external file must stay untouched"
        );

        // 目标不存在（草稿常态）时正常保存。
        std::fs::remove_file(&file).unwrap();
        assert!(app.save());
        assert!(!app.draft_new, "successful save clears the draft flag");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
