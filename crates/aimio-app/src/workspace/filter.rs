//! 内容显示过滤（Q-156）：按所选格式剪枝文件树。
//!
//! 规则：文件只留所选格式；目录保留当且仅当过滤后子树非空或位于例外集合
//! （本次会话新建的目录 / 当前定位目录及其祖先链）。纯逻辑，不碰 UI。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use aimio_config::ContentFormat;

use crate::app::App;
use crate::workspace::{Entry, Kind, ScanOutcome};

/// 路径对应的内容格式；不在已开放格式内返回 `None`（当前 `.md` / `.markdown`）。
pub(crate) fn format_of(path: &Path) -> Option<ContentFormat> {
    let name = path.file_name()?.to_str()?;
    // 与扫描口径一致：`markdown_stem` 认 `.md` / `.markdown`（不区分 ASCII 大小写）。
    (crate::workspace::markdown_stem(name).len() < name.len()).then_some(ContentFormat::Md)
}

/// 路径格式是否在选中集合内。
pub(crate) fn is_selected(path: &Path, formats: &[ContentFormat]) -> bool {
    format_of(path).is_some_and(|format| formats.contains(&format))
}

/// 过滤后的可见树缓存（`App::visibility`）：key 不变不重算。
#[derive(Default)]
pub(crate) struct Visibility {
    /// 本次会话新建的目录（空目录也保留可见）。
    keep_dirs: BTreeSet<PathBuf>,
    key: Option<VisibilityKey>,
    /// 过滤后的工作区树（与 `App::scanned` 平行，供侧栏/宫格/快照/预取读取）。
    pub(crate) visible: Vec<(PathBuf, ScanOutcome)>,
}

#[derive(Clone, PartialEq, Eq)]
struct VisibilityKey {
    epoch: u64,
    formats: Vec<ContentFormat>,
    keep: BTreeSet<PathBuf>,
    locators: Vec<PathBuf>,
}

impl Visibility {
    /// 登记本次会话新建的目录（保持可见，直到离开会话）。
    pub(crate) fn keep_new_dir(&mut self, dir: PathBuf) {
        self.keep_dirs.insert(dir);
    }
}

/// 保证 `App::visibility.visible` 与当前格式 / 例外 / 扫描代次一致。
pub(crate) fn ensure_visible(app: &mut App) {
    let formats = app.config.display.library.formats.clone();
    let mut locators: Vec<PathBuf> = Vec::new();
    if let Some(dir) = app.gallery_stack.last() {
        locators.push(dir.clone());
    }
    if let Some(dir) = app.document_path.as_deref().and_then(Path::parent) {
        locators.push(dir.to_path_buf());
    }
    let key = VisibilityKey {
        epoch: app.scan_epoch,
        formats: formats.clone(),
        keep: app.visibility.keep_dirs.clone(),
        locators: locators.clone(),
    };
    if app.visibility.key.as_ref() == Some(&key) {
        return;
    }
    let keep: Vec<PathBuf> = key
        .keep
        .iter()
        .chain(key.locators.iter())
        .cloned()
        .collect();
    let visible = app
        .scanned
        .iter()
        .map(|(root, outcome)| (root.clone(), filter_outcome(outcome, &formats, &keep)))
        .collect();
    app.visibility.visible = visible;
    app.visibility.key = Some(key);
}

/// 过滤单个工作区的扫描结果；`keep` 内路径的祖先链保留可见。
pub(crate) fn filter_outcome(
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
            }),
            Kind::Directory => {
                let children = filter_entries(&entry.children, formats, keep);
                let kept =
                    !children.is_empty() || keep.iter().any(|path| path.starts_with(&entry.path));
                kept.then(|| Entry {
                    path: entry.path.clone(),
                    name: entry.name.clone(),
                    kind: Kind::Directory,
                    children,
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
        }
    }

    fn file(path: &str) -> Entry {
        Entry {
            path: PathBuf::from(path),
            name: path.rsplit('/').next().unwrap_or(path).to_owned(),
            kind: Kind::File,
            children: Vec::new(),
        }
    }

    fn outcome(entries: Vec<Entry>) -> ScanOutcome {
        ScanOutcome {
            entries,
            truncated: false,
        }
    }

    #[test]
    fn format_of_matches_markdown_extensions_only() {
        for name in ["a.md", "a.MD", "a.markdown", "a.MarkDown"] {
            assert_eq!(
                format_of(Path::new(name)),
                Some(ContentFormat::Md),
                "{name}"
            );
        }
        for name in ["a.txt", "a.png", "a.pdf", "md", ".md"] {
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

    #[test]
    fn ensure_visible_follows_formats_current_dir_and_new_folder_exception() {
        let root = std::env::temp_dir().join(format!("aimio-filter-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("empty")).unwrap();
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("a.md"), "# A\n").unwrap();
        std::fs::write(root.join("sub/b.md"), "# B\n").unwrap();

        let mut app = crate::boot::offscreen("document", None, Some(root.clone()), false);
        let root_plain = crate::workspace::plain(&root);
        fn top_names(app: &App, root: &Path) -> Vec<String> {
            app.visibility
                .visible
                .iter()
                .find(|(dir, _)| dir == root)
                .map(|(_, outcome)| {
                    outcome
                        .entries
                        .iter()
                        .map(|entry| entry.name.clone())
                        .collect()
                })
                .unwrap_or_default()
        }

        ensure_visible(&mut app);
        assert_eq!(top_names(&app, &root_plain), ["sub", "a.md"]);

        // 当前目录（空目录）例外：自身与祖先链保留可见。
        app.gallery_stack.push(root_plain.join("empty"));
        ensure_visible(&mut app);
        assert_eq!(top_names(&app, &root_plain), ["empty", "sub", "a.md"]);

        // 新建目录登记例外（创建后即保留，不因空目录被过滤）。
        app.create_folder(root_plain.clone());
        assert_eq!(app.visibility.keep_dirs.len(), 1);

        // 格式全不选：可见树为空（例外也不保留）。
        app.config.display.library.formats.clear();
        ensure_visible(&mut app);
        assert!(top_names(&app, &root_plain).is_empty());

        let _ = std::fs::remove_dir_all(&root);
    }
}
