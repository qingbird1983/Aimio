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

use std::path::{Path, PathBuf};

use aimio_i18n::{Text, fill, tr};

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
        let base = tr(self.locale, Text::UntitledDocument);
        let path = next_path(&dir, base, Some("md"));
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
        let base = tr(self.locale, Text::NewFolderDefault);
        let path = next_path(&dir, base, None);
        match std::fs::create_dir(&path) {
            Ok(()) => {
                self.expanded
                    .insert(path.parent().map(Path::to_path_buf).unwrap_or(dir));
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
        let suffix = tr(self.locale, Text::DuplicateSuffix);
        let base = format!("{stem} {suffix}");
        let ext = path.extension().and_then(|ext| ext.to_str());
        let target = next_path(parent, &base, ext);
        match std::fs::copy(&path, &target) {
            Ok(_) => sidebar::rescan(self),
            Err(error) => {
                self.message = Some(fill(
                    tr(self.locale, Text::DuplicateFailed),
                    &[("error", &error.to_string())],
                ));
            }
        }
    }

    // ── 重命名 ─────────────────────────────────────────────────────────────────

    /// 校验并执行重命名。文档保留原扩展名;仅大小写变化时走两步 rename(Windows 大小写不敏感)。
    pub(crate) fn commit_rename(&mut self, path: PathBuf, name: String) {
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
        let target = parent.join(file_name);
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
                self.message = Some(fill(
                    tr(locale, Text::RenameFailed),
                    &[("error", &error.to_string())],
                ));
            }
        }
    }

    // ── 移动 ───────────────────────────────────────────────────────────────────

    /// 执行移动:同名不覆盖;跨盘给出明确提示(不做「复制 + 删除」的半成品)。
    pub(crate) fn commit_move(&mut self, path: PathBuf, target_dir: PathBuf) {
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
                self.rewrite_path_prefix(&path, &target);
                self.migrate_caches(&path, &target);
                sidebar::rescan(self);
            }
            Err(error) if is_cross_device(&error) => self.warn(locale, Text::MoveCrossDevice),
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::MoveFailed),
                    &[("error", &error.to_string())],
                ));
            }
        }
    }

    // ── 删除 ───────────────────────────────────────────────────────────────────

    /// 删除到系统回收站,然后迁移状态;失败时原文件保持不动。
    pub(crate) fn perform_delete(&mut self, path: PathBuf) {
        let locale = self.locale;
        // 目录进回收站前先收集子文档路径,成功后再清理对应缓存。
        let docs = markdown_targets(&path);
        match trash::delete(&path) {
            Ok(()) => {
                // drop_path_prefix 会把被删的当前文档清空到空态(原版回宫格,随 M6)。
                self.drop_path_prefix(&path);
                self.drop_cache_files(&docs);
                self.message = Some(tr(locale, Text::DeletedToTrash).to_owned());
                sidebar::rescan(self);
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::DeleteFailed),
                    &[("error", &error.to_string())],
                ));
            }
        }
    }

    // ── 状态迁移(改名 / 移动 / 删除共用)────────────────────────────────────

    /// 路径前缀改名 / 移动后,把所有持有该前缀的状态换到新路径(M1 状态面;
    /// 宫格栈等随 M6 补进)。
    pub(crate) fn rewrite_path_prefix(&mut self, from: &Path, to: &Path) {
        self.document_path = self
            .document_path
            .take()
            .map(|path| map_path(&path, from, to).unwrap_or(path));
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
        let hits = |candidate: &Path| candidate == path || candidate.starts_with(path);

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
    fn drop_cache_files(&self, docs: &[PathBuf]) {
        for doc in docs {
            let file =
                aimio_translate::cache_path(&crate::workspace::document::cache_dir_for(doc), doc);
            let _ = std::fs::remove_file(&file);
        }
    }

    pub(crate) fn warn(&mut self, locale: aimio_i18n::Locale, text: Text) {
        self.message = Some(tr(locale, text).to_owned());
    }

    fn warn_new_failed(&mut self, error: std::io::Error) {
        self.message = Some(fill(
            tr(self.locale, Text::NewFailed),
            &[("error", &error.to_string())],
        ));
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
