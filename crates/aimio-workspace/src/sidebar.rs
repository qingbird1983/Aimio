//! 侧栏可见行扁平化：分组头、资料库工作区名列表（无文件树）、工作区详情页文件树、空态行。
//! 纯函数（不碰 UI）：普通资料库展开后只列工作区名；文件树只在工作区详情页左栏生成。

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
    SectionLibrary,
    LibraryEmpty,
    /// 格式全不选时的资料库空态提示（点击进设置「显示」分区）。
    LibraryFormatEmpty,
    /// 资料库列表里的一项工作区：只显示工作区名，点击进入该工作区详情页（无文件树/无折叠）。
    Workspace {
        root: PathBuf,
        label: String,
    },
    /// 工作区详情页左栏首行：当前工作区名，不折叠，下面直接铺开根目录条目。
    WorkspaceDetailRoot {
        root: PathBuf,
        label: String,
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
    library_expanded: bool,
    library_share: f32,
    formats_empty: bool,
) -> Vec<Row> {
    // 主页入口移到左上按钮组；侧栏分区列表只剩「资料库」。
    let mut rows = vec![Row {
        key: RowKey::Section(SectionId::Library),
        kind: RowKind::SectionLibrary,
        depth: 0,
        scale: 1.,
        guides: Vec::new(),
    }];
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
        // 只列工作区名（点击进详情页）；文件树不在此生成。
        rows.push(Row {
            key: RowKey::Workspace(root.clone()),
            kind: RowKind::Workspace {
                root: root.clone(),
                label: root_label(root),
            },
            depth: 1,
            scale: library_share,
            guides: Vec::new(),
        });
    }
    rows
}

/// 工作区详情页侧栏行：无主页/资料库分区头；首行当前工作区名不可折叠，
/// 根目录条目强制铺开（不依赖 `expanded` 里的根），子目录仍按 `expanded` 展开/收叠。
pub fn build_workspace_detail_rows(
    root: &Path,
    scanned: &[(PathBuf, ScanOutcome)],
    expanded: &BTreeSet<PathBuf>,
    shown: &HashMap<PathBuf, f32>,
    formats_empty: bool,
) -> Vec<Row> {
    let outcome = scanned.iter().find(|(dir, _)| dir == root);
    let truncated = outcome.is_some_and(|(_, outcome)| outcome.truncated);
    let mut rows = vec![Row {
        key: RowKey::Workspace(root.to_path_buf()),
        kind: RowKind::WorkspaceDetailRoot {
            root: root.to_path_buf(),
            label: root_label(root),
            truncated,
        },
        depth: 1,
        scale: 1.,
        guides: Vec::new(),
    }];
    if formats_empty {
        rows.push(Row {
            key: RowKey::LibraryEmpty,
            kind: RowKind::LibraryFormatEmpty,
            depth: 1,
            scale: 1.,
            guides: Vec::new(),
        });
        return rows;
    }
    if let Some((_, outcome)) = outcome {
        // 根目录条目与工作区名同列不缩进、根层无引导竖线；子目录起按层缩进。
        push_entries(&mut rows, &outcome.entries, 1, expanded, shown, 1., &[]);
    }
    rows
}

/// 侧栏分区拆分（Q-237）：固定行不随列表滚动，滚动只发生在 `scroll` 行列表容器内。
#[derive(Clone, Debug)]
pub struct SidebarSections {
    /// 固定区行：根视图 = 「资料库」分组头；详情视图 = 当前工作区根行。None = 无固定行。
    pub fixed: Option<Row>,
    /// 滚动区行：工作区列表 / 文件树条目 / 空态行。
    pub scroll: Vec<Row>,
}

/// 首行若为固定类行（`SectionLibrary` / `WorkspaceDetailRoot`）则拆出固定区，其余全进滚动区。
/// 首行不是固定类行时整段保持滚动（防御式：行序异常不吞行）。
pub fn split_sections(mut rows: Vec<Row>) -> SidebarSections {
    let fixed = if rows.first().is_some_and(|row| {
        matches!(
            row.kind,
            RowKind::SectionLibrary | RowKind::WorkspaceDetailRoot { .. }
        )
    }) {
        Some(rows.remove(0))
    } else {
        None
    };
    SidebarSections {
        fixed,
        scroll: rows,
    }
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

    #[test]
    fn split_sections_moves_leading_fixed_row_out_of_the_scroll_list() {
        // 根视图:资料库分组头固定,工作区行进滚动区。
        let roots = [PathBuf::from("ws-a"), PathBuf::from("ws-b")];
        let sections = split_sections(build_rows(&roots, true, 1., false));
        assert!(matches!(
            sections.fixed.as_ref().map(|row| &row.kind),
            Some(RowKind::SectionLibrary)
        ));
        assert_eq!(sections.scroll.len(), 2);
        assert!(
            sections
                .scroll
                .iter()
                .all(|row| matches!(row.kind, RowKind::Workspace { .. }))
        );

        // 折叠态:只剩分组头,滚动区为空。
        let sections = split_sections(build_rows(&roots, false, 0., false));
        assert!(sections.fixed.is_some());
        assert!(sections.scroll.is_empty());

        // 详情视图:工作区根行固定,文件树条目进滚动区。
        let scan = vec![(
            PathBuf::from("ws"),
            ScanOutcome {
                entries: vec![dir("ws/sub", "sub", vec![file("ws/sub/a.md", "a.md")])],
                truncated: false,
            },
        )];
        let sections = split_sections(build_workspace_detail_rows(
            Path::new("ws"),
            &scan,
            &BTreeSet::new(),
            &HashMap::new(),
            false,
        ));
        assert!(matches!(
            sections.fixed.as_ref().map(|row| &row.kind),
            Some(RowKind::WorkspaceDetailRoot { .. })
        ));
        assert!(!sections.scroll.is_empty());
        assert!(
            sections
                .scroll
                .iter()
                .all(|row| !matches!(row.kind, RowKind::WorkspaceDetailRoot { .. }))
        );
    }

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
    fn library_lists_workspace_names_without_file_tree() {
        let roots = [PathBuf::from("ws-a"), PathBuf::from("ws-b")];
        let rows = build_rows(&roots, false, 0., false);
        assert_eq!(
            rows.len(),
            1,
            "collapsed library shows only the library section row"
        );
        assert!(matches!(rows[0].kind, RowKind::SectionLibrary));

        let rows = build_rows(&roots, true, 1., false);
        assert_eq!(rows.len(), 3, "rows: {rows:?}");
        assert!(matches!(&rows[1].kind, RowKind::Workspace { label, .. } if label == "ws-a"));
        assert!(matches!(&rows[2].kind, RowKind::Workspace { label, .. } if label == "ws-b"));
        assert_eq!(rows[1].depth, 1);
        assert!(
            rows.iter()
                .all(|row| !matches!(row.kind, RowKind::Entry { .. })),
            "library list must not contain file tree rows"
        );
    }

    #[test]
    fn empty_library_has_hint_row_and_workspace_list_has_no_children() {
        let rows = build_rows(&[], true, 1., false);
        assert_eq!(rows.len(), 2);
        assert!(matches!(rows[1].kind, RowKind::LibraryEmpty));
        assert_eq!(rows[1].depth, 1);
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
        let shown = HashMap::from([(sub.clone(), 0.5)]);
        let rows = build_workspace_detail_rows(&root, &scan, &BTreeSet::new(), &shown, false);
        assert_eq!(rows.len(), 3, "rows: {rows:?}");
        let child = &rows[2];
        assert!(matches!(child.kind, RowKind::Entry { .. }));
        assert_eq!(child.depth, 2);
        assert!((child.scale - 0.5).abs() < 0.001);
        assert_eq!(child.guides, vec![(1, 0.5)]);
    }

    #[test]
    fn workspace_detail_rows_hide_sections_and_force_root_open() {
        let root = PathBuf::from("ws");
        let sub = PathBuf::from("ws/sub");
        let scan = vec![(
            root.clone(),
            ScanOutcome {
                entries: vec![
                    file("ws/a.md", "a.md"),
                    dir("ws/sub", "sub", vec![file("ws/sub/b.md", "b.md")]),
                ],
                truncated: false,
            },
        )];
        let rows =
            build_workspace_detail_rows(&root, &scan, &BTreeSet::new(), &HashMap::new(), false);
        // 首行工作区名（不可折叠）+ 根目录条目直接铺开；无主页/资料库分区头。
        assert_eq!(rows.len(), 3, "rows: {rows:?}");
        assert!(matches!(
            &rows[0].kind,
            RowKind::WorkspaceDetailRoot { label, .. } if label == "ws"
        ));
        assert_eq!(rows[0].depth, 1);
        assert!(matches!(&rows[1].kind, RowKind::Entry { name, .. } if name == "a.md"));
        assert!(
            rows[1].guides.is_empty(),
            "root entries align with the workspace name and carry no guide line"
        );
        assert_eq!(rows[1].depth, 1);
        assert!(matches!(
            &rows[2].kind,
            RowKind::Entry { name, kind: Kind::Directory, expanded: false, .. } if name == "sub"
        ));
        assert_eq!(rows[2].depth, 1);
        assert!(
            !rows
                .iter()
                .any(|row| matches!(row.kind, RowKind::SectionLibrary))
        );

        // 子目录按 expanded 展开/收叠。
        let expanded = BTreeSet::from([sub.clone()]);
        let rows = build_workspace_detail_rows(&root, &scan, &expanded, &HashMap::new(), false);
        assert_eq!(rows.len(), 4, "rows: {rows:?}");
        assert!(matches!(&rows[3].kind, RowKind::Entry { name, .. } if name == "b.md"));
        assert_eq!(rows[3].depth, 2, "subdirectory children indent one level");
        assert_eq!(rows[3].guides, vec![(1, 1.)]);
    }

    #[test]
    fn workspace_detail_rows_show_format_hint_when_formats_are_empty() {
        let root = PathBuf::from("ws");
        let scan = vec![(
            root.clone(),
            ScanOutcome {
                entries: vec![file("ws/a.md", "a.md")],
                truncated: true,
            },
        )];
        let rows =
            build_workspace_detail_rows(&root, &scan, &BTreeSet::new(), &HashMap::new(), true);
        assert_eq!(rows.len(), 2);
        assert!(matches!(
            &rows[0].kind,
            RowKind::WorkspaceDetailRoot {
                truncated: true,
                ..
            }
        ));
        assert!(matches!(&rows[1].kind, RowKind::LibraryFormatEmpty));
    }

    #[test]
    fn empty_format_selection_shows_hint_row_instead_of_workspaces() {
        let root = PathBuf::from("ws");
        let rows = build_rows(std::slice::from_ref(&root), true, 1., true);
        assert_eq!(rows.len(), 2, "section + format hint only");
        assert!(matches!(rows[1].kind, RowKind::LibraryFormatEmpty));
        assert_eq!(rows[1].depth, 1);

        // 资料库折叠时提示行同其他子项一起隐藏。
        let rows = build_rows(&[root], false, 0., true);
        assert_eq!(rows.len(), 1);
    }
}
