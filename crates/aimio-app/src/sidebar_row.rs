//! 侧栏行的「…」「+」与菜单(原版 sidebar_row.rs 口径:与菜单数据同一份)。

use aimio_i18n::{Text, tr};
use cpui::IconName;

use crate::menu::{self, MenuAction};

/// 行尾「…」入口:悬停时出现,点击展开与右键同一份菜单。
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
        tr(locale, Text::More),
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
    let hint = tr(locale, Text::MenuNew);
    Some(crate::components::icon_button(ui, IconName::Plus, hint))
}

/// 把一组菜单条目渲染进下拉(与右键菜单同一份数据)。
pub(crate) fn popover_menu(
    ui: &mut cpui::Ui<'_>,
    trigger: &cpui::Response,
    items: &[menu::MenuEntry],
    actions: &mut Vec<MenuAction>,
    locale: aimio_i18n::Locale,
) {
    ui.dropdown_menu(trigger).children(|ui| {
        menu_items(ui, items, actions, locale);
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
        menu_items(ui, items, actions, locale);
    });
}

fn menu_items(
    ui: &mut cpui::Ui<'_>,
    items: &[menu::MenuEntry],
    actions: &mut Vec<MenuAction>,
    locale: aimio_i18n::Locale,
) {
    for entry in items {
        let label = tr(locale, entry.label);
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
}
