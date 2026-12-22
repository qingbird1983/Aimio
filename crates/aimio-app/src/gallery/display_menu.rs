//! 顶栏显示菜单（Phase-16）：视图（宫格/列表）、排序字段、升序/降序、文件夹优先、
//! 仅此文件夹（子菜单：跟随全局 / 字段快捷）。排序对宫格与列表同时生效。

use std::path::Path;

use aimio_config::{GallerySort, GallerySortField, GallerySortOrder, GalleryView};
use aimio_i18n::t;
use cpui::{IconName, Ui};

use crate::app::App;
use crate::ui::menu_system::{self, Item};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    View(GalleryView),
    Field(GallerySortField),
    Order(GallerySortOrder),
    ToggleFoldersFirst,
    FollowGlobal,
    FolderField(GallerySortField),
}

/// 顶栏显示按钮：图标随当前视图（宫格 `Modules` / 列表 `List`），点开合并菜单。
/// 顶栏显示按钮（根视图版，Q-187）：只有「视图」段（宫格/列表切换）；
/// 根视图不接排序（设计稿 phase-8/01 §8 取舍），栈为空也无当前目录可用。
pub(crate) fn roots_button(app: &mut App, ui: &mut Ui<'_>) {
    let view = app.config.gallery.view;
    let icon = match view {
        GalleryView::Grid => IconName::Modules,
        GalleryView::List => IconName::List,
    };
    let trigger =
        crate::ui::components::toolbar_button(ui, icon, t!("workspace-gallery-display"), true);
    let align = crate::ui::components::menu_align(ui, &trigger);
    let chosen = menu_system::dropdown(ui, &mut app.menu, &trigger, align, |m| {
        m.header(t!("workspace-gallery-section-view"));
        m.item(
            Item::new(t!("workspace-gallery-view-grid")).checked(view == GalleryView::Grid),
            Choice::View(GalleryView::Grid),
        );
        m.item(
            Item::new(t!("workspace-gallery-view-list")).checked(view == GalleryView::List),
            Choice::View(GalleryView::List),
        );
    });
    // 重复点当前视图不写盘（与 `apply` 的 View 分支同口径）。
    if let Some(Choice::View(view)) = chosen
        && app.config.gallery.view != view
    {
        app.config.gallery.view = view;
        app.gallery_scroll_reset = true;
        crate::settings::config_store::save_config(app);
    }
}

pub(crate) fn button(app: &mut App, ui: &mut Ui<'_>) {
    let Some(dir) = app.gallery_stack.last().cloned() else {
        return;
    };
    let view = app.config.gallery.view;
    let (sort, overridden) = app.config.gallery.sort_for(&dir);
    let icon = match view {
        GalleryView::Grid => IconName::Modules,
        GalleryView::List => IconName::List,
    };
    let trigger =
        crate::ui::components::toolbar_button(ui, icon, t!("workspace-gallery-display"), true);
    let align = crate::ui::components::menu_align(ui, &trigger);
    let fields = [
        (GallerySortField::Title, t!("workspace-gallery-sort-title")),
        (
            GallerySortField::Created,
            t!("workspace-gallery-sort-created"),
        ),
        (
            GallerySortField::Modified,
            t!("workspace-gallery-sort-modified"),
        ),
        (
            GallerySortField::Accessed,
            t!("workspace-gallery-sort-accessed"),
        ),
    ];
    let chosen = menu_system::dropdown(ui, &mut app.menu, &trigger, align, |m| {
        m.header(t!("workspace-gallery-section-view"));
        m.item(
            Item::new(t!("workspace-gallery-view-grid")).checked(view == GalleryView::Grid),
            Choice::View(GalleryView::Grid),
        );
        m.item(
            Item::new(t!("workspace-gallery-view-list")).checked(view == GalleryView::List),
            Choice::View(GalleryView::List),
        );
        m.separator();
        m.header(t!("workspace-gallery-section-sort"));
        for (field, label) in fields {
            m.item(
                Item::new(label).checked(sort.field == field),
                Choice::Field(field),
            );
        }
        m.separator();
        m.item(
            Item::new(t!("workspace-gallery-sort-asc"))
                .checked(sort.order == GallerySortOrder::Asc),
            Choice::Order(GallerySortOrder::Asc),
        );
        m.item(
            Item::new(t!("workspace-gallery-sort-desc"))
                .checked(sort.order == GallerySortOrder::Desc),
            Choice::Order(GallerySortOrder::Desc),
        );
        m.item(
            Item::new(t!("workspace-gallery-folders-first")).checked(sort.folders_first),
            Choice::ToggleFoldersFirst,
        );
        m.separator();
        m.submenu(t!("workspace-gallery-this-folder"), |m| {
            m.item(
                Item::new(t!("workspace-gallery-follow-global")).checked(!overridden),
                Choice::FollowGlobal,
            );
            for (field, label) in fields {
                m.item(
                    Item::new(label).checked(overridden && sort.field == field),
                    Choice::FolderField(field),
                );
            }
        });
    });
    if let Some(choice) = chosen {
        apply(app, &dir, choice);
    }
}

fn apply(app: &mut App, dir: &Path, choice: Choice) {
    match choice {
        // 重复点当前视图不写盘（审计 28·16）：save 挂在真正变化的分支里。
        Choice::View(view) => {
            if app.config.gallery.view != view {
                app.config.gallery.view = view;
                app.gallery_scroll_reset = true;
                crate::settings::config_store::save_config(app);
            }
        }
        Choice::Field(field) => {
            update_sort(app, dir, |sort| sort.field = field);
        }
        Choice::Order(order) => {
            update_sort(app, dir, |sort| sort.order = order);
        }
        Choice::ToggleFoldersFirst => {
            update_sort(app, dir, |sort| sort.folders_first = !sort.folders_first);
        }
        Choice::FollowGlobal => {
            let had = app.config.gallery.sort_for(dir).1;
            app.config.gallery.clear_folder_sort(dir);
            if had {
                crate::settings::config_store::save_config(app);
            }
        }
        Choice::FolderField(field) => {
            // 快捷入口：当前目录覆盖该字段，方向与文件夹优先沿用当前生效值。
            let (mut sort, _) = app.config.gallery.sort_for(dir);
            let changed = sort.field != field;
            sort.field = field;
            app.config.gallery.set_sort_folder(dir, sort);
            if changed {
                crate::settings::config_store::save_config(app);
            }
        }
    }
}

/// 改排序：当前目录处于「仅此文件夹」时改覆盖，否则改全局；值没变不写盘。
fn update_sort(app: &mut App, dir: &Path, change: impl FnOnce(&mut GallerySort)) {
    let (mut sort, overridden) = app.config.gallery.sort_for(dir);
    let before = sort;
    change(&mut sort);
    if sort == before {
        return;
    }
    if overridden {
        app.config.gallery.set_sort_folder(dir, sort);
    } else {
        app.config.gallery.set_sort_global(sort);
    }
    crate::settings::config_store::save_config(app);
}

/// 列表表头点击排序：同字段翻转方向；新字段设为升序（作用域规则同菜单）。
pub(crate) fn apply_header_sort(app: &mut App, field: GallerySortField) {
    let Some(dir) = app.gallery_stack.last().cloned() else {
        return;
    };
    update_sort(app, &dir, |sort| {
        if sort.field == field {
            sort.order = match sort.order {
                GallerySortOrder::Asc => GallerySortOrder::Desc,
                GallerySortOrder::Desc => GallerySortOrder::Asc,
            };
        } else {
            sort.field = field;
            sort.order = GallerySortOrder::Asc;
        }
    });
}
