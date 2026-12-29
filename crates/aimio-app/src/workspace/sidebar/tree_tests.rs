use super::*;
use aimio_workspace::{Row, RowKey, RowKind};
use cpui::IconName;

#[test]
fn folder_icons_switch_to_open_when_expanded() {
    let (shown, selected) = (HashMap::new(), None);
    let ctx = PaintContext {
        shown: &shown,
        selected_path: &selected,
        library_context: false,
        home_selected: false,
        library_roots_selected: false,
        library_current: false,
        library_turn: 0.,
    };
    let path = PathBuf::from("dir");
    // 资料库列表的工作区行只是入口：固定 Folder 图标、无折叠三角。
    let ws = Row {
        key: RowKey::Workspace(path.clone()),
        kind: RowKind::Workspace {
            root: path.clone(),
            label: "dir".into(),
        },
        depth: 1,
        scale: 1.,
        guides: Vec::new(),
    };
    let ws_paint = paint_row(&ws, &ctx);
    assert_eq!(ws_paint.icon, Some(IconName::Folder));
    assert!(ws_paint.merge_turn.is_none());
    for expanded in [false, true] {
        let expected = Some(if expanded {
            IconName::FolderOpen
        } else {
            IconName::Folder
        });
        let dir = Row {
            key: RowKey::Entry(path.clone()),
            kind: RowKind::Entry {
                path: path.clone(),
                name: "dir".into(),
                kind: Kind::Directory,
                expanded,
            },
            depth: 2,
            scale: 1.,
            guides: Vec::new(),
        };
        assert_eq!(paint_row(&dir, &ctx).icon, expected);
    }
    let file = Row {
        key: RowKey::Entry(path.clone()),
        kind: RowKind::Entry {
            path,
            name: "a.md".into(),
            kind: Kind::File,
            expanded: false,
        },
        depth: 3,
        scale: 1.,
        guides: Vec::new(),
    };
    assert_eq!(paint_row(&file, &ctx).icon, Some(IconName::FileMarkdown));
}
