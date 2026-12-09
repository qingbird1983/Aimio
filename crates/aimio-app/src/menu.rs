//! 行与卡片的右键菜单（Q-051 / Q-052）。
//!
//! 三类目标（工作区根 / 文件夹 / 文档）× 四个入口（侧栏右键、侧栏「…」、宫格卡右键、
//! 宫格卡「…」）共用**一份**菜单定义：一个 [`RowMenu`] 状态 + 一个纯函数
//! [`menu_items`]。右键与「…」只差锚点——前者在指针处（`TopLeft`），后者挂在按钮下方，
//! 下方不够高时向上翻（[`menu_origin`]）。
//!
//! 菜单项只放真的能执行的动作：不满足条件的项不生成，而不是画灰（standards/10 §2）——
//! 唯一例外是「翻译这篇」，没有 provider 时画灰，与顶栏翻译按钮一致。
//!
//! 浮层走 `deferred(anchored().snap_to_window_with_margin(8))`（quiet-md 验证过的形态）：
//! 点外、`Esc`、点任一项、再点同一个「…」都会关闭。

use std::path::{Path, PathBuf};

use aimio_i18n::Text;
use gpui_kit::actions;
use gpui_kit::assets::IconName;
use gpui_kit::gpui::{
    Anchor, Context, FocusHandle, Focusable as _, Pixels, Point, SharedString, Window,
};

use crate::app::App;
use crate::document::Document;

actions!([DismissMenu]);

/// 菜单作用于什么。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MenuTarget {
    /// 侧栏的工作区根行。
    Workspace(PathBuf),
    /// 侧栏目录行 / 宫格文件夹卡。
    Folder(PathBuf),
    /// 侧栏文档行 / 宫格文档卡。
    Document(PathBuf),
}

/// 打开中的菜单：目标 + 锚点，以及它由哪个「…」打开（`None` = 右键）。
#[derive(Clone, Debug)]
pub(crate) struct RowMenu {
    pub(crate) target: MenuTarget,
    pub(crate) origin: Point<Pixels>,
    pub(crate) corner: Anchor,
    pub(crate) from: Option<SharedString>,
    /// `true`：只显示「新建文档 / 新建文件夹」（文件夹行的「+」）。
    pub(crate) new_only: bool,
}

/// 菜单动作。导航类在这里执行；碰磁盘的委托给 `file_ops.rs`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MenuAction {
    OpenInGallery(PathBuf),
    Rescan,
    Reveal(PathBuf),
    CopyPath(PathBuf),
    RemoveWorkspace(PathBuf),
    OpenDocument(PathBuf),
    TranslateCurrent,
    ExportTranslationTo,
    SaveAs,
    NewDocument(PathBuf),
    NewFolder(PathBuf),
    Rename(PathBuf),
    Duplicate(PathBuf),
    MoveTo(PathBuf),
    Delete(PathBuf),
}

#[derive(Clone, Debug)]
pub(crate) struct MenuEntry {
    pub(crate) action: MenuAction,
    pub(crate) label: Text,
    pub(crate) icon: IconName,
    pub(crate) enabled: bool,
    pub(crate) danger: bool,
    pub(crate) divider_after: bool,
    /// 有快捷键的动作填 shortcuts::DEFS 的 id（菜单行尾画键帽）。
    pub(crate) shortcut: Option<&'static str>,
}

/// 决定项集合的少数事实（其余都从目标路径得出）——纯数据，单测不需要窗口。
pub(crate) struct MenuState {
    pub(crate) current_document: Option<PathBuf>,
    pub(crate) units_ready: bool,
    pub(crate) has_provider: bool,
    /// 工作区根 + 所有子目录的数量（0 = 没有工作区）。
    pub(crate) dir_count: usize,
    pub(crate) workspace_count: usize,
}

/// 菜单的界面状态：打开中的菜单、「…」按钮的最近 bounds、菜单自己的焦点（`Esc`）。
pub(crate) struct MenuUi {
    pub(crate) menu: Option<RowMenu>,
    /// 最近悬停的行（侧栏「…」按它加深）。
    pub(crate) hovered_row: Option<SharedString>,
    /// 最近一次打开菜单的时刻：抑制「点『…』的那一次 click」再去打开文档 / 目录。
    pub(crate) opened: Option<std::time::Instant>,
    pub(crate) focus: FocusHandle,
}

impl MenuUi {
    pub(crate) fn new(cx: &mut Context<App>) -> Self {
        Self {
            menu: None,
            hovered_row: None,
            opened: None,
            focus: cx.focus_handle(),
        }
    }
}

/// 菜单项集合：三类目标三套，同类型在侧栏与宫格完全一致。
///
/// `new_only` 为真时只给「新建文档 / 新建文件夹」（文件夹行 / 卡上的「+」）。
pub(crate) fn menu_items(target: &MenuTarget, state: &MenuState, new_only: bool) -> Vec<MenuEntry> {
    if new_only {
        let dir = match target {
            MenuTarget::Workspace(path) | MenuTarget::Folder(path) => path.clone(),
            // 文档没有「新建」；调用方不会走到这里，防御性退回目录本身。
            MenuTarget::Document(path) => path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| path.clone()),
        };
        return vec![
            item(
                MenuAction::NewDocument(dir.clone()),
                Text::MenuNewDocument,
                IconName::FilePlus,
            ),
            item(
                MenuAction::NewFolder(dir),
                Text::MenuNewFolder,
                IconName::FolderPlus,
            ),
        ];
    }
    let mut items = Vec::new();
    let divider = |items: &mut Vec<MenuEntry>| {
        if let Some(last) = items.last_mut() {
            last.divider_after = true;
        }
    };
    match target {
        MenuTarget::Workspace(root) => {
            items.push(item(
                MenuAction::OpenInGallery(root.clone()),
                Text::MenuOpenInGallery,
                IconName::FolderOpen,
            ));
            items.push(item(
                MenuAction::Rescan,
                Text::MenuRefresh,
                IconName::RefreshCw,
            ));
            items.push(item(
                MenuAction::NewDocument(root.clone()),
                Text::MenuNewDocument,
                IconName::FilePlus,
            ));
            items.push(item(
                MenuAction::NewFolder(root.clone()),
                Text::MenuNewFolder,
                IconName::FolderPlus,
            ));
            divider(&mut items);
            items.push(item(
                MenuAction::Reveal(root.clone()),
                Text::MenuReveal,
                IconName::ExternalLink,
            ));
            items.push(item(
                MenuAction::CopyPath(root.clone()),
                Text::MenuCopyPath,
                IconName::Copy,
            ));
            divider(&mut items);
            items.push(MenuEntry {
                enabled: state.workspace_count >= 1,
                ..item(
                    MenuAction::RemoveWorkspace(root.clone()),
                    Text::MenuRemoveWorkspace,
                    IconName::X,
                )
            });
        }
        MenuTarget::Folder(path) => {
            items.push(item(
                MenuAction::OpenInGallery(path.clone()),
                Text::MenuOpenInGallery,
                IconName::FolderOpen,
            ));
            // 子目录不提供「刷新」：rescan 是全工作区重扫，点了整棵树跳动；
            // 目录内容的变化（新建 / 删除）本来就会触发重扫，这个入口没有独立价值。
            items.push(item(
                MenuAction::NewDocument(path.clone()),
                Text::MenuNewDocument,
                IconName::FilePlus,
            ));
            items.push(item(
                MenuAction::NewFolder(path.clone()),
                Text::MenuNewFolder,
                IconName::FolderPlus,
            ));
            divider(&mut items);
            items.push(item(
                MenuAction::Rename(path.clone()),
                Text::MenuRename,
                IconName::PencilLine,
            ));
            if state.dir_count > 1 {
                items.push(item(
                    MenuAction::MoveTo(path.clone()),
                    Text::MenuMoveTo,
                    IconName::FolderInput,
                ));
            }
            divider(&mut items);
            items.push(item(
                MenuAction::Reveal(path.clone()),
                Text::MenuReveal,
                IconName::ExternalLink,
            ));
            items.push(item(
                MenuAction::CopyPath(path.clone()),
                Text::MenuCopyPath,
                IconName::Copy,
            ));
            divider(&mut items);
            items.push(MenuEntry {
                danger: true,
                ..item(
                    MenuAction::Delete(path.clone()),
                    Text::MenuDelete,
                    IconName::Trash,
                )
            });
        }
        MenuTarget::Document(path) => {
            let current = state.current_document.as_deref() == Some(path.as_path());
            if current {
                items.push(MenuEntry {
                    enabled: state.has_provider,
                    shortcut: Some("translate"),
                    ..item(
                        MenuAction::TranslateCurrent,
                        Text::MenuTranslateDocument,
                        IconName::Languages,
                    )
                });
                if state.units_ready {
                    items.push(item(
                        MenuAction::ExportTranslationTo,
                        Text::ExportTranslation,
                        IconName::Download,
                    ));
                }
                items.push(item_with_shortcut(
                    MenuAction::SaveAs,
                    Text::SaveAs,
                    IconName::SavePlus,
                    "save_as",
                ));
            } else {
                items.push(item(
                    MenuAction::OpenDocument(path.clone()),
                    Text::MenuOpen,
                    IconName::FileText,
                ));
            }
            divider(&mut items);
            items.push(item(
                MenuAction::Rename(path.clone()),
                Text::MenuRename,
                IconName::PencilLine,
            ));
            items.push(item(
                MenuAction::Duplicate(path.clone()),
                Text::MenuDuplicate,
                IconName::Copy,
            ));
            if state.dir_count >= 1 {
                items.push(item(
                    MenuAction::MoveTo(path.clone()),
                    Text::MenuMoveTo,
                    IconName::FolderInput,
                ));
            }
            divider(&mut items);
            items.push(item(
                MenuAction::Reveal(path.clone()),
                Text::MenuReveal,
                IconName::ExternalLink,
            ));
            items.push(item(
                MenuAction::CopyPath(path.clone()),
                Text::MenuCopyPath,
                IconName::Copy,
            ));
            divider(&mut items);
            items.push(MenuEntry {
                danger: true,
                ..item(
                    MenuAction::Delete(path.clone()),
                    Text::MenuDelete,
                    IconName::Trash,
                )
            });
        }
    }
    items
}

fn item(action: MenuAction, label: Text, icon: IconName) -> MenuEntry {
    MenuEntry {
        action,
        label,
        icon,
        enabled: true,
        danger: false,
        divider_after: false,
        shortcut: None,
    }
}

/// 带快捷键的条目。
fn item_with_shortcut(
    action: MenuAction,
    label: Text,
    icon: IconName,
    shortcut: &'static str,
) -> MenuEntry {
    MenuEntry {
        shortcut: Some(shortcut),
        ..item(action, label, icon)
    }
}

/// 路径前缀映射：`path` 是 `from` 本身或它的子孙 → 换到 `to` 下；无关返回 `None`。
///
/// 改名 / 移动 / 删除共用（Q-052 §5.6）：三类操作的状态同步是同一件事，
/// 各写一套必然漏。`Path::strip_prefix` 按组件比较，不会把 `a\bc` 误判成 `a\b` 的子孙。
pub(crate) fn map_path(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;
    if rest.as_os_str().is_empty() {
        Some(to.to_path_buf())
    } else {
        Some(to.join(rest))
    }
}

impl App {
    /// 当前菜单是否由这个「…」打开（按钮据此保持高亮）。
    pub(crate) fn menu_open_from(&self, id: &str) -> bool {
        self.menu_ui
            .menu
            .as_ref()
            .and_then(|menu| menu.from.as_deref())
            .is_some_and(|from| from == id)
    }

    /// 侧栏行悬停：行尾「…」按它加深（与目录三角用的 `hovered_dir` 同一套模式）。
    pub(crate) fn hover_row(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        let current = self.menu_ui.hovered_row.as_deref();
        if on {
            if current == Some(id) {
                return;
            }
            self.menu_ui.hovered_row = Some(id.into());
        } else {
            if current != Some(id) {
                return;
            }
            self.menu_ui.hovered_row = None;
        }
        cx.notify();
    }

    /// 这一行的「…」现在是否显示：悬停在该行，或菜单正由它打开。
    pub(crate) fn row_menu_visible(&self, id: &str) -> bool {
        self.menu_open_from(id) || self.menu_ui.hovered_row.as_deref() == Some(id)
    }

    /// 在指针处展开菜单（右键与行尾「…」同一路径）；`from` 让对应的「…」保持高亮。
    pub(crate) fn open_menu_at(
        &mut self,
        target: MenuTarget,
        at: Point<Pixels>,
        from: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_menu(target, at, from, false, window, cx);
    }

    /// 文件夹行 / 卡上的「+」：只开「新建文档 / 新建文件夹」两项。
    pub(crate) fn open_new_menu_at(
        &mut self,
        target: MenuTarget,
        at: Point<Pixels>,
        from: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_menu(target, at, from, true, window, cx);
    }

    fn open_menu(
        &mut self,
        target: MenuTarget,
        at: Point<Pixels>,
        from: Option<SharedString>,
        new_only: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu_ui.menu = Some(RowMenu {
            target,
            origin: at,
            corner: Anchor::TopLeft,
            from,
            new_only,
        });
        self.menu_ui.opened = Some(std::time::Instant::now());
        window.focus(&self.menu_ui.focus, cx);
        cx.notify();
    }

    /// 这一次点击是不是刚用来打开菜单的那一下（侧栏行 / 宫格卡据此跳过自己的打开动作）。
    pub(crate) fn menu_just_opened(&self) -> bool {
        self.menu_ui
            .opened
            .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(300))
    }

    /// 关闭菜单并把焦点还给编辑器（菜单打开时焦点在菜单上，才能接 `Esc`）。
    pub(crate) fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu_ui.menu.take().is_some() {
            if matches!(self.document, Document::Loaded { .. }) {
                self.editor_state.focus_handle(cx).focus(window, cx);
            }
            cx.notify();
        }
    }

    pub(crate) fn menu_state(&self) -> MenuState {
        MenuState {
            current_document: self.document_path.clone(),
            units_ready: self.units_ready,
            has_provider: self.provider.is_some(),
            dir_count: self.dir_count(),
            workspace_count: self.workspaces.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(current: Option<&str>, dirs: usize) -> MenuState {
        MenuState {
            current_document: current.map(PathBuf::from),
            units_ready: true,
            has_provider: false,
            dir_count: dirs,
            workspace_count: 2,
        }
    }

    fn actions(items: &[MenuEntry]) -> Vec<MenuAction> {
        items.iter().map(|entry| entry.action.clone()).collect()
    }

    #[test]
    fn workspace_menu_offers_gallery_new_and_removal() {
        let items = menu_items(
            &MenuTarget::Workspace(PathBuf::from("C:/work")),
            &state(None, 0),
            false,
        );
        let actions = actions(&items);
        assert!(actions.contains(&MenuAction::OpenInGallery(PathBuf::from("C:/work"))));
        assert!(actions.contains(&MenuAction::NewDocument(PathBuf::from("C:/work"))));
        assert!(actions.contains(&MenuAction::RemoveWorkspace(PathBuf::from("C:/work"))));
        assert!(!actions.contains(&MenuAction::TranslateCurrent));
        assert!(items.iter().any(|entry| entry.divider_after));
    }

    #[test]
    fn folder_and_document_menus_differ() {
        let folder = menu_items(
            &MenuTarget::Folder(PathBuf::from("C:/work/docs")),
            &state(None, 3),
            false,
        );
        let document = menu_items(
            &MenuTarget::Document(PathBuf::from("C:/work/docs/a.md")),
            &state(Some("C:/work/docs/a.md"), 3),
            false,
        );
        let folder_actions = actions(&folder);
        let document_actions = actions(&document);
        assert!(folder_actions.contains(&MenuAction::NewFolder(PathBuf::from("C:/work/docs"))));
        // 子目录不提供「刷新」：全量重扫会让树乱跳（Q-052 反馈）。
        assert!(!folder_actions.contains(&MenuAction::Rescan));
        assert!(!folder_actions.contains(&MenuAction::Duplicate(PathBuf::from("C:/work/docs"))));
        assert!(
            !document_actions.contains(&MenuAction::NewDocument(PathBuf::from("C:/work/docs")))
        );
        assert!(document_actions.contains(&MenuAction::TranslateCurrent));
        assert!(
            document_actions.contains(&MenuAction::Duplicate(PathBuf::from("C:/work/docs/a.md")))
        );
        assert!(document.iter().any(|entry| entry.danger));
        assert!(folder.iter().any(|entry| entry.danger));
    }

    #[test]
    fn document_menu_offers_open_when_not_current() {
        let items = menu_items(
            &MenuTarget::Document(PathBuf::from("C:/work/b.md")),
            &state(Some("C:/work/a.md"), 0),
            false,
        );
        let actions = actions(&items);
        assert!(actions.contains(&MenuAction::OpenDocument(PathBuf::from("C:/work/b.md"))));
        assert!(!actions.contains(&MenuAction::TranslateCurrent));
        assert!(!actions.contains(&MenuAction::SaveAs));
    }

    #[test]
    fn move_hidden_when_there_is_no_target() {
        let items = menu_items(
            &MenuTarget::Document(PathBuf::from("C:/work/a.md")),
            &state(Some("C:/work/a.md"), 0),
            false,
        );
        assert!(
            !actions(&items)
                .iter()
                .any(|action| matches!(action, MenuAction::MoveTo(_)))
        );
    }

    #[test]
    fn disabled_translate_stays_visible_for_discoverability() {
        let mut state = state(Some("C:/work/a.md"), 0);
        state.has_provider = false;
        let items = menu_items(
            &MenuTarget::Document(PathBuf::from("C:/work/a.md")),
            &state,
            false,
        );
        let translate = items
            .iter()
            .find(|entry| entry.action == MenuAction::TranslateCurrent)
            .expect("translate entry");
        assert!(!translate.enabled);
    }

    #[test]
    fn new_menu_only_offers_generation() {
        let items = menu_items(
            &MenuTarget::Folder(PathBuf::from("C:/work/docs")),
            &state(None, 3),
            true,
        );
        let actions = actions(&items);
        assert_eq!(
            actions,
            vec![
                MenuAction::NewDocument(PathBuf::from("C:/work/docs")),
                MenuAction::NewFolder(PathBuf::from("C:/work/docs")),
            ]
        );
    }

    #[test]
    fn map_path_rewrites_only_the_prefix() {
        let from = Path::new("C:/work/docs");
        let to = Path::new("C:/work/notes");
        assert_eq!(
            map_path(Path::new("C:/work/docs"), from, to),
            Some(PathBuf::from("C:/work/notes"))
        );
        assert_eq!(
            map_path(Path::new("C:/work/docs/a.md"), from, to),
            Some(PathBuf::from("C:/work/notes/a.md"))
        );
        assert_eq!(map_path(Path::new("C:/work/docs2/a.md"), from, to), None);
        assert_eq!(map_path(Path::new("C:/other/a.md"), from, to), None);
    }
}
