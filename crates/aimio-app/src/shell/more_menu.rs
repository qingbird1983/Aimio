//! 顶栏「更多(…)」菜单:文档页宽分段 + 译文 / 对照 + 打开 / 保存 / 另存为 / 导出。
//!
//! 结构取自原版 `more_menu.rs`:两条发丝线把「视图」「文档动作」分开;
//! 低频入口(添加文件夹、设置)留在侧栏,不重复进这里。
//! 菜单面板 / 行由应用层 `ui/menu_system.rs` 自绘。

use aimio_config::BodyWidth;
use aimio_i18n::t;
use cpui::IconName;

use crate::app::{App, Layout};
use crate::ui::menu_system::{self, Item};

enum MoreAction {
    Translation,
    SideBySide,
    LayoutSource,
    LayoutSplit,
    LayoutPreview,
    OpenFile,
    Save,
    SaveAs,
    Export,
    ExportTo,
}

pub(crate) fn render(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.is_read_only_viewer() {
        render_viewer(app, ui);
        return;
    }
    let more_hint = t!("menu-more");
    let trigger = crate::ui::components::toolbar_button(ui, IconName::More, more_hint, true);
    let align = crate::ui::components::menu_align(ui, &trigger);
    let (page_width, translation, side_by_side, open_file) = (
        t!("menu-page-width"),
        crate::shell::shortcuts::label("translation-replace"),
        crate::shell::shortcuts::label("translation-side-by-side"),
        crate::shell::shortcuts::label("open-file"),
    );
    let width_labels = (
        t!("settings-width-narrow"),
        t!("settings-width-standard"),
        t!("settings-width-wide"),
        t!("settings-width-full"),
    );
    let (save_label, save_as_label) = (
        crate::shell::shortcuts::label("save"),
        crate::shell::shortcuts::label("save-as"),
    );
    let (export_label, export_to_label) = (
        crate::shell::shortcuts::label("export-translation"),
        crate::shell::shortcuts::label("export-to"),
    );
    let (source_label, split_label) = (
        crate::shell::shortcuts::label("layout-source"),
        crate::shell::shortcuts::label("layout-split"),
    );
    let layout = app.layout;
    let editing = app.is_editing_page();
    let page_label = if editing {
        t!("menu-pane-editing")
    } else {
        t!("menu-pane-reading")
    };
    let side = app.translation_side_by_side;
    let translation_on = app.translation_on;
    // 当前视图用前置 ✓ 表示。
    let (translation_icon, side_icon) = if translation_on && !side {
        (IconName::Check, IconName::Compare)
    } else if translation_on && side {
        (IconName::Globe, IconName::Check)
    } else {
        (IconName::Globe, IconName::Compare)
    };
    // 源码布局与解锁编辑页没有可用译文区：译文/对照项淡显冻结。
    let frozen = layout == Layout::Source || editing;
    // 页宽四档只作用于预览/编辑页的正文字列;分栏与源码不读该配置,淡显冻结避免无效点击。
    let width_frozen = layout != Layout::Preview;
    let dirty = app.dirty;
    let can_save_as = app.document_path.is_some();
    let can_export = can_save_as && app.units_ready;
    let translation_hint = crate::shell::menu::shortcut_text(&app.config, "translation-replace");
    let side_hint = crate::shell::menu::shortcut_text(&app.config, "translation-side-by-side");
    let source_hint = crate::shell::menu::shortcut_text(&app.config, "layout-source");
    let split_hint = crate::shell::menu::shortcut_text(&app.config, "layout-split");
    let layout_hint = crate::shell::menu::shortcut_text(&app.config, "layout-preview");
    let open_hint = crate::shell::menu::shortcut_text(&app.config, "open-file");
    let save_hint = crate::shell::menu::shortcut_text(&app.config, "save");
    let save_as_hint = crate::shell::menu::shortcut_text(&app.config, "save-as");
    // 页宽四档:与设置 › 文档 › 正文宽度同一份配置。
    let mut width = app.config.body_width;

    let chosen = menu_system::dropdown(ui, &mut app.menu, &trigger, align, |m| {
        // 四段宽度分段需要容纳中文标签与内边距；固定 216 与官方面板的自适应宽度观感一致。
        m.width(216.);
        // 文档页宽:标题行 + 分段选择,嵌在一级菜单里(不再有二级面板)。
        // 闭包借用外层 `width`（不能 `move` 捕获拷贝，否则切换只改局部副本、外层永不保存）。
        m.custom(|ui| {
            let (row_height, icon_size, width_ink) = {
                let theme = ui.theme();
                let ink = if width_frozen {
                    theme.muted_foreground.alpha(theme.disabled_opacity)
                } else {
                    theme.muted_foreground
                };
                (theme.row_height, theme.font_size + 5., ink)
            };
            ui.row()
                .w_fill()
                .min_h(row_height - 2.)
                .my(1.)
                .gap(8.)
                .px(8.)
                .items_center()
                .children(|ui| {
                    crate::ui::icons::icon(ui, IconName::AngleBrackets, icon_size, width_ink);
                    ui.text(page_width).text_color(width_ink);
                });
            // 分段底色左右各留 8:左缘贴图标左缘,右缘留同样的边距;四段等分。
            ui.column().w_fill().px(8.).children(|ui| {
                ui.segmented(&mut width)
                    .w_fill()
                    .aria_label(t!("settings-body-width"))
                    .children(|group| {
                        group
                            .item(BodyWidth::Narrow, width_labels.0)
                            .disabled(width_frozen);
                        group
                            .item(BodyWidth::Standard, width_labels.1)
                            .disabled(width_frozen);
                        group
                            .item(BodyWidth::Wide, width_labels.2)
                            .disabled(width_frozen);
                        group
                            .item(BodyWidth::Full, width_labels.3)
                            .disabled(width_frozen);
                    });
            });
            None
        });
        m.separator();
        let source_item = Item::new(source_label)
            .icon(IconName::Code)
            .shortcut_if(source_hint);
        let source_item = if layout == Layout::Source {
            source_item.icon_lit()
        } else {
            source_item
        };
        m.item(source_item, MoreAction::LayoutSource);
        let split_item = Item::new(split_label)
            .icon(IconName::SplitView)
            .shortcut_if(split_hint);
        let split_item = if layout == Layout::Split {
            split_item.icon_lit()
        } else {
            split_item
        };
        m.item(split_item, MoreAction::LayoutSplit);
        let page_icon = if editing {
            IconName::Unlock
        } else {
            IconName::Lock
        };
        let page_item = Item::new(page_label)
            .icon(page_icon)
            .shortcut_if(layout_hint);
        let page_item = if layout == Layout::Preview {
            page_item.icon_lit()
        } else {
            page_item
        };
        m.item(page_item, MoreAction::LayoutPreview);
        m.separator();
        let translation_item = Item::new(translation)
            .icon(translation_icon)
            .disabled(frozen)
            .shortcut_if(translation_hint);
        let translation_item = if translation_on && !side {
            translation_item.icon_lit()
        } else {
            translation_item
        };
        m.item(translation_item, MoreAction::Translation);
        let side_item = Item::new(side_by_side)
            .icon(side_icon)
            .disabled(frozen)
            .shortcut_if(side_hint);
        let side_item = if translation_on && side {
            side_item.icon_lit()
        } else {
            side_item
        };
        m.item(side_item, MoreAction::SideBySide);
        m.separator();
        m.item(
            Item::new(open_file)
                .icon(IconName::FolderOpen)
                .shortcut_if(open_hint),
            MoreAction::OpenFile,
        );
        m.item(
            Item::new(save_label)
                .icon(IconName::Save)
                .disabled(!dirty)
                .shortcut_if(save_hint),
            MoreAction::Save,
        );
        m.item(
            Item::new(save_as_label)
                .icon(IconName::FilePlus)
                .disabled(!can_save_as)
                .shortcut_if(save_as_hint),
            MoreAction::SaveAs,
        );
        m.item(
            Item::new(export_label)
                .icon(IconName::Download)
                .disabled(!can_export),
            MoreAction::Export,
        );
        m.item(
            Item::new(export_to_label)
                .icon(IconName::DownloadLine)
                .disabled(!can_export),
            MoreAction::ExportTo,
        );
    });
    if width != app.config.body_width {
        app.config.body_width = width;
        crate::settings::config_store::save_config(app);
    }
    let Some(action) = chosen else {
        return;
    };
    match action {
        MoreAction::Translation => app.set_translation_view(false, ui),
        MoreAction::SideBySide => app.set_translation_view(true, ui),
        MoreAction::LayoutSource => app.set_layout(Layout::Source),
        MoreAction::LayoutSplit => app.set_layout(Layout::Split),
        MoreAction::LayoutPreview => app.set_layout(Layout::Preview),
        MoreAction::OpenFile => app.prompt_open_file(ui),
        MoreAction::Save => {
            app.save();
        }
        MoreAction::SaveAs => app.prompt_save_as(ui),
        MoreAction::Export => app.export(),
        MoreAction::ExportTo => app.prompt_export_to(ui),
    }
}

/// 只读查看器的更多菜单（Phase-28）：编辑/布局/翻译/保存/导出一律不出现，只留打开文件。
fn render_viewer(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let more_hint = t!("menu-more");
    let trigger = crate::ui::components::toolbar_button(ui, IconName::More, more_hint, true);
    let align = crate::ui::components::menu_align(ui, &trigger);
    let open_file = crate::shell::shortcuts::label("open-file");
    let open_hint = crate::shell::menu::shortcut_text(&app.config, "open-file");
    let chosen = menu_system::dropdown(ui, &mut app.menu, &trigger, align, |m| {
        m.width(216.);
        m.item(
            Item::new(open_file)
                .icon(IconName::FolderOpen)
                .shortcut_if(open_hint),
            MoreAction::OpenFile,
        );
    });
    if let Some(MoreAction::OpenFile) = chosen {
        app.prompt_open_file(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};

    /// 「更多」菜单里的文档页宽分段必须把选择写回配置（闭包不能 move 捕获副本）。
    #[test]
    fn page_width_segment_inside_more_menu_saves_the_choice() {
        let root = std::env::temp_dir().join(format!("aimio-more-menu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("doc.md");
        std::fs::write(&file, "# Title\n\nBody.\n").unwrap();
        let mut harness = Harness::with(
            Setup::new().size(1300, 820),
            crate::boot::offscreen("preview", Some(file), Some(root.clone()), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.app.config_file = None;
        harness.settle();
        harness.click(Role::Button, aimio_i18n::tr("menu-more"));
        harness.settle();

        for target in [
            BodyWidth::Narrow,
            BodyWidth::Full,
            BodyWidth::Wide,
            BodyWidth::Standard,
        ] {
            let label = match target {
                BodyWidth::Narrow => aimio_i18n::tr("settings-width-narrow"),
                BodyWidth::Standard => aimio_i18n::tr("settings-width-standard"),
                BodyWidth::Wide => aimio_i18n::tr("settings-width-wide"),
                BodyWidth::Full => aimio_i18n::tr("settings-width-full"),
            };
            harness.click(Role::RadioButton, label);
            harness.settle();
            assert_eq!(harness.app.config.body_width, target, "click {label}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 分栏与源码不读正文列宽配置：四档分段淡显冻结，点击不改配置。
    #[test]
    fn page_width_segment_is_frozen_in_split_and_source() {
        let root =
            std::env::temp_dir().join(format!("aimio-more-menu-frozen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("doc.md");
        std::fs::write(&file, "# Title\n\nBody.\n").unwrap();
        let mut harness = Harness::with(
            Setup::new().size(1300, 820),
            crate::boot::offscreen("document", Some(file), Some(root.clone()), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.app.config_file = None;
        harness.settle();
        let before = harness.app.config.body_width;
        assert!(
            matches!(harness.app.layout, Layout::Split),
            "document offscreen defaults to split layout"
        );

        harness.click(Role::Button, aimio_i18n::tr("menu-more"));
        harness.settle();
        let label = |target: BodyWidth| match target {
            BodyWidth::Narrow => aimio_i18n::tr("settings-width-narrow"),
            BodyWidth::Standard => aimio_i18n::tr("settings-width-standard"),
            BodyWidth::Wide => aimio_i18n::tr("settings-width-wide"),
            BodyWidth::Full => aimio_i18n::tr("settings-width-full"),
        };
        for target in [BodyWidth::Narrow, BodyWidth::Wide, BodyWidth::Full] {
            harness.click(Role::RadioButton, label(target));
            harness.settle();
            assert_eq!(
                harness.app.config.body_width,
                before,
                "split layout must ignore page width {}",
                label(target)
            );
        }

        harness.app.layout = Layout::Source;
        harness.settle();
        // 布局切换更换顶栏动作序列（Q-236 源码分支），菜单随 trigger 隐式 id 变化而关闭：重新打开。
        harness.click(Role::Button, aimio_i18n::tr("menu-more"));
        harness.settle();
        for target in [BodyWidth::Narrow, BodyWidth::Wide, BodyWidth::Full] {
            harness.click(Role::RadioButton, label(target));
            harness.settle();
            assert_eq!(
                harness.app.config.body_width,
                before,
                "source layout must ignore page width {}",
                label(target)
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
