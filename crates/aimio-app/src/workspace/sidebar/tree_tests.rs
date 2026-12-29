use super::*;
use crate::workspace::Kind;
use crate::workspace::sidebar::paint::{PaintContext, RowBadge, paint_row};
use aimio_workspace::{Row, RowKey, RowKind};
use cpui::IconName;

#[test]
fn folder_icons_switch_to_open_when_expanded() {
    let (shown, selected) = (HashMap::new(), None);
    let path = PathBuf::from("dir");
    let dot = cpui::Color::hex(0x336699);
    let colors = vec![(path.clone(), dot)];
    let ctx = PaintContext {
        shown: &shown,
        selected_path: &selected,
        library_context: false,
        library_roots_selected: false,
        library_current: false,
        library_turn: 0.,
        workspace_colors: &colors,
        scanning: false,
    };
    // 资料库列表的工作区行只是入口：彩色小圆点、无折叠三角（Q-233）。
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
    assert!(ws_paint.icon.is_none());
    assert!(matches!(&ws_paint.badge, Some(RowBadge::Dot(color)) if *color == dot));
    assert!(ws_paint.merge_turn.is_none());
    assert!(!ws_paint.pill, "资料库工作区行仍是整行高亮");
    // 工作区详情首行：首字母圆角彩色标（同色）+ 行尾下拉箭头。
    let detail = Row {
        key: RowKey::Workspace(path.clone()),
        kind: RowKind::WorkspaceDetailRoot {
            root: path.clone(),
            label: "dir".into(),
            truncated: false,
        },
        depth: 1,
        scale: 1.,
        guides: Vec::new(),
    };
    let detail_paint = paint_row(&detail, &ctx);
    assert!(detail_paint.icon.is_none());
    assert!(matches!(
        &detail_paint.badge,
        Some(RowBadge::Initial { text, color }) if text == "D" && *color == dot
    ));
    assert_eq!(detail_paint.trailing, Some(IconName::ChevronDown));
    assert!(detail_paint.pill, "详情首行胶囊宽度按名字测量（Q-234）");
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
