//! 侧栏行菜单:行右键、行尾「…」「+」共用同一份菜单数据。

use aimio_i18n::tr;

use crate::shell::menu::{self, MenuAction};

/// 把一组菜单条目渲染进当前菜单面板。
pub(crate) fn menu_items(
    ui: &mut cpui::Ui<'_>,
    items: &[menu::MenuEntry],
    actions: &mut Vec<MenuAction>,
    locale: aimio_i18n::Locale,
    config: &aimio_config::Config,
) {
    for entry in items {
        let label = tr(locale, entry.label);
        let item = ui.menu_item(label).icon(entry.icon);
        // 有快捷键的动作:右侧淡色显示(配置覆盖后的键位)。
        let item = match entry
            .shortcut
            .and_then(|id| crate::shell::shortcuts::hint(config, id))
        {
            Some(hint) => item.shortcut(hint),
            None => item,
        };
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
