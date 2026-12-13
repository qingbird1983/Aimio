//! 侧栏行的右键菜单(原版 sidebar_row.rs 口径:与菜单数据同一份)。

use aimio_i18n::tr;

use crate::menu::{self, MenuAction};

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
    });
}
