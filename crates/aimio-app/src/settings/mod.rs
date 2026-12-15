//! 设置页(原版 settings_view/pages 分区的 cpui 精简复刻):左侧分区导航 +
//! 右侧分区内容。改动直接落 `App.config` 并写盘(原子写;原版 300ms 防抖的
//! 场景在这里是离散的控件事件,不需要防抖)。
//!
//! 分区:通用 / 外观 / 翻译(provider 管理在 `settings_provider`)/ 代理 /
//! 快捷键(只读表)/ 关于。容器与行控件走 W2 组件层(`components`)。

pub(crate) mod config_store;
pub(crate) mod settings_editor;
pub(crate) mod settings_editor_advanced;
pub(crate) mod settings_editor_models;
pub(crate) mod settings_probe;
pub(crate) mod settings_provider;
pub(crate) mod settings_proxy;
pub(crate) mod settings_shortcuts;
pub(crate) mod settings_translation;

use aimio_config::Startup;
use aimio_i18n::LocaleChoice;
use aimio_i18n::t;
use cpui::{IconName, Ui};

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{card, group_label, row_divider, setting_row};
use crate::ui::tokens::{
    SETTINGS_CONTENT_WIDTH, SETTINGS_NAV_WIDTH, SETTINGS_PAD_BOTTOM, SETTINGS_PAD_TOP,
    SETTINGS_PAD_X, SPACE_2,
};

/// 设置分区(左侧导航;选中态存 App,跨帧持久)。原版 7 项。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Section {
    #[default]
    General,
    Appearance,
    Models,
    Translation,
    Library,
    Shortcuts,
    About,
}

impl Section {
    /// 导航顺序(原版口径)。
    const ALL: [Section; 7] = [
        Section::General,
        Section::Appearance,
        Section::Models,
        Section::Translation,
        Section::Library,
        Section::Shortcuts,
        Section::About,
    ];

    /// 导航与页面标题共用的文案。
    fn label(self) -> &'static str {
        match self {
            Section::General => t!("settings-general"),
            Section::Appearance => t!("settings-appearance"),
            Section::Models => t!("settings-model"),
            Section::Translation => t!("settings-translation"),
            Section::Library => t!("settings-library"),
            Section::Shortcuts => t!("settings-shortcuts"),
            Section::About => t!("settings-about"),
        }
    }

    /// 导航行图标(原版 Settings / Palette / Bot / Globe / BookOpen / SquareTerminal / Info,
    /// cpui 图标集用最接近的等价图标)。
    fn icon(self) -> IconName {
        match self {
            Section::General => IconName::Settings,
            Section::Appearance => IconName::Palette,
            Section::Models => IconName::Server,
            Section::Translation => IconName::Globe,
            Section::Library => IconName::FolderOpen,
            Section::Shortcuts => IconName::Keyboard,
            Section::About => IconName::Info,
        }
    }
}

/// 设置页整页:导航全高(含顶部 48 区按钮)+ 主区(顶栏 + 内容列)。
///
/// 原版 settings_view.rs 结构:导航与文档侧栏同宽(280)、同一份可见性判定;
/// 内容列在滚动区内水平居中,页面自带顶栏(不画文档顶栏)。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let nav = app.sidebar_visible(ui.window_size().0);
    // 与文档侧栏同一条 Presence 口径:占位宽度随进度伸缩,关闭途中仍渲染到 0。
    let presence = crate::ui::motion::presence(ui, "settings-nav", nav, app.config.reduce_motion);
    let progress = presence.share;
    let showing = nav || progress > 0.001;
    let background = ui.theme().background;
    ui.column().w_fill().h_fill().bg(background).children(|ui| {
        ui.row().w_fill().h_fill().children(|ui| {
            if showing {
                nav_column(app, ui, progress);
            }
            ui.column().w_fill().h_fill().children(|ui| {
                ui.row()
                    .w_fill()
                    .h(crate::shell::title_bar::BAR_HEIGHT)
                    .items_center()
                    .gap(4.)
                    .pl(if nav { 12. } else { 80. })
                    .pr(0.)
                    .children(|ui| {
                        ui.column().h_fill().w_fill().drag_window();
                        crate::shell::title_bar::window_controls(app, ui);
                    });
                content(app, ui);
            });
            // 左下返回入口:与文档侧栏底部「设置」同位置/同尺寸/同悬停高亮(Q-102)。
            back_entry(app, ui);
        });
    });
}

/// 左下返回入口(设置页):行高/图标/文字/圆角高亮与侧栏底部设置入口一致。
fn back_entry(app: &mut App, ui: &mut Ui<'_>) {
    let label = t!("settings-back");
    let theme = ui.theme();
    let (hover_fill, _) = crate::ui::tokens::row_fills(&theme);
    let (row_height, ink) = (theme.row_height, theme.foreground);
    let icon_idle = theme.muted_foreground;
    ui.column()
        .absolute()
        .left(12.)
        .bottom(12.)
        .w(SETTINGS_NAV_WIDTH - 24.)
        .children(|ui| {
            let hovered = ui.local_mut("settings-back-row", || false, |state| *state);
            let row = ui
                .row()
                .w_fill()
                .h(row_height)
                .items_center()
                .gap(6.)
                .px(8.)
                .rounded(crate::ui::tokens::RADIUS_ITEM);
            let row = if hovered { row.bg(hover_fill) } else { row };
            let response = row
                .children_with_response(|ui| {
                    // 图标默认浅、悬停一档加深；文字保持正文色。
                    let icon_color = if hovered { ink } else { icon_idle };
                    ui.icon(IconName::ArrowLeft)
                        .size(crate::ui::tokens::ICON_MD)
                        .text_color(icon_color);
                    ui.text(label);
                })
                .1;
            ui.local_mut(
                "settings-back-row",
                || false,
                |state| *state = response.hovered(),
            );
            if response.clicked() {
                app.main_view = crate::app::MainView::Document;
            }
        });
}

/// 左导航 rail(280,与文档侧栏同宽):顶部 48 区两个按钮 + 「设置」标题 + 7 行。
/// 外层按 fold 进度收窄并裁剪,内层保持 280 固定宽度,动画期间内容不被挤扁。
fn nav_column(app: &mut App, ui: &mut Ui<'_>, progress: f32) {
    let panel = ui.theme().muted;
    ui.column()
        .w(SETTINGS_NAV_WIDTH * progress)
        .h_fill()
        .overflow_hidden()
        .children(|ui| {
            ui.column()
                .w(SETTINGS_NAV_WIDTH)
                .h_fill()
                .bg(panel)
                .children(|ui| {
                    // 顶部 48:与主区顶栏对齐的占位(返回/收起已移到主区顶栏左侧,Q-103)。
                    ui.row()
                        .w_fill()
                        .h(crate::shell::title_bar::BAR_HEIGHT)
                        .children(|_| {});
                    // 导航行(30 行 / 28 高亮,sidebar_item)。
                    ui.scroll().w_fill().h_fill().children(|ui| {
                        ui.column().w_fill().px(14.).children(|ui| {
                            ui.text(t!("workspace-settings"))
                                .text_size(15.)
                                .mx(4.)
                                .mb(6.);
                            let labels: [&'static str; 7] =
                                Section::ALL.map(|section| section.label());
                            for (section, label) in Section::ALL.into_iter().zip(labels) {
                                ui.sidebar_item(&mut app.settings_section, section, label)
                                    .icon(section.icon());
                            }
                        });
                    });
                });
        });
}

/// 内容列:滚动 + max 720 居中 + 24/40/60 内边距;顶部页面标题。
fn content(app: &mut App, ui: &mut Ui<'_>) {
    ui.scroll().w_fill().h_fill().children(|ui| {
        ui.column().w_fill().items_center().children(|ui| {
            ui.column()
                .w_fill()
                .max_w(SETTINGS_CONTENT_WIDTH)
                .px(SETTINGS_PAD_X)
                .pt(SETTINGS_PAD_TOP)
                .pb(SETTINGS_PAD_BOTTOM)
                .gap(SPACE_2)
                .children(|ui| {
                    ui.row().w_fill().items_center().children(|ui| {
                        let ink = ui.theme().foreground;
                        ui.text(app.settings_section.label())
                            .text_size(20.)
                            .text_color(ink);
                        ui.spacer();
                        // 模型页:标题行右侧「添加服务」(原版 models_page)。
                        if app.settings_section == Section::Models
                            && ui
                                .button(t!("settings-add-provider"))
                                .primary()
                                .icon(IconName::Plus)
                                .clicked()
                        {
                            app.settings_add_open = true;
                            app.settings_add_filter.clear();
                        }
                        // 快捷键页:标题行右侧搜索框(原版 shortcuts_page)。
                        if app.settings_section == Section::Shortcuts {
                            let hint = t!("settings-shortcuts-search");
                            ui.text_input(&mut app.shortcut_query)
                                .focus_ring(false)
                                .placeholder(hint)
                                .w(260.);
                        }
                    });
                    match app.settings_section {
                        Section::General => {
                            render_general(app, ui);
                            crate::settings::settings_proxy::render(app, ui);
                        }
                        Section::Appearance => render_appearance(app, ui),
                        Section::Models => {
                            crate::settings::settings_provider::render_models(app, ui)
                        }
                        Section::Translation => {
                            crate::settings::settings_translation::render(app, ui)
                        }
                        Section::Library => render_library(app, ui),
                        Section::Shortcuts => crate::settings::settings_shortcuts::render(app, ui),
                        Section::About => render_about(app, ui),
                    }
                });
        });
    });
}
/// 语言选项的显示名：Auto 取当前语言文案，固定语言用其自身写法。
fn language_label(choice: LocaleChoice) -> &'static str {
    match choice {
        LocaleChoice::Auto => t!("settings-language-auto"),
        LocaleChoice::Fixed(locale) => locale.native_name(),
    }
}

/// 通用:界面语言 / 启动时打开 / 打开文档时收起侧栏(+ 网络代理分组)。
fn render_general(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, t!("settings-group-interface"));
    card(ui, |ui| {
        setting_row(
            ui,
            t!("settings-language"),
            t!("settings-language-desc"),
            |ui| {
                let mut choice = app.config.language;
                // 列表来自已支持语言（Auto 在前），显示名用各语言自己的写法。
                let languages: Vec<(LocaleChoice, &str)> = LocaleChoice::ALL
                    .into_iter()
                    .map(|choice| (choice, language_label(choice)))
                    .collect();
                ui.select(&mut choice, &languages).w(160);
                if choice != app.config.language {
                    app.config.language = choice;
                    let locale = crate::i18n::apply(choice);
                    app.locale = locale;
                    // 框架内建文案（对话框、编辑菜单）一起切换。
                    ui.set_locale(crate::i18n::cpui_locale(locale));
                    save_config(app);
                }
            },
        );

        row_divider(ui);
        setting_row(
            ui,
            t!("settings-startup"),
            t!("settings-startup-desc"),
            |ui| {
                let mut startup = app.config.startup;
                ui.select(
                    &mut startup,
                    &[
                        (Startup::LastDocument, t!("settings-startup-last-document")),
                        (
                            Startup::LastWorkspace,
                            t!("settings-startup-last-workspace"),
                        ),
                        (Startup::Empty, t!("settings-startup-empty")),
                    ],
                )
                .w(200);
                if startup != app.config.startup {
                    app.config.startup = startup;
                    save_config(app);
                }
            },
        );

        row_divider(ui);
        setting_row(
            ui,
            t!("settings-open-hides-sidebar"),
            t!("settings-open-hides-sidebar-desc"),
            |ui| {
                let mut hides = app.config.opened_file_hides_sidebar;
                ui.switch(&mut hides, "");
                if hides != app.config.opened_file_hides_sidebar {
                    app.config.opened_file_hides_sidebar = hides;
                    save_config(app);
                }
            },
        );
    });
}

/// 外观:界面(主题)+ 文档(目录停靠 / 默认显示 / 正文宽度 / 滚动同步)。
fn render_appearance(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, t!("settings-group-interface"));
    card(ui, |ui| {
        setting_row(ui, t!("settings-theme"), t!("settings-theme-desc"), |ui| {
            let mut theme = app.config.theme;
            ui.segmented(&mut theme).children(|group| {
                group.item(
                    aimio_config::Theme::System,
                    t!("settings-theme-option-system"),
                );
                group.item(
                    aimio_config::Theme::Light,
                    t!("settings-theme-option-light"),
                );
                group.item(aimio_config::Theme::Dark, t!("settings-theme-option-dark"));
            });
            if theme != app.config.theme {
                app.config.theme = theme;
                ui.set_appearance(crate::ui::tokens::appearance(theme));
                save_config(app);
            }
        });
        row_divider(ui);
        setting_row(
            ui,
            t!("settings-reduce-motion"),
            t!("settings-reduce-motion-desc"),
            |ui| {
                let mut reduce = app.config.reduce_motion;
                ui.switch(&mut reduce, "");
                if reduce != app.config.reduce_motion {
                    app.config.reduce_motion = reduce;
                    ui.set_themes(
                        crate::ui::tokens::app_theme(false, reduce),
                        crate::ui::tokens::app_theme(true, reduce),
                    );
                    save_config(app);
                }
            },
        );
    });
    group_label(ui, t!("settings-group-document"));
    card(ui, |ui| {
        setting_row(
            ui,
            t!("settings-outline-side"),
            t!("settings-outline-side-desc"),
            |ui| {
                let mut side = app.config.outline_side;
                ui.segmented(&mut side).children(|group| {
                    group.item(
                        aimio_config::OutlineSide::Left,
                        t!("settings-outline-side-left"),
                    );
                    group.item(
                        aimio_config::OutlineSide::Right,
                        t!("settings-outline-side-right"),
                    );
                });
                if side != app.config.outline_side {
                    app.config.outline_side = side;
                    save_config(app);
                }
            },
        );
        row_divider(ui);
        setting_row(
            ui,
            t!("settings-default-layout"),
            t!("settings-default-layout-desc"),
            |ui| {
                let mut layout = app.config.default_layout;
                ui.segmented(&mut layout).children(|group| {
                    group.item(
                        aimio_config::DefaultLayout::Source,
                        t!("menu-layout-source"),
                    );
                    group.item(aimio_config::DefaultLayout::Split, t!("menu-layout-split"));
                    group.item(
                        aimio_config::DefaultLayout::Preview,
                        t!("menu-pane-preview"),
                    );
                });
                if layout != app.config.default_layout {
                    app.config.default_layout = layout;
                    app.layout = layout.into();
                    save_config(app);
                }
            },
        );

        row_divider(ui);

        setting_row(
            ui,
            t!("settings-body-width"),
            t!("settings-body-width-desc"),
            |ui| {
                let mut width = app.config.body_width;
                ui.segmented(&mut width).children(|group| {
                    group.item(
                        aimio_config::BodyWidth::Standard,
                        t!("settings-width-standard"),
                    );
                    group.item(aimio_config::BodyWidth::Wide, t!("settings-width-wide"));
                    group.item(aimio_config::BodyWidth::Full, t!("settings-width-full"));
                });
                if width != app.config.body_width {
                    app.config.body_width = width;
                    save_config(app);
                }
            },
        );

        row_divider(ui);
        setting_row(
            ui,
            t!("settings-scroll-sync"),
            t!("settings-scroll-sync-desc"),
            |ui| {
                let mut sync = app.config.scroll_sync.unwrap_or(true);
                ui.switch(&mut sync, "");
                if app.config.scroll_sync != Some(sync) {
                    app.config.scroll_sync = Some(sync);
                    save_config(app);
                }
            },
        );

        row_divider(ui);
        setting_row(
            ui,
            t!("settings-show-status-bar"),
            t!("settings-show-status-bar-desc"),
            |ui| {
                let mut show = app.config.show_status_bar;
                ui.switch(&mut show, "");
                if show != app.config.show_status_bar {
                    app.config.show_status_bar = show;
                    save_config(app);
                }
            },
        );
    });
}

/// 文档库:说明 + 工作区根列表(每行路径 + 移除;原版 library_page)。
fn render_library(app: &mut App, ui: &mut Ui<'_>) {
    let roots: Vec<std::path::PathBuf> = app.workspaces.clone();
    let empty = roots.is_empty();
    let mut remove: Option<std::path::PathBuf> = None;
    card(ui, |ui| {
        let description = t!("settings-library-desc");
        let muted = ui.theme().muted_foreground;
        let size = ui.theme().font_size;
        ui.row()
            .w_fill()
            .px(crate::ui::tokens::SETTINGS_ROW_PAD_X)
            .py(17.)
            .children(|ui| {
                ui.text(description).text_size(size).text_color(muted);
            });
        if empty {
            let empty_text = t!("settings-library-empty");
            ui.row()
                .w_fill()
                .px(crate::ui::tokens::SETTINGS_ROW_PAD_X)
                .py(17.)
                .children(|ui| {
                    ui.text(empty_text).text_size(size).text_color(muted);
                });
        }
        for root in &roots {
            let path = root.display().to_string();
            let response = ui
                .row()
                .w_fill()
                .min_h(52.)
                .items_center()
                .gap(12.)
                .px(crate::ui::tokens::SETTINGS_ROW_PAD_X)
                .children_with_response(|ui| {
                    ui.text(path.clone()).text_size(size).truncate();
                    ui.spacer();
                    if ui
                        .button(t!("settings-remove-folder"))
                        .ghost()
                        .small()
                        .clicked()
                    {
                        remove = Some(root.clone());
                    }
                })
                .1;
            let _ = response;
        }
    });
    if let Some(root) = remove {
        crate::workspace::sidebar::remove_workspace(app, &root);
    }
}

/// 关于:版本 / 许可证 / 自动检查更新(原版 about_page 的信息卡;
/// 更新检查按钮随更新通道接入再补)。
fn render_about(app: &mut App, ui: &mut Ui<'_>) {
    let version = env!("CARGO_PKG_VERSION").to_owned();
    card(ui, |ui| {
        let muted = ui.theme().muted_foreground;
        setting_row(ui, t!("settings-about-version"), "", |ui| {
            ui.text(version.clone()).text_color(muted);
        });
        row_divider(ui);
        let license = t!("settings-about-license-value").to_string();
        setting_row(ui, t!("settings-about-license"), "", |ui| {
            ui.text(license).text_color(muted);
        });
        row_divider(ui);
        setting_row(
            ui,
            t!("settings-update-auto-check"),
            t!("settings-update-auto-check-desc"),
            |ui| {
                let mut auto_check = app.config.updates.auto_check;
                ui.switch(&mut auto_check, "");
                if auto_check != app.config.updates.auto_check {
                    app.config.updates.auto_check = auto_check;
                    save_config(app);
                }
            },
        );
    });
}
