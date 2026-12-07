//! 菜单里的文件操作（Q-052）：重命名、删除到回收站、新建、移动、创建副本。
//!
//! 三项纪律：
//! 1. **删除只走系统回收站**（`trash`，Windows 上是 `IFileOperation`）——Aimio 没有版本历史，
//!    `fs::remove_file` 不可恢复。
//! 2. **改路径的三件事共用一次前缀迁移**（[`crate::menu::map_path`]）：当前文档、工作区、
//!    recent、`expanded` / `collapsing`、宫格栈、译文缓存都要跟着走，漏一处就是「侧栏还是旧路径」。
//! 3. 失败不静默：磁盘错误一律落到顶栏 `message`，原文件不动。
//!
//! 对话框在 `prompts.rs`，这里只放校验与执行。

use std::path::{Path, PathBuf};

use aimio_i18n::{Text, fill, tr};
use aimio_translate::TranslationCache;
use gpui_kit::gpui::{Context, Window};

use crate::app::App;
use crate::menu::map_path;
use crate::workspace::{Entry, Kind};

/// 文件名上限：Windows 组件上限 255 字节，中文 3 字节/字，这里按字符数给一个保守值。
const NAME_MAX_CHARS: usize = 100;

impl App {
    /// 工作区根 + 所有子目录的数量（菜单据此决定「移动到…」是否出现）。
    pub(crate) fn dir_count(&self) -> usize {
        let mut count = self.workspaces.len();
        for (_, entries) in &self.scanned {
            count += count_dirs(entries);
        }
        count
    }

    /// 可移动到的目录：工作区根 + 扫描到的所有子目录；排除自身与自身子孙（文件夹）。
    pub(crate) fn move_targets_for(&self, exclude: Option<&Path>) -> Vec<PathBuf> {
        let mut dirs = self.workspaces.clone();
        for (_, entries) in &self.scanned {
            collect_dirs(entries, &mut dirs);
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

    /// 新建文档：`未命名.md`、`未命名 2.md`…，创建后打开并聚焦编辑器。
    pub(crate) fn create_document_menu(
        &mut self,
        dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let base = tr(self.locale, Text::UntitledDocument);
        let path = next_path(&dir, base, Some("md"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => {
                self.rescan_workspaces(cx);
                self.open_document(path, window, cx);
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(self.locale, Text::NewFailed),
                    &[("error", &error.to_string())],
                ));
                cx.notify();
            }
        }
    }

    /// 新建文件夹：`新建文件夹`、`新建文件夹 2`…。
    pub(crate) fn create_folder_menu(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        let base = tr(self.locale, Text::NewFolderDefault);
        let path = next_path(&dir, base, None);
        match std::fs::create_dir(&path) {
            Ok(()) => {
                self.expanded
                    .insert(path.parent().map(Path::to_path_buf).unwrap_or(dir));
                self.rescan_workspaces(cx);
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(self.locale, Text::NewFailed),
                    &[("error", &error.to_string())],
                ));
                cx.notify();
            }
        }
    }

    /// 创建副本：`主名 副本.md`、`主名 副本 2.md`…；只复制磁盘字节，不含译文缓存。
    pub(crate) fn duplicate_menu(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(parent) = path.parent() else {
            return;
        };
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        let suffix = tr(self.locale, Text::DuplicateSuffix);
        let base = format!("{stem} {suffix}");
        let ext = path.extension().and_then(|ext| ext.to_str());
        let target = next_path(parent, &base, ext);
        match std::fs::copy(&path, &target) {
            Ok(_) => self.rescan_workspaces(cx),
            Err(error) => {
                self.message = Some(fill(
                    tr(self.locale, Text::DuplicateFailed),
                    &[("error", &error.to_string())],
                ));
                cx.notify();
            }
        }
    }

    // ── 重命名 ─────────────────────────────────────────────────────────────────

    /// 校验并执行重命名。文档保留原扩展名；仅大小写变化时走两步 rename（Windows 大小写不敏感）。
    pub(crate) fn commit_rename(&mut self, path: PathBuf, name: String, cx: &mut Context<Self>) {
        let locale = self.locale;
        let name = name.trim();
        if name.is_empty() {
            self.warn(locale, Text::RenameEmpty);
            return;
        }
        if !valid_component(name) {
            self.warn(locale, Text::RenameInvalid);
            return;
        }
        let is_document = path.is_file();
        let file_name = if is_document {
            let ext = path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("md");
            format!("{name}.{ext}")
        } else {
            name.to_owned()
        };
        let Some(parent) = path.parent() else {
            return;
        };
        let target = parent.join(&file_name);
        if target == path {
            return;
        }
        let same_ignore_case = target
            .to_string_lossy()
            .eq_ignore_ascii_case(&path.to_string_lossy());
        if target.exists() && !same_ignore_case {
            self.warn(locale, Text::RenameExists);
            return;
        }
        let renamed = if same_ignore_case {
            // Windows 不区分大小写：先前改名到临时名，否则 `rename` 会报「已存在」。
            let temp = parent.join(format!(".aimio-rename-{}", std::process::id()));
            std::fs::rename(&path, &temp).and_then(|()| std::fs::rename(&temp, &target))
        } else {
            std::fs::rename(&path, &target)
        };
        match renamed {
            Ok(()) => {
                self.rewrite_path_prefix(&path, &target, cx);
                self.migrate_cache_file(&path, &target);
                self.rescan_workspaces(cx);
                cx.notify();
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::RenameFailed),
                    &[("error", &error.to_string())],
                ));
                cx.notify();
            }
        }
    }

    // ── 移动 ───────────────────────────────────────────────────────────────────

    /// 执行移动：同名不覆盖；跨盘给出明确提示（不做「复制 + 删除」的半成品）。
    pub(crate) fn commit_move(
        &mut self,
        path: PathBuf,
        target_dir: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let Some(name) = path.file_name() else {
            return;
        };
        let target = target_dir.join(name);
        if target.exists() {
            self.warn(locale, Text::MoveExists);
            return;
        }
        match std::fs::rename(&path, &target) {
            Ok(()) => {
                self.rewrite_path_prefix(&path, &target, cx);
                self.migrate_cache_file(&path, &target);
                self.rescan_workspaces(cx);
                cx.notify();
            }
            Err(error) if is_cross_device(&error) => self.warn(locale, Text::MoveCrossDevice),
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::MoveFailed),
                    &[("error", &error.to_string())],
                ));
                cx.notify();
            }
        }
    }

    // ── 删除 ───────────────────────────────────────────────────────────────────

    /// 删除到系统回收站，然后迁移状态；失败时原文件保持不动。
    pub(crate) fn perform_delete(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        match trash::delete(&path) {
            Ok(()) => {
                self.drop_path_prefix(&path, window, cx);
                self.drop_cache_file(&path);
                self.message = Some(tr(locale, Text::DeletedToTrash).to_owned());
                self.rescan_workspaces(cx);
                cx.notify();
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::DeleteFailed),
                    &[("error", &error.to_string())],
                ));
                cx.notify();
            }
        }
    }

    // ── 状态迁移（改名 / 移动 / 删除共用）────────────────────────────────────

    /// 路径前缀改名 / 移动后，把所有持有该前缀的状态换到新路径。
    pub(crate) fn rewrite_path_prefix(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        self.document_path = self
            .document_path
            .take()
            .map(|path| map_path(&path, from, to).unwrap_or(path));
        // 标题与菜单显示的是 `Document` 里的路径字符串，改名后必须跟着换。
        match &mut self.document {
            crate::document::Document::Loaded { name, .. }
            | crate::document::Document::Failed { name, .. } => {
                if let Some(moved) = map_path(Path::new(name), from, to) {
                    *name = moved.display().to_string();
                }
            }
            crate::document::Document::None => {}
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
            self.sync_workspace_mirror();
        }

        let mut recent_changed = false;
        for recent in &mut self.config.recent {
            let path = Path::new(&recent.path);
            if let Some(moved) = map_path(path, from, to) {
                recent.path = moved.display().to_string();
                recent_changed = true;
            }
        }
        if workspaces_changed || recent_changed {
            self.save_config(cx);
        }

        self.expanded = remap(self.expanded.drain(), from, to);
        self.collapsing = remap(self.collapsing.drain(), from, to);
        self.hovered_dir = self
            .hovered_dir
            .take()
            .map(|path| map_path(&path, from, to).unwrap_or(path));
        self.pending_gallery_document = self
            .pending_gallery_document
            .take()
            .map(|path| map_path(&path, from, to).unwrap_or(path));
        self.gallery.root = self
            .gallery
            .root
            .take()
            .map(|path| map_path(&path, from, to).unwrap_or(path));
        self.gallery.stack = self
            .gallery
            .stack
            .drain(..)
            .map(|path| map_path(&path, from, to).unwrap_or(path))
            .collect();
        self.gallery.invalidate();
    }

    /// 删除后，把命中该子树的状态全部移除；当前文档被删则回到空态。
    pub(crate) fn drop_path_prefix(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hits = |candidate: &Path| candidate == path || candidate.starts_with(path);

        if self.document_path.as_deref().is_some_and(hits) {
            self.clear_document(window, cx);
        }

        let before = self.workspaces.len();
        self.workspaces.retain(|workspace| !hits(workspace));
        if self.workspaces.len() != before {
            self.config.workspaces = self
                .workspaces
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            self.sync_workspace_mirror();
            self.save_config(cx);
        }

        let recent_before = self.config.recent.len();
        self.config
            .recent
            .retain(|recent| !hits(Path::new(&recent.path)));
        if self.config.recent.len() != recent_before {
            self.save_config(cx);
        }

        self.expanded.retain(|dir| !hits(dir));
        self.collapsing.retain(|dir| !hits(dir));
        if self.hovered_dir.as_deref().is_some_and(hits) {
            self.hovered_dir = None;
        }
        if self.pending_gallery_document.as_deref().is_some_and(hits) {
            self.pending_gallery_document = None;
        }
        if let Some(index) = self.gallery.stack.iter().position(|dir| hits(dir)) {
            self.gallery.stack.truncate(index);
            if self.gallery.stack.is_empty() {
                self.gallery.root = None;
                self.gallery.rows.clear();
            }
            self.gallery.invalidate();
        }
        if self.gallery.root.as_deref().is_some_and(hits) {
            self.gallery.root = None;
            self.gallery.stack.clear();
            self.gallery.rows.clear();
            self.gallery.invalidate();
        }
    }

    /// 改名 / 移动后把该文档的译文缓存文件换到新路径哈希；失败只意味着重译一次。
    fn migrate_cache_file(&mut self, from: &Path, to: &Path) {
        let (_, old_file) =
            aimio_translate::load_cache(&crate::document::cache_dir_for(from), from);
        let (_, new_file) = aimio_translate::load_cache(&crate::document::cache_dir_for(to), to);
        if old_file != new_file && old_file.exists() {
            if let Some(parent) = new_file.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::rename(&old_file, &new_file);
        }
        if self.cache_file.as_deref() == Some(old_file.as_path()) {
            self.cache_file = Some(new_file);
        }
    }

    /// 删除该路径的译文缓存文件。
    fn drop_cache_file(&mut self, path: &Path) {
        let (_, file) = aimio_translate::load_cache(&crate::document::cache_dir_for(path), path);
        let _ = std::fs::remove_file(&file);
        if self.cache_file.as_deref() == Some(file.as_path()) {
            self.cache_file = None;
            self.cache = TranslationCache::new();
        }
    }

    pub(crate) fn warn(&mut self, locale: aimio_i18n::Locale, text: Text) {
        self.message = Some(tr(locale, text).to_owned());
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

fn remap(
    paths: impl Iterator<Item = PathBuf>,
    from: &Path,
    to: &Path,
) -> std::collections::HashSet<PathBuf> {
    paths
        .map(|path| map_path(&path, from, to).unwrap_or(path))
        .collect()
}

/// 取第一个不存在的名字：`base`、`base 2`、`base 3`…（`ext` 为 `None` 时不加扩展名）。
fn next_path(dir: &Path, base: &str, ext: Option<&str>) -> PathBuf {
    for count in 1.. {
        let name = if count == 1 {
            base.to_owned()
        } else {
            format!("{base} {count}")
        };
        let file_name = match ext {
            Some(ext) => format!("{name}.{ext}"),
            None => name,
        };
        let path = dir.join(file_name);
        if !path.exists() {
            return path;
        }
    }
    unreachable!("an unused name always exists")
}

/// 文件名合法性：非空、不含 Windows 保留字符与控制字符、不以空格 / 点结尾。
fn valid_component(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= NAME_MAX_CHARS
        && !name.ends_with(' ')
        && !name.ends_with('.')
        && !name.chars().any(|ch| {
            matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control()
        })
}

fn is_cross_device(error: &std::io::Error) -> bool {
    // EXDEV（Unix 18）/ ERROR_NOT_SAME_DEVICE（Windows 17）；ErrorKind 在 1.85 起有稳定变体。
    if matches!(error.kind(), std::io::ErrorKind::CrossesDevices) {
        return true;
    }
    matches!(error.raw_os_error(), Some(17) | Some(18))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_rejected_when_they_could_break_a_path() {
        assert!(valid_component("notes"));
        assert!(valid_component("笔记 2"));
        assert!(!valid_component(""));
        assert!(!valid_component("a/b"));
        assert!(!valid_component("a\\b"));
        assert!(!valid_component("a:b"));
        assert!(!valid_component("name."));
        assert!(!valid_component("name "));
        assert!(!valid_component("a\nb"));
    }

    #[test]
    fn next_path_skips_taken_names() {
        let dir = std::env::temp_dir().join(format!("aimio-file-ops-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let first = next_path(&dir, "未命名", Some("md"));
        assert_eq!(first.file_name().unwrap(), "未命名.md");
        std::fs::write(&first, "").expect("seed");
        let second = next_path(&dir, "未命名", Some("md"));
        assert_eq!(second.file_name().unwrap(), "未命名 2.md");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cross_device_is_recognised_by_os_code() {
        let error = std::io::Error::from_raw_os_error(17);
        assert!(is_cross_device(&error));
        let error = std::io::Error::other("boom");
        assert!(!is_cross_device(&error));
    }
}
