//! 侧栏可见行扁平化：分组头、资料库条目（一级文件夹）、扫描文件树、空态行。
//! 纯函数（不碰 UI），折叠的分组/工作区/目录子树不生成。

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::workspace::section::SectionId;
use crate::workspace::{Entry, Kind, ScanOutcome, root_label};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum RowKey {
    Section(SectionId),
    Workspace(PathBuf),
    Entry(PathBuf),
    LibraryEmpty,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RowKind {
    SectionHome,
    SectionLibrary,
    LibraryEmpty,
    Workspace {
        root: PathBuf,
        label: String,
        expanded: bool,
        truncated: bool,
    },
    Entry {
        path: PathBuf,
        name: String,
        kind: Kind,
        expanded: bool,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) key: RowKey,
    pub(crate) kind: RowKind,
    pub(crate) depth: usize,
}

pub(crate) fn build_rows(
    workspaces: &[PathBuf],
    scanned: &[(PathBuf, ScanOutcome)],
    expanded: &BTreeSet<PathBuf>,
    library_expanded: bool,
) -> Vec<Row> {
    let mut rows = vec![
        Row {
            key: RowKey::Section(SectionId::Home),
            kind: RowKind::SectionHome,
            depth: 0,
        },
        Row {
            key: RowKey::Section(SectionId::Library),
            kind: RowKind::SectionLibrary,
            depth: 0,
        },
    ];
    if !library_expanded {
        return rows;
    }
    if workspaces.is_empty() {
        rows.push(Row {
            key: RowKey::LibraryEmpty,
            kind: RowKind::LibraryEmpty,
            depth: 1,
        });
        return rows;
    }
    for root in workspaces {
        let outcome = scanned.iter().find(|(dir, _)| dir == root);
        let truncated = outcome.is_some_and(|(_, outcome)| outcome.truncated);
        let open = expanded.contains(root);
        rows.push(Row {
            key: RowKey::Workspace(root.clone()),
            kind: RowKind::Workspace {
                root: root.clone(),
                label: root_label(root),
                expanded: open,
                truncated,
            },
            depth: 1,
        });
        if open && let Some((_, outcome)) = outcome {
            push_entries(&mut rows, &outcome.entries, 2, expanded);
        }
    }
    rows
}

fn push_entries(
    rows: &mut Vec<Row>,
    entries: &[Entry],
    depth: usize,
    expanded: &BTreeSet<PathBuf>,
) {
    for entry in entries {
        let open = entry.kind == Kind::Directory && expanded.contains(&entry.path);
        rows.push(Row {
            key: RowKey::Entry(entry.path.clone()),
            kind: RowKind::Entry {
                path: entry.path.clone(),
                name: entry.name.clone(),
                kind: entry.kind,
                expanded: open,
            },
            depth,
        });
        if open {
            push_entries(rows, &entry.children, depth + 1, expanded);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::ScanOutcome;

    fn dir(path: &str, name: &str, children: Vec<Entry>) -> Entry {
        Entry {
            path: PathBuf::from(path),
            name: name.to_owned(),
            kind: Kind::Directory,
            children,
        }
    }

    fn file(path: &str, name: &str) -> Entry {
        Entry {
            path: PathBuf::from(path),
            name: name.to_owned(),
            kind: Kind::File,
            children: Vec::new(),
        }
    }

    #[test]
    fn sections_and_workspace_visibility_follow_collapse_state() {
        let root = PathBuf::from("ws");
        let entry = dir("ws/sub", "sub", vec![file("ws/sub/b.md", "b.md")]);
        let scanned = vec![(
            root.clone(),
            ScanOutcome {
                entries: vec![file("ws/a.md", "a.md"), entry],
                truncated: false,
            },
        )];
        let expanded = BTreeSet::from([root.clone(), PathBuf::from("ws/sub")]);

        let roots = std::slice::from_ref(&root);
        let rows = build_rows(roots, &scanned, &expanded, false);
        assert_eq!(rows.len(), 2, "collapsed library shows only section rows");
        assert!(matches!(rows[0].kind, RowKind::SectionHome));
        assert!(matches!(rows[1].kind, RowKind::SectionLibrary));

        let rows = build_rows(roots, &scanned, &expanded, true);
        // 顺序：主页 / 资料库 / 资料库条目 / 文件 a.md / 目录 sub / sub 下的 b.md
        assert_eq!(rows.len(), 6, "rows: {:?}", rows);
        assert!(
            matches!(&rows[2].kind, RowKind::Workspace { label, expanded, .. } if label == "ws" && *expanded)
        );
        assert_eq!(rows[2].depth, 1);
        match &rows[3].kind {
            RowKind::Entry {
                name,
                kind,
                expanded,
                ..
            } => {
                assert_eq!(name, "a.md");
                assert_eq!(*kind, Kind::File);
                assert!(!expanded);
            }
            other => panic!("expected a.md entry, got {other:?}"),
        }
        assert_eq!(rows[4].depth, 2);
        match &rows[4].kind {
            RowKind::Entry {
                name,
                kind,
                expanded,
                ..
            } => {
                assert_eq!(name, "sub");
                assert_eq!(*kind, Kind::Directory);
                assert!(expanded);
            }
            other => panic!("expected sub dir entry, got {other:?}"),
        }
        assert_eq!(rows[5].depth, 3);
    }

    #[test]
    fn empty_library_has_hint_row_and_collapsed_workspace_hides_children() {
        let rows = build_rows(&[], &[], &BTreeSet::new(), true);
        assert_eq!(rows.len(), 3);
        assert!(matches!(rows[2].kind, RowKind::LibraryEmpty));
        assert_eq!(rows[2].depth, 1);

        let root = PathBuf::from("ws");
        let scanned = vec![(
            root.clone(),
            ScanOutcome {
                entries: vec![file("ws/a.md", "a.md")],
                truncated: true,
            },
        )];
        let rows = build_rows(&[root], &scanned, &BTreeSet::new(), true);
        assert_eq!(rows.len(), 3, "collapsed workspace hides children");
        match &rows[2].kind {
            RowKind::Workspace {
                expanded,
                truncated,
                ..
            } => {
                assert!(!expanded);
                assert!(truncated);
            }
            other => panic!("expected workspace row, got {other:?}"),
        }
    }
}
