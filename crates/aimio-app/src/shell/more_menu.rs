//! 顶栏「更多(…)」菜单:文档页宽分段 + 译文 / 对照 + 打开 / 保存 / 另存为 / 导出。
//!
//! 结构取自原版 `more_menu.rs`:两条发丝线把「视图」「文档动作」分开;
//! 低频入口(添加文件夹、设置)留在侧栏,不重复进这里。

use aimio_config::BodyWidth;
use aimio_i18n::t;
use cpui::IconName;

use crate::app::{App, Layout};
use crate::shell::menu::shortcut;

pub(crate) fn render(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let more_hint = t!("menu-more");
    let trigger = crate::ui::components::toolbar_button(ui, IconName::More, more_hint);
    let align = crate::ui::components::menu_align(ui, &trigger);
    let (page_width, translation, side_by_side, open_file) = (
        t!("menu-page-width"),
        t!("menu-translation-view"),
        t!("menu-translation-side-by-side-short"),
        t!("menu-open-file"),
    );
    let width_labels = (
        t!("settings-width-narrow"),
        t!("settings-width-standard"),
        t!("settings-width-wide"),
        t!("settings-width-full"),
    );
    let (save_label, save_as_label) = (t!("menu-save"), t!("menu-save-as"));
    let (export_label, export_to_label) = (t!("menu-export-translation"), t!("menu-export-to"));
    let side = app.translation_side_by_side;
    let translation_on = app.translation_on;
    // 当前视图用前置 ✓ 表示:菜单项不设 checked(勾选标记占行尾 10px,会把快捷键右缘顶偏)。
    let (translation_icon, side_icon) = if translation_on && !side {
        (IconName::Check, IconName::Compare)
    } else if translation_on && side {
        (IconName::Globe, IconName::Check)
    } else {
        (IconName::Globe, IconName::Compare)
    };
    let frozen = app.layout == Layout::Source;
    let dirty = app.dirty;
    let can_save_as = app.document_path.is_some();
    let can_export = can_save_as && app.units_ready;
    // 页宽四档:与设置 › 文档 › 正文宽度同一份配置。
    let mut width = app.config.body_width;

    ui.dropdown_menu(&trigger).align(align).children(|ui| {
        // 文档页宽:标题行 + 分段选择,嵌在一级菜单里(不再有二级面板)。
        // 内边距/间距与菜单项一致(px 8、gap 8),图标才和下面的「译文」图标同一竖线。
        let (row_height, icon_size) = {
            let theme = ui.theme();
            (theme.row_height, theme.font_size + 5.)
        };
        ui.row()
            .w_fill()
            .min_h(row_height - 2.)
            .my(1.)
            .gap(8.)
            .px(8.)
            .items_center()
            .children(|ui| {
                let muted = ui.theme().muted_foreground;
                ui.icon(IconName::AngleBrackets)
                    .size(icon_size)
                    .text_color(muted);
                ui.text(page_width).muted();
            });
        // 分段底色左右各留 8:左缘贴图标左缘,右缘留同样的边距;三段等分。
        ui.column().w_fill().px(8.).children(|ui| {
            crate::ui::segmented::segmented(ui, &mut width)
                .w_fill()
                .aria_label(t!("settings-body-width"))
                .children(|group| {
                    group.item(BodyWidth::Narrow, width_labels.0);
                    group.item(BodyWidth::Standard, width_labels.1);
                    group.item(BodyWidth::Wide, width_labels.2);
                    group.item(BodyWidth::Full, width_labels.3);
                });
        });
        ui.menu_separator();
        let translation_item = ui.menu_item(translation).icon(translation_icon);
        let translation_item = if translation_on && !side {
            translation_item.icon_lit()
        } else {
            translation_item
        };
        if shortcut(
            translation_item.disabled(frozen),
            &app.config,
            "translation_replace",
        )
        .clicked()
        {
            app.set_translation_view(false, ui);
            ui.close_popover();
        }
        let side_item = ui.menu_item(side_by_side).icon(side_icon);
        let side_item = if translation_on && side {
            side_item.icon_lit()
        } else {
            side_item
        };
        if shortcut(
            side_item.disabled(frozen),
            &app.config,
            "translation_side_by_side",
        )
        .clicked()
        {
            app.set_translation_view(true, ui);
            ui.close_popover();
        }
        ui.menu_separator();
        if shortcut(
            ui.menu_item(open_file).icon(IconName::FolderOpen),
            &app.config,
            "open_file",
        )
        .clicked()
        {
            app.prompt_open_file(ui);
            ui.close_popover();
        }
        if shortcut(
            ui.menu_item(save_label)
                .icon(IconName::Save)
                .disabled(!dirty),
            &app.config,
            "save",
        )
        .clicked()
        {
            app.save();
            ui.close_popover();
        }
        if shortcut(
            ui.menu_item(save_as_label)
                .icon(IconName::FilePlus)
                .disabled(!can_save_as),
            &app.config,
            "save_as",
        )
        .clicked()
        {
            app.prompt_save_as(ui);
            ui.close_popover();
        }
        if ui
            .menu_item(export_label)
            .icon(IconName::Download)
            .disabled(!can_export)
            .clicked()
        {
            app.export();
            ui.close_popover();
        }
        if ui
            .menu_item(export_to_label)
            .icon(IconName::DownloadLine)
            .disabled(!can_export)
            .clicked()
        {
            app.prompt_export_to(ui);
            ui.close_popover();
        }
    });
    if width != app.config.body_width {
        app.config.body_width = width;
        crate::settings::config_store::save_config(app);
    }
}
