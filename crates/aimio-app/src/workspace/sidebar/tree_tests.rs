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
    for expanded in [false, true] {
        let expected = Some(if expanded {
            IconName::FolderOpen
        } else {
            IconName::Folder
        });
        let ws = Row {
            key: RowKey::Workspace(path.clone()),
            kind: RowKind::Workspace {
                root: path.clone(),
                label: "dir".into(),
                expanded,
                truncated: false,
            },
            depth: 1,
            scale: 1.,
            guides: Vec::new(),
        };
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
        assert_eq!(paint_row(&ws, &ctx).icon, expected);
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
