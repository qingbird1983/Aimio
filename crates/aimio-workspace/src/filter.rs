//! 内容显示过滤（Q-156）：按所选格式剪枝文件树。
//!
//! 规则：文件只留所选格式；目录保留当且仅当过滤后子树非空或位于例外集合
//! （本次会话新建的目录 / 当前定位目录及其祖先链）。纯逻辑，不碰 UI。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use aimio_config::ContentFormat;

use crate::scan::{Entry, Kind, ScanOutcome};

/// 路径对应的内容格式（Phase-28：转发 `ContentFormat::of_path` 单一真源）；不在已开放格式内返回 `None`。
pub fn format_of(path: &Path) -> Option<ContentFormat> {
    ContentFormat::of_path(path)
}

/// 路径格式是否在选中集合内。
pub fn is_selected(path: &Path, formats: &[ContentFormat]) -> bool {
    format_of(path).is_some_and(|format| formats.contains(&format))
}

/// 过滤后的可见树缓存（App 持句柄）：key 不变不重算。
#[derive(Default)]
pub struct WorkspaceFilter {
    /// 本次会话新建的目录（空目录也保留可见）。
    pub keep_dirs: BTreeSet<PathBuf>,
    key: Option<VisibilityKey>,
    /// 上次应用过的定位目录（当前宫格目录 / 文档父目录）。
    locators: Vec<PathBuf>,
    /// 过滤后的工作区树（与扫描结果平行，供侧栏/宫格/快照/预取读取）。
    pub visible: Vec<(PathBuf, ScanOutcome)>,
}

#[derive(Clone, PartialEq, Eq)]
struct VisibilityKey {
    epoch: u64,
    formats: Vec<ContentFormat>,
    keep: BTreeSet<PathBuf>,
}

impl WorkspaceFilter {
    /// 登记本次会话新建的目录（保持可见，直到离开会话）。
    pub fn keep_new_dir(&mut self, dir: PathBuf) {
        self.keep_dirs.insert(dir);
    }

    /// 按当前格式 / 例外 / 定位目录 / 扫描代次重算可见树；key 不变直接复用。
    ///
    /// 定位目录变化是高频导航（审计/Phase-21 卡顿排查）：只有当旧/新定位目录中
    /// 存在「原本会被过滤掉的自然空目录」（例如空目录）时才需要整树重过滤；常态
    /// 非空目录导航直接复用旧可见树，换目录不再深克隆整棵扫描树。
    pub fn sync(
        &mut self,
        epoch: u64,
        formats: &[ContentFormat],
        locators: &[PathBuf],
        scanned: &[(PathBuf, ScanOutcome)],
    ) {
        let key = VisibilityKey {
            epoch,
            formats: formats.to_vec(),
            keep: self.keep_dirs.clone(),
        };
        if self.key.as_ref() == Some(&key) {
            if self.locators == locators {
                return;
            }
            let all_natural = self
                .locators
                .iter()
                .chain(locators.iter())
                .all(|path| naturally_visible(scanned, path, formats));
            if all_natural {
                self.locators = locators.to_vec();
                return;
            }
        }
        let keep: Vec<PathBuf> = key.keep.iter().chain(locators.iter()).cloned().collect();
        let visible = scanned
            .iter()
            .map(|(root, outcome)| (root.clone(), filter_outcome(outcome, formats, &keep)))
            .collect();
        self.visible = visible;
        self.key = Some(key);
        self.locators = locators.to_vec();
    }
}

/// 该目录在不带定位例外时是否自然可见：根恒可见；子目录要求子树里有被选中格式的文档。
fn naturally_visible(
    scanned: &[(PathBuf, ScanOutcome)],
    path: &Path,
    formats: &[ContentFormat],
) -> bool {
    if formats.is_empty() {
        return false;
    }
    scanned.iter().any(|(root, outcome)| {
        if crate::path::same_path(root, path) {
            return true;
        }
        if crate::path::strip_path_prefix(path, root).is_none() {
            return false;
        }
        match find_entry(&outcome.entries, path) {
            // 宫格/列表按需加载的目录不一定在侧栏扫描占位树里；侧栏没有可被隐藏的节点，
            // 直接视为自然可见，避免进入任何一层都触发整树重过滤。
            None => true,
            Some(entry) => entry.unloaded || subtree_selected(entry, formats),
        }
    })
}

fn find_entry<'a>(entries: &'a [Entry], path: &Path) -> Option<&'a Entry> {
    for entry in entries {
        if crate::path::same_path(&entry.path, path) {
            return Some(entry);
        }
        if matches!(entry.kind, Kind::Directory)
            && let Some(found) = find_entry(&entry.children, path)
        {
            return Some(found);
        }
    }
    None
}

fn subtree_selected(entry: &Entry, formats: &[ContentFormat]) -> bool {
    entry.children.iter().any(|child| match child.kind {
        Kind::File => is_selected(&child.path, formats),
        // 未展开加载的子目录按「可能含文档」保留可见，加载后再按真实内容过滤。
        Kind::Directory => child.unloaded || subtree_selected(child, formats),
    })
}

/// 过滤单个工作区的扫描结果；`keep` 内路径的祖先链保留可见。
pub fn filter_outcome(
    outcome: &ScanOutcome,
    formats: &[ContentFormat],
    keep: &[PathBuf],
) -> ScanOutcome {
    if formats.is_empty() {
        return ScanOutcome {
            entries: Vec::new(),
            truncated: outcome.truncated,
        };
    }
    ScanOutcome {
        entries: filter_entries(&outcome.entries, formats, keep),
        truncated: outcome.truncated,
    }
}

fn filter_entries(entries: &[Entry], formats: &[ContentFormat], keep: &[PathBuf]) -> Vec<Entry> {
    entries
        .iter()
        .filter_map(|entry| match entry.kind {
            Kind::File => is_selected(&entry.path, formats).then(|| Entry {
                path: entry.path.clone(),
                name: entry.name.clone(),
                kind: Kind::File,
                children: Vec::new(),
                modified: entry.modified,
                created: entry.created,
                unloaded: false,
            }),
            Kind::Directory => {
                let children = filter_entries(&entry.children, formats, keep);
                let kept = entry.unloaded
                    || !children.is_empty()
                    || keep.iter().any(|path| path.starts_with(&entry.path));
                kept.then(|| Entry {
                    path: entry.path.clone(),
                    name: entry.name.clone(),
                    kind: Kind::Directory,
                    unloaded: entry.unloaded,
                    children,
                    modified: entry.modified,
                    created: entry.created,
                })
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(path: &str, children: Vec<Entry>) -> Entry {
        Entry {
            path: PathBuf::from(path),
            name: path.rsplit('/').next().unwrap_or(path).to_owned(),
            kind: Kind::Directory,
            children,
            modified: None,
            created: None,
            unloaded: false,
        }
    }

    fn file(path: &str) -> Entry {
        Entry {
            path: PathBuf::from(path),
            name: path.rsplit('/').next().unwrap_or(path).to_owned(),
            kind: Kind::File,
            children: Vec::new(),
            modified: None,
            created: None,
            unloaded: false,
        }
    }

    fn outcome(entries: Vec<Entry>) -> ScanOutcome {
        ScanOutcome {
            entries,
            truncated: false,
        }
    }

    #[test]
    fn format_of_matches_open_formats_only() {
        for (name, format) in [
            ("a.md", ContentFormat::Md),
            ("a.MD", ContentFormat::Md),
            ("a.markdown", ContentFormat::Md),
            ("a.MarkDown", ContentFormat::Md),
            ("a.txt", ContentFormat::Txt),
            ("a.log", ContentFormat::Txt),
            ("a.rs", ContentFormat::Code),
            ("a.json", ContentFormat::Code),
            ("a.png", ContentFormat::Image),
            ("a.SVG", ContentFormat::Image),
        ] {
            assert_eq!(format_of(Path::new(name)), Some(format), "{name}");
        }
        for name in ["a.pdf", "a.bmp", "a.mdx", "a.mp3", "md", ".md"] {
            assert_eq!(format_of(Path::new(name)), None, "{name}");
        }
    }

    #[test]
    fn filter_keeps_only_matching_files_and_their_directories() {
        let tree = outcome(vec![
            file("ws/a.md"),
            file("ws/notes.txt"),
            dir(
                "ws/deep",
                vec![dir("ws/deep/ok", vec![file("ws/deep/ok/b.md")])],
            ),
            dir("ws/empty", vec![]),
            dir("ws/only-txt", vec![file("ws/only-txt/c.txt")]),
        ]);

        let visible = filter_outcome(&tree, &[ContentFormat::Md], &[]);
        let names: Vec<&str> = visible.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a.md", "deep"], "只留匹配文件与含匹配文档的目录");

        let deep = &visible.entries[1];
        assert_eq!(deep.path, PathBuf::from("ws/deep"));
        assert_eq!(deep.children.len(), 1);
        assert_eq!(deep.children[0].name, "ok");
        assert_eq!(deep.children[0].children.len(), 1);
        assert_eq!(deep.children[0].children[0].name, "b.md");
    }

    #[test]
    fn empty_selection_hides_everything_even_with_exceptions() {
        let tree = outcome(vec![dir("ws/empty", vec![]), file("ws/a.md")]);
        let keep = vec![PathBuf::from("ws/empty")];
        let visible = filter_outcome(&tree, &[], &keep);
        assert!(visible.entries.is_empty());
    }

    #[test]
    fn keep_exception_keeps_new_or_current_directory_and_ancestors() {
        let tree = outcome(vec![
            dir("ws/a", vec![dir("ws/a/b", vec![dir("ws/a/b/new", vec![])])]),
            dir("ws/other", vec![]),
            file("ws/a.md"),
        ]);

        // 新建目录：自身与祖先链保留，兄弟空目录照常隐藏。
        let visible = filter_outcome(&tree, &[ContentFormat::Md], &[PathBuf::from("ws/a/b/new")]);
        let names: Vec<&str> = visible.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a", "a.md"]);
        let a = &visible.entries[0];
        assert_eq!(a.children.len(), 1);
        assert_eq!(a.children[0].name, "b");
        assert_eq!(a.children[0].children[0].name, "new");
        assert!(a.children[0].children[0].children.is_empty());
    }

    fn tree_with_hidden_empty_dir() -> ScanOutcome {
        outcome(vec![
            file("ws/docs/a.md"),
            dir("ws/docs/deep", vec![file("ws/docs/deep/b.md")]),
            dir("ws/empty", vec![]),
        ])
    }

    #[test]
    fn natural_locator_switch_reuses_visible_tree_without_refiltering() {
        let root = PathBuf::from("ws");
        let scanned = vec![(root.clone(), tree_with_hidden_empty_dir())];
        let mut filter = WorkspaceFilter::default();
        let formats = [ContentFormat::Md];
        filter.sync(1, &formats, std::slice::from_ref(&root), &scanned);
        let pointer = filter.visible.as_ptr();
        let len = filter.visible[0].1.entries.len();

        // 进入含文档的普通子目录：不重算/不深克隆整树（指针与长度不变）。
        filter.sync(1, &formats, &[root.join("docs/deep")], &scanned);
        assert_eq!(filter.visible.as_ptr(), pointer);
        assert_eq!(filter.visible[0].1.entries.len(), len);

        // 进入原本被过滤的空目录：必须重算把它作为例外保留可见。
        filter.sync(1, &formats, &[root.join("empty")], &scanned);
        let names: Vec<&str> = filter.visible[0]
            .1
            .entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert!(
            names.contains(&"empty"),
            "locator empty dir visible: {names:?}"
        );

        // 离开空目录回到自然目录：例外随重算撤销，空目录重新隐藏。
        filter.sync(1, &formats, &[root.join("docs")], &scanned);
        let names: Vec<&str> = filter.visible[0]
            .1
            .entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert!(
            !names.contains(&"empty"),
            "stale exception cleared: {names:?}"
        );
    }

    #[test]
    fn sync_keeps_visible_tree_until_inputs_change() {
        let root = PathBuf::from("ws");
        let scanned = vec![(
            root.clone(),
            outcome(vec![file("ws/a.md"), file("ws/notes.txt")]),
        )];
        let mut filter = WorkspaceFilter::default();
        filter.sync(1, &[ContentFormat::Md], &[], &scanned);
        assert_eq!(filter.visible[0].1.entries.len(), 1);
        assert_eq!(filter.visible[0].1.entries[0].name, "a.md");

        // 格式全不选：可见树为空。
        filter.sync(1, &[], &[], &scanned);
        assert!(filter.visible[0].1.entries.is_empty());

        // 新建目录例外登记后可见树跟随定位目录保留。
        filter.keep_new_dir(PathBuf::from("ws/empty"));
        assert_eq!(filter.keep_dirs.len(), 1);
    }
}
