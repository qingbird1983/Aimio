//! 侧栏行与行尾菜单(原版 sidebar_row.rs 口径):一行、行尾「…」/「+」、右键菜单。

use aimio_i18n::Text;
use cpui::IconName;

use crate::menu::{self, MenuAction};
use crate::tokens::RADIUS_ITEM;
use crate::workspace::{Entry, Kind};

/// 一行目录 / 文件:箭头(目录,悬停才显现)+ 图标 18 + 名称;高亮 28 圆角 9、缩进 14/级。
pub(crate) fn entry_row(
    ui: &mut cpui::Ui<'_>,
    entry: &Entry,
    depth: usize,
    is_expanded: bool,
    selected: bool,
    locale: aimio_i18n::Locale,
) -> (cpui::Response, Option<cpui::Response>) {
    let theme = ui.theme();
    let (hover_fill, selected_fill) = crate::tokens::row_fills(&theme);
    // 上一帧的悬停态(自绘行没有内置 hover 样式)。
    let hovered = ui.local_mut(entry.path.as_os_str(), || false, |hovered| *hovered);
    let (icon, color) = match entry.kind {
        Kind::Directory => (
            if is_expanded {
                IconName::FolderOpen
            } else {
                IconName::Folder
            },
            theme.muted_foreground,
        ),
        Kind::File => (IconName::FileText, theme.muted_foreground),
    };
    let arrow = match entry.kind {
        Kind::Directory if is_expanded => Some(IconName::ChevronDown),
        Kind::Directory => Some(IconName::ChevronRight),
        Kind::File => None,
    };
    // 默认浅灰,悬停/选中加深到前景(与图标同一套);箭头在展开时常显,更淡一档。
    let lit = hovered || selected;
    let color = if lit { theme.foreground } else { color };
    let arrow_color = if lit {
        theme.foreground
    } else if is_expanded {
        theme.muted_foreground
    } else {
        theme.muted
    };
    let row = ui
        .row()
        .w_fill()
        .h(theme.row_height)
        .items_center()
        .pl(14. * depth as f32)
        .pr(4.);
    let mut dots: Option<cpui::Response> = None;
    let response = row
        .children_with_response(|ui| {
            let inner = ui
                .row()
                .w_fill()
                .h(theme.row_height - 2.)
                .items_center()
                .gap(4.)
                .px(6.)
                .rounded(RADIUS_ITEM)
                .text_color(if lit {
                    theme.foreground
                } else {
                    theme.muted_foreground
                });
            let inner = if selected {
                inner.bg(selected_fill)
            } else if hovered {
                inner.bg(hover_fill)
            } else {
                inner
            };
            inner.children(|ui| {
                if let Some(arrow) = arrow {
                    ui.icon(arrow)
                        .size(crate::tokens::ICON_SM)
                        .text_color(arrow_color);
                } else {
                    // 文件行留出箭头宽度,名称与目录行对齐。
                    ui.column().w(12.);
                }
                ui.icon(icon).size(crate::tokens::ICON_MD).text_color(color);
                ui.text(entry.name.clone()).truncate();
                ui.spacer();
                // 行尾「…」入口:悬停 / 选中时出现(原版 sidebar_row 口径)。
                dots = dots_button(ui, hovered || selected, locale);
            });
        })
        .1;
    ui.local_mut(
        entry.path.as_os_str(),
        || false,
        |state| *state = response.hovered(),
    );
    (response, dots)
}

/// 行尾「…」入口:悬浮或选中时出现,点击展开与右键同一份菜单。
///
/// 按钮占位与非悬停时等宽,名称不被挤压;原版是行级横坐标判定,这里用按钮的点击区。
pub(crate) fn dots_button(
    ui: &mut cpui::Ui<'_>,
    visible: bool,
    locale: aimio_i18n::Locale,
) -> Option<cpui::Response> {
    if !visible {
        ui.column().w(24.);
        return None;
    }
    Some(crate::components::icon_button(
        ui,
        IconName::More,
        aimio_i18n::tr(locale, Text::More),
    ))
}

/// 文件夹行并列的「+」:与「…」同一套显隐,只含「新建文档 / 新建文件夹」。
pub(crate) fn plus_button(
    ui: &mut cpui::Ui<'_>,
    visible: bool,
    locale: aimio_i18n::Locale,
) -> Option<cpui::Response> {
    if !visible {
        ui.column().w(24.);
        return None;
    }
    let hint = aimio_i18n::tr(locale, Text::MenuNew);
    Some(crate::components::icon_button(ui, IconName::Plus, hint))
}

/// 把一组菜单条目渲染进 popover(与右键菜单同一份数据)。
pub(crate) fn popover_menu(
    ui: &mut cpui::Ui<'_>,
    trigger: &cpui::Response,
    items: &[menu::MenuEntry],
    actions: &mut Vec<MenuAction>,
    locale: aimio_i18n::Locale,
) {
    ui.dropdown_menu(trigger).children(|ui| {
        for item in items {
            let label = aimio_i18n::tr(locale, item.label);
            let entry = ui.menu_item(label).icon(item.icon).disabled(!item.enabled);
            let entry = if item.danger { entry.danger() } else { entry };
            if entry.clicked() {
                actions.push(item.action.clone());
                ui.close_popover();
            }
            if item.divider_after {
                ui.menu_separator();
            }
        }
    });
}

/// 行右键菜单:一次注册整组条目(原版是同一份菜单从指针处展开)。
pub(crate) fn push_menu(
    ui: &mut cpui::Ui<'_>,
    response: &cpui::Response,
    items: &[menu::MenuEntry],
    actions: &mut Vec<MenuAction>,
    locale: aimio_i18n::Locale,
) {
    ui.context_menu(response).children(|ui| {
        for entry in items {
            let label = aimio_i18n::tr(locale, entry.label);
            let item = ui.menu_item(label).icon(entry.icon);
            let item = if entry.danger { item.danger() } else { item };
            let item = item.disabled(!entry.enabled);
            if item.clicked() {
                actions.push(entry.action.clone());
            }
            if entry.divider_after {
                ui.menu_separator();
            }
        }
    });
}
