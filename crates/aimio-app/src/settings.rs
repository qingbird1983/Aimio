//! 设置页(原版 settings_view/pages 分区的 cpui 精简复刻):左侧分区导航 +
//! 右侧分区内容。改动直接落 `App.config` 并写盘(原子写;原版 300ms 防抖的
//! 场景在这里是离散的控件事件,不需要防抖)。
//!
//! 分区:通用 / 外观 / 翻译(provider 管理在 `settings_provider`)/ 代理 /
//! 快捷键(只读表)/ 关于。容器与行控件走 W2 组件层(`components`)。

use aimio_config::{DefaultTranslation, Language, ProxyMode, Startup};
use aimio_i18n::Text;
use cpui::{IconName, Ui};

use crate::app::App;
use crate::components::{card, group_label, setting_row};
use crate::config_store::save_config;
use crate::tokens::{SETTINGS_NAV_WIDTH, SPACE_1, SPACE_2, SPACE_4, SPACE_6};

/// 设置分区(左侧导航;选中态存 App,跨帧持久)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Section {
    #[default]
    General,
    Appearance,
    Translation,
    Proxy,
    Shortcuts,
    About,
}

/// 整页渲染:左导航列 + 右内容。
///
/// `sidebar_item(&mut current, value, label)` 点击即改选中,当帧生效。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    ui.row().w_fill().h_fill().children(|ui| {
        // 左导航(窄列;原版 sidebar_item 形态)。
        ui.column()
            .w(SETTINGS_NAV_WIDTH)
            .h_fill()
            .p(SPACE_2)
            .gap(SPACE_1)
            .children(|ui| {
                let labels = [
                    app.tr(Text::SettingsGroupInterface),
                    app.tr(Text::SettingsGroupDocument),
                    app.tr(Text::SettingsGroupTranslationEngine),
                    app.tr(Text::SettingsGroupProxy),
                    app.tr(Text::SettingsShortcutsApp),
                    app.tr(Text::SettingsAbout),
                ];
                let targets = [
                    Section::General,
                    Section::Appearance,
                    Section::Translation,
                    Section::Proxy,
                    Section::Shortcuts,
                    Section::About,
                ];
                for (target, label) in targets.into_iter().zip(labels) {
                    ui.sidebar_item(&mut app.settings_section, target, label);
                }
            });
        ui.vertical_separator();
        // 右内容(滚动)。
        ui.scroll().w_fill().h_fill().children(|ui| {
            ui.column().w_fill().p(SPACE_6).gap(SPACE_4).children(|ui| {
                match app.settings_section {
                    Section::General => render_general(app, ui),
                    Section::Appearance => render_appearance(app, ui),
                    Section::Translation => crate::settings_provider::render(app, ui),
                    Section::Proxy => render_proxy(app, ui),
                    Section::Shortcuts => render_shortcuts(app, ui),
                    Section::About => render_about(app, ui),
                }
            });
        });
    });
}

/// 通用:界面语言 / 启动时打开 / 自动检查更新。
fn render_general(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, app.tr(Text::SettingsGroupInterface));
    card(ui, |ui| {
        setting_row(
            ui,
            app.tr(Text::SettingsLanguage),
            app.tr(Text::SettingsLanguageDesc),
            |ui| {
                let mut language = app.config.language;
                ui.select(
                    &mut language,
                    &[(Language::ZhCn, "简体中文"), (Language::EnUs, "English")],
                )
                .w(160);
                if language != app.config.language {
                    app.config.language = language;
                    app.locale = crate::document::ui_locale(language);
                    // cpui 组件自带文案跟随(内置 Locale 表,无需 fluent)。
                    ui.set_locale(match language {
                        Language::ZhCn => cpui::Locale::zh_cn(),
                        Language::EnUs => cpui::Locale::en(),
                    });
                    save_config(app);
                }
            },
        );

        setting_row(
            ui,
            app.tr(Text::SettingsStartup),
            app.tr(Text::SettingsStartupDesc),
            |ui| {
                let mut startup = app.config.startup;
                ui.select(
                    &mut startup,
                    &[
                        (Startup::LastDocument, app.tr(Text::StartupLastDocument)),
                        (Startup::LastWorkspace, app.tr(Text::StartupLastWorkspace)),
                        (Startup::Empty, app.tr(Text::StartupEmpty)),
                    ],
                )
                .w(200);
                if startup != app.config.startup {
                    app.config.startup = startup;
                    save_config(app);
                }
            },
        );

        setting_row(
            ui,
            app.tr(Text::SettingsUpdateAuto),
            app.tr(Text::SettingsUpdateAutoDesc),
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

/// 外观:默认布局 / 默认译文模式 / 页宽 / 打开文档收起侧栏。
fn render_appearance(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, app.tr(Text::SettingsGroupDocument));
    card(ui, |ui| {
        setting_row(
            ui,
            app.tr(Text::SettingsDefaultLayout),
            app.tr(Text::SettingsDefaultLayoutDesc),
            |ui| {
                let mut layout = app.config.default_layout;
                ui.segmented(&mut layout).children(|group| {
                    group.item(
                        aimio_config::DefaultLayout::Source,
                        app.tr(Text::LayoutSource),
                    );
                    group.item(
                        aimio_config::DefaultLayout::Split,
                        app.tr(Text::LayoutSplit),
                    );
                    group.item(
                        aimio_config::DefaultLayout::Preview,
                        app.tr(Text::PanePreview),
                    );
                });
                if layout != app.config.default_layout {
                    app.config.default_layout = layout;
                    app.layout = layout.into();
                    save_config(app);
                }
            },
        );

        setting_row(
            ui,
            app.tr(Text::SettingsDefaultTranslation),
            app.tr(Text::SettingsDefaultTranslationDesc),
            |ui| {
                let mut mode = app.config.default_translation;
                ui.segmented(&mut mode).children(|group| {
                    group.item(
                        DefaultTranslation::Replace,
                        app.tr(Text::SettingsTranslationReplace),
                    );
                    group.item(
                        DefaultTranslation::SideBySide,
                        app.tr(Text::SettingsTranslationSide),
                    );
                });
                if mode != app.config.default_translation {
                    app.config.default_translation = mode;
                    app.translation_side_by_side = mode == DefaultTranslation::SideBySide;
                    save_config(app);
                }
            },
        );

        setting_row(
            ui,
            app.tr(Text::SettingsBodyWidth),
            app.tr(Text::SettingsBodyWidthDesc),
            |ui| {
                let mut width = app.config.body_width;
                ui.segmented(&mut width).children(|group| {
                    group.item(
                        aimio_config::BodyWidth::Standard,
                        app.tr(Text::SettingsWidthStandard),
                    );
                    group.item(
                        aimio_config::BodyWidth::Wide,
                        app.tr(Text::SettingsWidthWide),
                    );
                    group.item(
                        aimio_config::BodyWidth::Full,
                        app.tr(Text::SettingsWidthFull),
                    );
                });
                if width != app.config.body_width {
                    app.config.body_width = width;
                    save_config(app);
                }
            },
        );

        setting_row(
            ui,
            app.tr(Text::SettingsOpenHidesSidebar),
            app.tr(Text::SettingsOpenHidesSidebarDesc),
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

/// 代理:启用 / 模式 / 地址(翻译、更新、模型目录共用;原版 proxy 分区)。
fn render_proxy(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, app.tr(Text::SettingsGroupProxy));
    card(ui, |ui| {
        setting_row(
            ui,
            app.tr(Text::SettingsProxyEnabled),
            app.tr(Text::SettingsProxyEnabledDesc),
            |ui| {
                let mut enabled = app.config.proxy.enabled;
                ui.switch(&mut enabled, "");
                if enabled != app.config.proxy.enabled {
                    app.config.proxy.enabled = enabled;
                    save_config(app);
                }
            },
        );

        if app.config.proxy.enabled {
            setting_row(
                ui,
                app.tr(Text::SettingsProxyMode),
                app.tr(Text::SettingsProxyModeDesc),
                |ui| {
                    let mut mode = app.config.proxy.mode;
                    ui.segmented(&mut mode).children(|group| {
                        group.item(ProxyMode::Auto, app.tr(Text::SettingsProxyAuto));
                        group.item(ProxyMode::Manual, app.tr(Text::SettingsProxyManual));
                    });
                    if mode != app.config.proxy.mode {
                        app.config.proxy.mode = mode;
                        save_config(app);
                    }
                },
            );
            if app.config.proxy.mode == ProxyMode::Manual {
                setting_row(
                    ui,
                    app.tr(Text::SettingsProxyAddress),
                    app.tr(Text::SettingsProxyModeDesc),
                    |ui| {
                        let response = ui
                            .text_input(&mut app.config.proxy.address)
                            .placeholder("http://127.0.0.1:7890")
                            .w(260);
                        if response.changed() {
                            save_config(app);
                        }
                    },
                );
            }
        }
    });
}

/// 快捷键:只读表(动作 → 键位);录制随精修阶段(原版可录制)。
fn render_shortcuts(app: &mut App, ui: &mut Ui<'_>) {
    let locale = app.locale;
    group_label(ui, app.tr(Text::SettingsShortcutsApp));
    card(ui, |ui| {
        for (action, keystroke) in crate::shortcuts::defs() {
            ui.row()
                .w_fill()
                .items_center()
                .gap(SPACE_4)
                .px(SPACE_4)
                .py(SPACE_2)
                .children(|ui| {
                    ui.text(crate::shortcuts::label(locale, *action)).w_fill();
                    ui.kbd(keystroke);
                });
        }
    });
}

/// 关于:应用名、版本、许可证占位。
fn render_about(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, app.tr(Text::SettingsAbout));
    card(ui, |ui| {
        ui.column().gap(SPACE_2).p(SPACE_4).children(|ui| {
            ui.row().gap(SPACE_2).children(|ui| {
                ui.icon(IconName::FileText);
                ui.text(crate::document::APP_NAME).font_bold();
                ui.text(env!("CARGO_PKG_VERSION")).muted();
            });
            ui.text("Rust + cpui(CPU 渲染)· 逻辑层自 Aimio v0.1.4 迁入")
                .muted();
            ui.text("License: 保留所有权利(未定)").muted();
        });
    });
}
