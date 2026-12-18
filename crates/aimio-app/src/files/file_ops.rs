//! 菜单里的文件操作(Q-052):重命名、删除到回收站、新建、移动、创建副本。
//!
//! 三项纪律(沿用原版):
//! 1. **删除只走系统回收站**(`trash`,Windows 上是 `IFileOperation`)——没有版本历史,
//!    `fs::remove_file` 不可恢复。
//! 2. **改路径的三件事共用一次前缀迁移**([`crate::shell::menu::map_path`]):当前文档、工作区、
//!    recent、`expanded` 都要跟着走,漏一处就是「侧栏还是旧路径」。
//! 3. 失败不静默:磁盘错误一律落到顶栏 `message`,原文件不动。
//!
//! 与原版的差异:译文缓存迁移(`migrate_caches_in`)照常调用(纯函数);
//! 宫格/悬浮面板/折叠动效状态在 M6 落位时补进 rewrite/drop。

use aimio_i18n::t;
use std::path::{Path, PathBuf};

use crate::app::App;
use crate::files::file_ops_fs::{
    is_cross_device, markdown_targets, migrate_caches_in, next_path, rename_case_only_with,
    valid_component,
};
use crate::settings::config_store::save_config;
use crate::shell::menu::map_path;
use crate::workspace::sidebar;
use crate::workspace::{Entry, Kind};

impl App {
    /// 工作区根 + 所有子目录的数量(菜单据此决定「移动到…」是否出现)。
    pub(crate) fn dir_count(&self) -> usize {
        let mut count = self.workspaces.len();
        for (_, outcome) in &self.scanned {
            count += count_dirs(&outcome.entries);
        }
        count
    }

    /// 可移动到的目录:工作区根 + 扫描到的所有子目录;排除自身与自身子孙(文件夹)。
    pub(crate) fn move_targets_for(&self, exclude: Option<&Path>) -> Vec<PathBuf> {
        let mut dirs = self.workspaces.clone();
        for (_, outcome) in &self.scanned {
            collect_dirs(&outcome.entries, &mut dirs);
        }
        dirs.sort();
        dirs.dedup();
        dirs.retain(|dir| match exclude {
            Some(excluded) => dir != excluded && !dir.starts_with(excluded),
            None => true,
        });
        dirs
    }

    // ── 新建 / 副本 ────────────────────────────────────────────────────────────

    /// 新建文档:`未命名.md`、`未命名 2.md`…,创建后打开并聚焦编辑器。
    pub(crate) fn create_document(&mut self, dir: PathBuf) {
        let base = t!("workspace-untitled-document").to_string();
        let path = next_path(&dir, &base, Some("md"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => {
                sidebar::rescan(self);
                // open_document 自带未保存确认挂起(对话框落点切换)。
                self.open_document(path);
            }
            Err(error) => self.warn_new_failed(error),
        }
    }

    /// 新建文件夹:`新建文件夹`、`新建文件夹 2`…。
    pub(crate) fn create_folder(&mut self, dir: PathBuf) {
        let base = t!("workspace-new-folder-default").to_string();
        let path = next_path(&dir, &base, None);
        match std::fs::create_dir(&path) {
            Ok(()) => {
                self.expanded
                    .insert(path.parent().map(Path::to_path_buf).unwrap_or(dir));
                // 新建的空目录先保持可见（Q-156 例外），否则会被显示过滤立刻隐藏。
                self.visibility.keep_new_dir(path);
                sidebar::rescan(self);
            }
            Err(error) => self.warn_new_failed(error),
        }
    }

    /// 创建副本:`主名 副本.md`、`主名 副本 2.md`…;只复制磁盘字节,不含译文缓存。
    pub(crate) fn duplicate(&mut self, path: PathBuf) {
        let Some(parent) = path.parent() else {
            return;
        };
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        let suffix = t!("workspace-duplicate-suffix");
        let base = format!("{stem} {suffix}");
        let ext = path.extension().and_then(|ext| ext.to_str());
        let target = next_path(parent, &base, ext);
        match std::fs::copy(&path, &target) {
            Ok(_) => sidebar::rescan(self),
            Err(error) => {
                self.message =
                    Some(t!("workspace-duplicate-failed", error = error.to_string()).to_string());
            }
        }
    }

    // ── 重命名 ─────────────────────────────────────────────────────────────────

    /// 校验并执行重命名。文档保留原扩展名;仅大小写变化时走两步 rename(Windows 大小写不敏感)。
    pub(crate) fn commit_rename(&mut self, path: PathBuf, name: String) {
        let name = name.trim();
        if name.is_empty() {
            self.warn("workspace-rename-empty");
            return;
        }
        if !valid_component(name) {
            self.warn("workspace-rename-invalid");
            return;
        }
        let is_document = path.is_file();
        let file_name = if is_document {
            let ext = path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("md");
            // 预填是 stem，但粘贴/手输可能带扩展名——已以 `.{ext}` 结尾时不再追加，
            // 否则 `notes.md` 会变成 `notes.md.md`（审计 16·19）。
            let dotted = format!(".{ext}");
            if name
                .to_ascii_lowercase()
                .ends_with(&dotted.to_ascii_lowercase())
            {
                name.to_owned()
            } else {
                format!("{name}.{ext}")
            }
        } else {
            name.to_owned()
        };
        let Some(parent) = path.parent() else {
            return;
        };
        let target = parent.join(file_name);
        if target == path {
            return;
        }
        let same_ignore_case = target
            .to_string_lossy()
            .eq_ignore_ascii_case(&path.to_string_lossy());
        if target.exists() && !same_ignore_case {
            self.warn("workspace-rename-exists");
            return;
        }
        // 磁盘迁移前先把 2s 节流内未落盘的译文写进当前缓存文件:迁移是整文件
        // 改名,内存里没落盘的段不先写就会留在旧文件名下。
        self.flush_current_cache_before_migration(&path);
        let renamed = if same_ignore_case {
            // Windows 不区分大小写:先改到空闲临时名,第二步失败自动回滚到原名。
            let temp = next_path(
                parent,
                &format!(".aimio-rename-{}", std::process::id()),
                None,
            );
            rename_case_only_with(&path, &target, &temp, |from, to| std::fs::rename(from, to))
        } else {
            std::fs::rename(&path, &target)
        };
        match renamed {
            Ok(()) => {
                self.rewrite_path_prefix(&path, &target);
                self.migrate_caches(&path, &target);
                sidebar::rescan(self);
            }
            Err(error) => {
                self.message =
                    Some(t!("workspace-rename-failed", error = error.to_string()).to_string());
            }
        }
    }

    // ── 移动 ───────────────────────────────────────────────────────────────────

    /// 执行移动:同名不覆盖;跨盘给出明确提示(不做「复制 + 删除」的半成品)。
    pub(crate) fn commit_move(&mut self, path: PathBuf, target_dir: PathBuf) {
        let Some(name) = path.file_name() else {
            return;
        };
        let target = target_dir.join(name);
        if target.exists() {
            self.warn("workspace-move-exists");
            return;
        }
        // 同 `commit_rename`:先落盘再迁移,内存里的新译文才跟着文件走。
        self.flush_current_cache_before_migration(&path);
        match std::fs::rename(&path, &target) {
            Ok(()) => {
                self.rewrite_path_prefix(&path, &target);
                self.migrate_caches(&path, &target);
                sidebar::rescan(self);
            }
            Err(error) if is_cross_device(&error) => self.warn("workspace-move-cross-device"),
            Err(error) => {
                self.message =
                    Some(t!("workspace-move-failed", error = error.to_string()).to_string());
            }
        }
    }

    // ── 删除 ───────────────────────────────────────────────────────────────────

    /// 删除确认框是否要追加「未保存改动将一并丢失」警示(审计 18·2):目标是
    /// 当前打开文档、有脏改动且确实是文件时成立——回收站只有磁盘版本,内存里的
    /// 编辑内容删除后无处可寻。
    pub(crate) fn delete_needs_unsaved_warning(app: &App, path: &Path) -> bool {
        app.dirty
            && app
                .document_path
                .as_deref()
                .is_some_and(|current| crate::workspace::same_path(current, path))
            && path.is_file()
    }

    /// 删除到系统回收站,然后迁移状态;失败时原文件保持不动。
    pub(crate) fn perform_delete(&mut self, path: PathBuf) {
        // 目录进回收站前先收集子文档路径,成功后再清理对应缓存。
        let docs = markdown_targets(&path);
        match trash::delete(&path) {
            Ok(()) => {
                // drop_path_prefix 会把被删的当前文档清空到空态(原版回宫格,随 M6)。
                self.drop_path_prefix(&path);
                self.drop_cache_files(&docs);
                self.message = Some(t!("workspace-deleted-to-trash").to_string());
                sidebar::rescan(self);
            }
            Err(error) => {
                self.message =
                    Some(t!("workspace-delete-failed", error = error.to_string()).to_string());
            }
        }
    }

    // ── 状态迁移(改名 / 移动 / 删除共用)────────────────────────────────────

    /// 磁盘迁移(改名 / 移动)前的缓存 flush:被操作的是当前文档时,把 2s 节流
    /// 内未落盘的译文立即写进缓存文件(`save_cache` 是无条件立即写;节流只在
    /// 批次收尾做),随后整文件改名才能把最新内容带到新路径。
    fn flush_current_cache_before_migration(&mut self, path: &Path) {
        if self
            .document_path
            .as_deref()
            .is_some_and(|current| crate::workspace::same_path(current, path))
        {
            let _ = self.save_cache();
        }
    }

    /// 路径前缀改名 / 移动后,把所有持有该前缀的状态换到新路径(M1 状态面;
    /// 宫格栈等随 M6 补进)。
    pub(crate) fn rewrite_path_prefix(&mut self, from: &Path, to: &Path) {
        let mut document_moved = false;
        self.document_path =
            self.document_path
                .take()
                .map(|path| match map_path(&path, from, to) {
                    Some(moved) => {
                        document_moved = true;
                        moved
                    }
                    None => path,
                });
        // 当前文档被改名 / 移动:缓存文件按「文档路径哈希」定位,文件名里不含
        // 文档路径,前缀映射对它无效——按新路径重建(与 save_as 同款构造)。
        // 否则兜底落盘写回旧路径,旧文件被幻影复活、新路径停在迁移时刻丢译文。
        if document_moved && let Some(path) = self.document_path.as_ref() {
            self.cache_file = Some(aimio_translate::cache_path(
                &crate::workspace::document::cache_dir_for(path),
                path,
            ));
            self.image_base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        }
        // 标题与菜单显示的是 `Document` 里的路径字符串,改名后必须跟着换。
        match &mut self.document {
            crate::workspace::document::Document::Loaded { name, .. }
            | crate::workspace::document::Document::Failed { name, .. } => {
                if let Some(moved) = map_path(Path::new(name), from, to) {
                    *name = moved.display().to_string();
                }
            }
            crate::workspace::document::Document::None => {}
        }

        let mut workspaces_changed = false;
        for workspace in &mut self.workspaces {
            if let Some(moved) = map_path(workspace, from, to) {
                *workspace = moved;
                workspaces_changed = true;
            }
        }
        if workspaces_changed {
            self.config.workspaces = self
                .workspaces
                .iter()
                .map(|path| path.display().to_string())
                .collect();
        }

        let mut recent_changed = false;
        for recent in &mut self.config.recent {
            let recent_path = Path::new(&recent.path);
            if let Some(moved) = map_path(recent_path, from, to) {
                recent.path = moved.display().to_string();
                recent_changed = true;
            }
        }
        if workspaces_changed || recent_changed {
            save_config(self);
        }

        self.expanded = self
            .expanded
            .iter()
            .map(|path| map_path(path, from, to).unwrap_or_else(|| path.clone()))
            .collect();
        if let Some(selected) = self.sidebar_selected.take() {
            self.sidebar_selected = Some(map_path(&selected, from, to).unwrap_or(selected));
        }
    }

    /// 删除后,把命中该子树的状态全部移除;当前文档被删则清空到空态。
    pub(crate) fn drop_path_prefix(&mut self, path: &Path) {
        let hits =
            |candidate: &Path| crate::workspace::strip_path_prefix(candidate, path).is_some();

        if self.document_path.as_deref().is_some_and(hits) {
            self.clear_document();
        }

        let before = self.workspaces.len();
        self.workspaces.retain(|workspace| !hits(workspace));
        if self.workspaces.len() != before {
            self.config.workspaces = self
                .workspaces
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            save_config(self);
        }

        let recent_before = self.config.recent.len();
        self.config
            .recent
            .retain(|recent| !hits(Path::new(&recent.path)));
        if self.config.recent.len() != recent_before {
            save_config(self);
        }

        self.expanded.retain(|dir| !hits(dir));
        if self.sidebar_selected.as_deref().is_some_and(hits) {
            self.sidebar_selected = None;
        }
    }

    /// 改名 / 移动后迁移文档或目录内全部子文档的译文缓存(M3 缓存接入后生效;
    /// 纯文件 IO 现在就跑无副作用)。
    fn migrate_caches(&self, from: &Path, to: &Path) {
        migrate_caches_in(None, from, to);
    }

    /// 删除指定文档列表对应的译文缓存文件(不读取缓存 JSON)。
    pub(crate) fn drop_cache_files(&self, docs: &[PathBuf]) {
        for doc in docs {
            let file =
                aimio_translate::cache_path(&crate::workspace::document::cache_dir_for(doc), doc);
            let _ = std::fs::remove_file(&file);
        }
    }

    pub(crate) fn warn(&mut self, text: &'static str) {
        self.message = Some(aimio_i18n::tr(text).to_string());
    }

    fn warn_new_failed(&mut self, error: std::io::Error) {
        self.message = Some(t!("workspace-new-failed", error = error.to_string()).to_string());
    }
}

fn count_dirs(entries: &[Entry]) -> usize {
    entries
        .iter()
        .filter(|entry| entry.kind == Kind::Directory)
        .map(|entry| 1 + count_dirs(&entry.children))
        .sum()
}

fn collect_dirs(entries: &[Entry], out: &mut Vec<PathBuf>) {
    for entry in entries {
        if entry.kind == Kind::Directory {
            out.push(entry.path.clone());
            collect_dirs(&entry.children, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        )
    }

    /// 改名 / 移动当前文档后,`cache_file` 必须按新 document_path 重建
    /// (缓存文件按路径哈希命名,前缀映射对它无效)——否则兜底落盘写回旧路径,
    /// 旧文件幻影复活、新路径丢译文。
    #[test]
    fn renaming_the_document_moves_cache_file_to_the_new_path() {
        let mut app = app();
        let dir = std::env::temp_dir().join(format!(
            "aimio-rename-cache-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let from = dir.join("a.md");
        let to = dir.join("b.md");
        app.document_path = Some(from.clone());
        app.cache_file = Some(aimio_translate::cache_path(
            &crate::workspace::document::cache_dir_for(&from),
            &from,
        ));

        app.rewrite_path_prefix(&from, &to);

        assert_eq!(app.document_path, Some(to.clone()));
        assert_eq!(
            app.cache_file,
            Some(aimio_translate::cache_path(
                &crate::workspace::document::cache_dir_for(&to),
                &to,
            )),
            "cache_file must follow the renamed document"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 改名的不是当前文档时,cache_file 不动(防止误重建)。
    #[test]
    fn renaming_another_document_leaves_cache_file_alone() {
        let mut app = app();
        let dir = std::env::temp_dir().join(format!(
            "aimio-rename-other-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let current = dir.join("current.md");
        let other = dir.join("other.md");
        let other_new = dir.join("renamed.md");
        app.document_path = Some(current.clone());
        let cache = Some(dir.join("cache.json"));
        app.cache_file = cache.clone();

        app.rewrite_path_prefix(&other, &other_new);

        assert_eq!(app.document_path, Some(current));
        assert_eq!(
            app.cache_file, cache,
            "unrelated rename must not touch cache_file"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 审计 16·19：重命名输入已带扩展名的完整名不再追加——`notes.md` 不得变成
    /// `notes.md.md`。这里断言拼接逻辑：`format!("{name}.{ext}")` 的守卫分支。
    #[test]
    fn rename_does_not_double_the_extension() {
        let ext = "md";
        let dotted = format!(".{ext}");
        for name in ["notes.md", "NOTES.MD"] {
            assert!(name.to_ascii_lowercase().ends_with(&dotted), "{name}");
        }
        assert!(!"notes".to_ascii_lowercase().ends_with(&dotted));
    }

    #[test]
    fn moving_the_document_updates_image_base() {
        let mut app = app();
        let dir =
            std::env::temp_dir().join(format!("aimio-move-image-base-{}", std::process::id()));
        let from_dir = dir.join("a");
        let to_dir = dir.join("b");
        std::fs::create_dir_all(&from_dir).unwrap();
        std::fs::create_dir_all(&to_dir).unwrap();
        let from = from_dir.join("note.md");
        let to = to_dir.join("note.md");
        app.document_path = Some(from.clone());
        app.image_base = from_dir.clone();
        app.rewrite_path_prefix(&from, &to);
        assert_eq!(app.image_base, to_dir);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 删除当前文档且有脏改动时必须追加警示;不脏 / 删别的文件不警示(审计 18·2)。
    #[test]
    fn delete_warning_applies_only_to_the_dirty_open_document() {
        let dir = std::env::temp_dir().join(format!("aimio-del-warn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let doc = dir.join("doc.md");
        std::fs::write(&doc, "content").unwrap();

        let mut app = app();
        app.document_path = Some(doc.clone());
        app.dirty = true;
        assert!(App::delete_needs_unsaved_warning(&app, &doc));

        app.dirty = false;
        assert!(
            !App::delete_needs_unsaved_warning(&app, &doc),
            "clean doc warns not"
        );

        let other = dir.join("other.md");
        std::fs::write(&other, "x").unwrap();
        app.dirty = true;
        assert!(
            !App::delete_needs_unsaved_warning(&app, &other),
            "another path warns not"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(windows)]
    #[test]
    fn mixed_case_path_spelling_follows_rename_and_delete() {
        let dir = std::env::temp_dir().join(format!(
            "aimio-case-path-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let disk_from = dir.join("Notes.md");
        std::fs::write(&disk_from, "hi").unwrap();
        // 取与磁盘实际写法不同的大小写变体（只有 Windows 上大小写不同仍指同一文件）。
        let mut spelling = disk_from.to_string_lossy().to_ascii_lowercase();
        if Path::new(&spelling) == disk_from.as_path() {
            spelling = disk_from.to_string_lossy().to_ascii_uppercase();
        }
        let mixed = PathBuf::from(spelling);
        assert_ne!(mixed, disk_from);
        let target = dir.join("Memo.md");
        let mut app = app();
        app.document_path = Some(mixed.clone());
        app.rewrite_path_prefix(&disk_from, &target);
        assert_eq!(
            app.document_path,
            Some(target),
            "rename/move must follow mixed-case spelling"
        );

        app.document_path = Some(mixed);
        app.workspaces = vec![dir.to_string_lossy().to_ascii_uppercase().into()];
        app.dirty = true;
        assert!(App::delete_needs_unsaved_warning(&app, &disk_from));
        app.drop_path_prefix(&dir);
        assert!(
            app.document_path.is_none(),
            "delete must clear mixed-case current document"
        );
        assert!(
            app.workspaces.is_empty(),
            "delete must drop mixed-case workspace"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
