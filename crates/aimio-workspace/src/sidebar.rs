//! 侧栏可见行扁平化：分组头、资料库条目（一级文件夹）、扫描文件树、空态行。
//! 纯函数（不碰 UI），折叠的分组/工作区/目录子树不生成。

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::scan::{Entry, Kind, ScanOutcome, root_label};

/// 侧栏顶级分组（纯数据枚举；标题文案/图标映射在 app 的 UI 适配层）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SectionId {
    Library,
    #[default]
    Home,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RowKey {
    Section(SectionId),
    Workspace(PathBuf),
    Entry(PathBuf),
    LibraryEmpty,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowKind {
    SectionHome,
    SectionLibrary,
    LibraryEmpty,
    /// 格式全不选时的资料库空态提示（点击进设置「显示」分区）。
    LibraryFormatEmpty,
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
pub struct Row {
    pub key: RowKey,
    pub kind: RowKind,
    pub depth: usize,
    /// 祖先展开进度的乘积（1 = 完全展开）；折叠/展开动画期间用来压缩行高。
    pub scale: f32,
    /// 已展开的二级及更深目录祖先：(depth, 展开进度)，用于在左侧画发丝竖线。
    pub guides: Vec<(usize, f32)>,
}

fn open_share(
    path: &Path,
    expanded: &BTreeSet<PathBuf>,
    shown: &HashMap<PathBuf, f32>,
) -> (bool, f32) {
    let target = expanded.contains(path);
    let share = shown
        .get(path)
        .copied()
        .unwrap_or(if target { 1. } else { 0. })
        .clamp(0., 1.);
    (target, share)
}

pub fn build_rows(
    workspaces: &[PathBuf],
    scanned: &[(PathBuf, ScanOutcome)],
    expanded: &BTreeSet<PathBuf>,
    library_expanded: bool,
    library_share: f32,
    shown: &HashMap<PathBuf, f32>,
    formats_empty: bool,
) -> Vec<Row> {
    let mut rows = vec![
        Row {
            key: RowKey::Section(SectionId::Home),
            kind: RowKind::SectionHome,
            depth: 0,
            scale: 1.,
            guides: Vec::new(),
        },
        Row {
            key: RowKey::Section(SectionId::Library),
            kind: RowKind::SectionLibrary,
            depth: 0,
            scale: 1.,
            guides: Vec::new(),
        },
    ];
    let library_share = library_share.clamp(0., 1.);
    if !library_expanded && library_share <= 0.001 {
        return rows;
    }
    if workspaces.is_empty() {
        rows.push(Row {
            key: RowKey::LibraryEmpty,
            kind: RowKind::LibraryEmpty,
            depth: 1,
            scale: library_share,
            guides: Vec::new(),
        });
        return rows;
    }
    if formats_empty {
        rows.push(Row {
            key: RowKey::LibraryEmpty,
            kind: RowKind::LibraryFormatEmpty,
            depth: 1,
            scale: library_share,
            guides: Vec::new(),
        });
        return rows;
    }
    for root in workspaces {
        let outcome = scanned.iter().find(|(dir, _)| dir == root);
        let truncated = outcome.is_some_and(|(_, outcome)| outcome.truncated);
        let (open, share) = open_share(root, expanded, shown);
        rows.push(Row {
            key: RowKey::Workspace(root.clone()),
            kind: RowKind::Workspace {
                root: root.clone(),
                label: root_label(root),
                expanded: open,
                truncated,
            },
            depth: 1,
            scale: library_share,
            guides: Vec::new(),
        });
        if (open || share > 0.001)
            && let Some((_, outcome)) = outcome
        {
            let guides = [(1, share)];
            push_entries(
                &mut rows,
                &outcome.entries,
                2,
                expanded,
                shown,
                library_share * share,
                &guides,
            );
        }
    }
    rows
}

fn push_entries(
    rows: &mut Vec<Row>,
    entries: &[Entry],
    depth: usize,
    expanded: &BTreeSet<PathBuf>,
    shown: &HashMap<PathBuf, f32>,
    ancestor_scale: f32,
    guides: &[(usize, f32)],
) {
    for entry in entries {
        let is_dir = entry.kind == Kind::Directory;
        let (open, share) = if is_dir {
            open_share(&entry.path, expanded, shown)
        } else {
            (false, 0.)
        };
        rows.push(Row {
            key: RowKey::Entry(entry.path.clone()),
            kind: RowKind::Entry {
                path: entry.path.clone(),
                name: entry.name.clone(),
                kind: entry.kind,
                expanded: open,
            },
            depth,
            scale: ancestor_scale,
            guides: guides.to_vec(),
        });
        if is_dir && (open || share > 0.001) {
            let mut child_guides = guides.to_vec();
            if depth >= 1 {
                child_guides.push((depth, share));
            }
            push_entries(
                &mut *rows,
                &entry.children,
                depth + 1,
                expanded,
                shown,
                ancestor_scale * share,
                &child_guides,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::ScanOutcome;

    fn dir(path: &str, name: &str, children: Vec<Entry>) -> Entry {
        Entry {
            path: PathBuf::from(path),
            name: name.to_owned(),
            kind: Kind::Directory,
            children,
            modified: None,
            created: None,
            unloaded: false,
        }
    }

    fn file(path: &str, name: &str) -> Entry {
        Entry {
            path: PathBuf::from(path),
            name: name.to_owned(),
            kind: Kind::File,
            children: Vec::new(),
            modified: None,
            created: None,
            unloaded: false,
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
        let rows = build_rows(
            roots,
            &scanned,
            &expanded,
            false,
            0.,
            &HashMap::new(),
            false,
        );
        assert_eq!(rows.len(), 2, "collapsed library shows only section rows");
        assert!(matches!(rows[0].kind, RowKind::SectionHome));
        assert!(matches!(rows[1].kind, RowKind::SectionLibrary));

        let rows = build_rows(roots, &scanned, &expanded, true, 1., &HashMap::new(), false);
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
        let rows = build_rows(&[], &[], &BTreeSet::new(), true, 1., &HashMap::new(), false);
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
        let rows = build_rows(
            &[root],
            &scanned,
            &BTreeSet::new(),
            true,
            1.,
            &HashMap::new(),
            false,
        );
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

    #[test]
    fn closing_nodes_keep_children_scaled_and_carry_guides() {
        let root = PathBuf::from("ws");
        let sub = PathBuf::from("ws/sub");
        let scan = vec![(
            root.clone(),
            ScanOutcome {
                entries: vec![dir("ws/sub", "sub", vec![file("ws/sub/b.md", "b.md")])],
                truncated: false,
            },
        )];
        // sub 已收起但折叠动画进行到一半（share=0.5）：子行保留、行高压缩，并带 guide。
        let expanded = BTreeSet::from([root.clone()]);
        let shown = HashMap::from([(root.clone(), 1.), (sub.clone(), 0.5)]);
        let rows = build_rows(&[root], &scan, &expanded, true, 1., &shown, false);
        assert_eq!(rows.len(), 5, "rows: {rows:?}");
        let child = &rows[4];
        assert!(matches!(child.kind, RowKind::Entry { .. }));
        assert_eq!(child.depth, 3);
        assert!((child.scale - 0.5).abs() < 0.001);
        assert_eq!(child.guides, vec![(1, 1.), (2, 0.5)]);
    }

    #[test]
    fn empty_format_selection_shows_hint_row_instead_of_workspaces() {
        let root = PathBuf::from("ws");
        let scanned = vec![(
            root.clone(),
            ScanOutcome {
                entries: vec![file("ws/a.md", "a.md")],
                truncated: false,
            },
        )];
        let rows = build_rows(
            &[root],
            &scanned,
            &BTreeSet::new(),
            true,
            1.,
            &HashMap::new(),
            true,
        );
        assert_eq!(rows.len(), 3, "sections + format hint only");
        assert!(matches!(rows[2].kind, RowKind::LibraryFormatEmpty));
        assert_eq!(rows[2].depth, 1);

        // 资料库折叠时提示行同其他子项一起隐藏。
        let rows = build_rows(
            &[PathBuf::from("ws")],
            &scanned,
            &BTreeSet::new(),
            false,
            0.,
            &HashMap::new(),
            true,
        );
        assert_eq!(rows.len(), 2);
    }
}
