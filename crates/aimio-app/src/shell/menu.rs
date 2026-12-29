//! 行与卡片的右键菜单(Q-051 / Q-052)。
//!
//! 三类目标(工作区根 / 文件夹 / 文档)× 多个入口(侧栏右键;宫格卡随 M6)共用**一份**
//! 菜单定义:纯函数 [`menu_items`]。菜单项只放真的能执行的动作:不满足条件的项不生成,
//! 而不是画灰(standards/10 §2)。
//!
//! 与原版的差异:`TranslateCurrent` / `ExportTranslationTo` / `SaveAs` 随 M3(翻译)与
//! M6(宫格)落位再加,避免生成画灰项;「在宫格中打开」已移除(宫格用侧栏树与面包屑进入)。

use std::path::PathBuf;

use cpui::IconName;

/// 菜单作用于什么。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MenuTarget {
    /// 侧栏的工作区根行。
    Workspace(PathBuf),
    /// 侧栏目录行。
    Folder(PathBuf),
    /// 侧栏文档行。
    Document(PathBuf),
}

/// 菜单从哪里打开(Q-188):决定「定位到侧栏」是否生成——侧栏行自己已在侧栏,
/// 不显示该项;宫格卡片/列表行/顶栏菜单都显示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuOrigin {
    /// 侧栏树行右键。
    SidebarRow,
    /// 宫格卡片(右键与「⋯」)。
    Gallery,
    /// 列表行(右键与「⋯」;含资料库根视图工作区行)。
    List,
    /// 顶栏当前目录菜单。
    TitleBar,
}

/// 菜单动作。导航类在 `menu_actions` 执行;碰磁盘的委托 `file_ops`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MenuAction {
    /// 工作区刷新：只重扫该工作区根并合并回填（Q-236；原为全局重扫）。
    Rescan(PathBuf),
    Reveal(PathBuf),
    /// 在侧栏中显示(Q-188):展开侧栏面板与资料库分组、展开祖先链、选中并滚动到目标。
    RevealInSidebar(PathBuf),
    CopyPath(PathBuf),
    RemoveWorkspace(PathBuf),
    NewDocument(PathBuf),
    NewFolder(PathBuf),
    Rename(PathBuf),
    Duplicate(PathBuf),
    MoveTo(PathBuf),
    Delete(PathBuf),
}

/// 一条菜单项(纯数据;渲染层按 icon / danger / divider 组装)。
#[derive(Clone)]
pub(crate) struct MenuEntry {
    pub(crate) action: MenuAction,
    pub(crate) label: &'static str,
    pub(crate) icon: IconName,
    pub(crate) enabled: bool,
    pub(crate) danger: bool,
    /// 该项之后画分隔线(原版 divider_after 口径)。
    pub(crate) divider_after: bool,
    /// 该项的快捷键(动作 id;渲染时按配置解析,右侧淡色显示)。
    pub(crate) shortcut: Option<&'static str>,
}

/// 决定项集合的少数事实(其余都从目标路径得出)——纯数据,单测不需要窗口。
pub(crate) struct MenuState {
    /// 工作区根 + 所有子目录的数量(0 = 没有工作区)。
    pub(crate) dir_count: usize,
}

fn item(action: MenuAction, label: &'static str, icon: IconName) -> MenuEntry {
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

/// 菜单项集合:三类目标三套,同一类型在侧栏与宫格完全一致(M6 接宫格入口)。
/// 「定位到侧栏」(Q-188)只对非 `SidebarRow` 来源生成(ADR-0018)。
pub(crate) fn menu_items(
    target: &MenuTarget,
    state: &MenuState,
    origin: MenuOrigin,
) -> Vec<MenuEntry> {
    let mut items = Vec::new();
    let divider = |items: &mut Vec<MenuEntry>| {
        if let Some(last) = items.last_mut() {
            last.divider_after = true;
        }
    };
    // 「在侧栏中显示」(Q-188):紧跟资源管理器定位,同组。
    let reveal_in_sidebar = |items: &mut Vec<MenuEntry>, path: &PathBuf| {
        if origin != MenuOrigin::SidebarRow {
            items.push(item(
                MenuAction::RevealInSidebar(path.clone()),
                "workspace-reveal-sidebar",
                IconName::Locate,
            ));
        }
    };
    match target {
        MenuTarget::Workspace(root) => {
            items.push(item(
                MenuAction::Rescan(root.clone()),
                "workspace-refresh",
                IconName::Refresh,
            ));
            items.push(MenuEntry {
                shortcut: Some("new-document"),
                ..item(
                    MenuAction::NewDocument(root.clone()),
                    "workspace-new-document",
                    IconName::FilePlus,
                )
            });
            items.push(item(
                MenuAction::NewFolder(root.clone()),
                "workspace-new-folder",
                IconName::FolderPlus,
            ));
            divider(&mut items);
            items.push(item(
                MenuAction::Reveal(root.clone()),
                "workspace-reveal",
                IconName::ExternalLink,
            ));
            reveal_in_sidebar(&mut items, root);
            items.push(item(
                MenuAction::CopyPath(root.clone()),
                "workspace-copy-path",
                IconName::Copy,
            ));
            divider(&mut items);
            items.push(item(
                MenuAction::RemoveWorkspace(root.clone()),
                "workspace-remove-workspace",
                IconName::Close,
            ));
        }
        MenuTarget::Folder(path) => {
            // 子目录不提供「刷新」:rescan 是全工作区重扫,点了整棵树跳动;
            // 目录内容的变化(新建 / 删除)本来就会触发重扫,这个入口没有独立价值。
            items.push(MenuEntry {
                shortcut: Some("new-document"),
                ..item(
                    MenuAction::NewDocument(path.clone()),
                    "workspace-new-document",
                    IconName::FilePlus,
                )
            });
            items.push(item(
                MenuAction::NewFolder(path.clone()),
                "workspace-new-folder",
                IconName::FolderPlus,
            ));
            divider(&mut items);
            items.push(item(
                MenuAction::Rename(path.clone()),
                "workspace-rename",
                IconName::Edit,
            ));
            if state.dir_count > 1 {
                items.push(item(
                    MenuAction::MoveTo(path.clone()),
                    "workspace-move-to",
                    IconName::FolderOpen,
                ));
            }
            divider(&mut items);
            items.push(item(
                MenuAction::Reveal(path.clone()),
                "workspace-reveal",
                IconName::ExternalLink,
            ));
            reveal_in_sidebar(&mut items, path);
            items.push(item(
                MenuAction::CopyPath(path.clone()),
                "workspace-copy-path",
                IconName::Copy,
            ));
            divider(&mut items);
            items.push(MenuEntry {
                danger: true,
                ..item(
                    MenuAction::Delete(path.clone()),
                    "workspace-delete",
                    IconName::Trash,
                )
            });
        }
        MenuTarget::Document(path) => {
            items.push(item(
                MenuAction::Rename(path.clone()),
                "workspace-rename",
                IconName::Edit,
            ));
            items.push(item(
                MenuAction::Duplicate(path.clone()),
                "workspace-duplicate",
                IconName::Copy,
            ));
            if state.dir_count > 1 {
                items.push(item(
                    MenuAction::MoveTo(path.clone()),
                    "workspace-move-to",
                    IconName::FolderOpen,
                ));
            }
            divider(&mut items);
            items.push(item(
                MenuAction::Reveal(path.clone()),
                "workspace-reveal",
                IconName::ExternalLink,
            ));
            reveal_in_sidebar(&mut items, path);
            items.push(item(
                MenuAction::CopyPath(path.clone()),
                "workspace-copy-path",
                IconName::Copy,
            ));
            divider(&mut items);
            items.push(MenuEntry {
                danger: true,
                ..item(
                    MenuAction::Delete(path.clone()),
                    "workspace-delete",
                    IconName::Trash,
                )
            });
        }
    }
    items
}

/// 菜单项右侧的快捷键文本（动作 id → 配置键位的人类可读文本，如 `Ctrl+S`）。
pub(crate) fn shortcut_text(config: &aimio_config::Config, id: &str) -> Option<String> {
    crate::shell::shortcuts::hint(config, id).map(|shortcut| shortcut.to_string())
}

/// 把一组菜单条目（图标 / 禁用 / 危险 / 快捷键 / 分隔线）填入应用层菜单构建器；
/// 选中值即 `MenuAction`。侧栏、宫格卡片与顶栏宫格动作共用这一份。
pub(crate) fn fill_entries(
    builder: &mut crate::ui::menu_system::MenuBuilder<'_, MenuAction>,
    items: &[MenuEntry],
    config: &aimio_config::Config,
) {
    for entry in items {
        let mut item = crate::ui::menu_system::Item::new(aimio_i18n::tr(entry.label))
            .icon(entry.icon)
            .disabled(!entry.enabled);
        if entry.danger {
            item = item.danger();
        }
        item = item.shortcut_if(entry.shortcut.and_then(|id| shortcut_text(config, id)));
        builder.item(item, entry.action.clone());
        if entry.divider_after {
            builder.separator();
        }
    }
}

/// 路径改名 / 移动后的映射（实现已迁入 `aimio-workspace::path`，此处重导出供菜单/文件动作调用）。
pub(crate) use aimio_workspace::map_path;
