//! WikiLink 解析结果表（Phase-30 M4）：App 仅缓存并按 `aimio_workspace` 纯函数/
//! `aimio_markdown::document::collect_wiki_links` 结果注入渲染与点击路由，零解析算法。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use aimio_markdown::typeset::WikiLinkStatus;
use aimio_workspace::WikiTarget;

use crate::app::App;

/// 当前文档的 WikiLink 解析结果表：`targets` 供点击执行，`status` 注入 `UiState.wiki`
/// 驱动缺失态样式。缓存键含文档 revision / 解析代次 / 工作区文件表代次与工作区根。
#[derive(Default)]
pub(crate) struct WikiLinksState {
    key: Option<WikiLinksKey>,
    /// 文件表缓存（根、扫描代次、路径表）：文档内容/解析阶段变化不重扫目录。
    files: Option<(PathBuf, u64, Vec<PathBuf>)>,
    pub(crate) targets: HashMap<String, WikiTarget>,
    pub(crate) status: HashMap<String, WikiLinkStatus>,
}

#[derive(Clone)]
struct WikiLinksKey {
    document_generation: u64,
    revision: u64,
    units_generation: u64,
    units_ready: bool,
    editor_present: bool,
    scan_epoch: u64,
    workspaces: Vec<PathBuf>,
    document_path: Option<PathBuf>,
}

impl WikiLinksKey {
    fn matches(&self, app: &App) -> bool {
        self.document_generation == app.document_generation
            && self.revision == app.text.revision()
            && self.units_generation == app.units_generation
            && self.units_ready == app.units_ready
            && self.editor_present == app.rich_editor.editor.is_some()
            && self.scan_epoch == app.scan_epoch
            && self.workspaces == app.workspaces
            && self.document_path == app.document_path
    }
}

#[cfg(test)]
impl WikiLinksState {
    /// 测试用：当前缓存的文件表（根、扫描代次、路径表）。
    pub(crate) fn cached_files(&self) -> Option<&(PathBuf, u64, Vec<PathBuf>)> {
        self.files.as_ref()
    }
}

/// 当前文档的 WikiLink 解析根：优先所属工作区根，无工作区时以文档所在目录为根。
pub(crate) fn wiki_root(current: &Path, workspaces: &[PathBuf]) -> PathBuf {
    aimio_workspace::workspace_root_for_normalized(current, workspaces)
        .or_else(|| current.parent().map(Path::to_path_buf))
        .unwrap_or_default()
}

/// 工作区文件表：优先复用侧栏已扫描树，未扫描时按根扫描一次（调用方只在缓存键变化时调用）。
pub(crate) fn wiki_files(app: &App, root: &Path) -> Vec<PathBuf> {
    aimio_workspace::scanned_files(&app.scanned, root)
        .unwrap_or_else(|| aimio_workspace::collect_files(root))
}

impl App {
    /// 缓存键变化时重算本文档全部 WikiLink 的解析结果表（布局前注入 `UiState.wiki`）。
    pub(crate) fn sync_wiki_links(&mut self) {
        if self
            .wiki_links
            .key
            .as_ref()
            .is_some_and(|key| key.matches(self))
        {
            return;
        }
        let links = self
            .rich_editor
            .editor
            .as_ref()
            .map(|editor| aimio_markdown::document::collect_wiki_links(&editor.doc))
            .unwrap_or_default();
        let mut targets = HashMap::new();
        let mut status = HashMap::new();
        // 文档没有 WikiLink 时不碰文件系统：否则每次打开/解析阶段变化都会递归重扫
        // 文档所在目录（无工作区文档的根可能是数十万条目的大目录，首帧卡顿 1–2 秒）。
        if !links.is_empty()
            && let Some(current) = self.document_path.clone()
        {
            let root = wiki_root(&current, &self.workspaces);
            let stale = self
                .wiki_links
                .files
                .as_ref()
                .is_none_or(|(cached_root, epoch, _)| {
                    *epoch != self.scan_epoch || cached_root != &root
                });
            if stale {
                let files = wiki_files(self, &root);
                self.wiki_links.files = Some((root.clone(), self.scan_epoch, files));
            }
            let (_, _, files) = self.wiki_links.files.as_ref().expect("files cached above");
            for link in links {
                let target = aimio_workspace::resolve_wiki_link(
                    &link.target,
                    link.anchor.as_deref(),
                    &current,
                    &root,
                    files,
                );
                status.insert(
                    link.href.clone(),
                    if matches!(target, WikiTarget::Missing) {
                        WikiLinkStatus::Missing
                    } else {
                        WikiLinkStatus::Resolved
                    },
                );
                targets.insert(link.href, target);
            }
        }
        self.wiki_links.key = Some(WikiLinksKey {
            document_generation: self.document_generation,
            revision: self.text.revision(),
            units_generation: self.units_generation,
            units_ready: self.units_ready,
            editor_present: self.rich_editor.editor.is_some(),
            scan_epoch: self.scan_epoch,
            workspaces: self.workspaces.clone(),
            document_path: self.document_path.clone(),
        });
        self.wiki_links.targets = targets;
        self.wiki_links.status = status;
    }

    /// 点击时按当前工作区文件表现解析 WikiLink（不依赖上一帧缓存，缺失判定最新）。
    pub(crate) fn wiki_click_target(&self, href: &str) -> Option<WikiTarget> {
        let current = self.document_path.as_ref()?;
        let root = wiki_root(current, &self.workspaces);
        let files = wiki_files(self, &root);
        aimio_workspace::resolve_wiki_href(href, current, &root, &files)
    }
}
