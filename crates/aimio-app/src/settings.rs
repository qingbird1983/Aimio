//! 设置页(原版 settings_view/pages 分区的 cpui 精简复刻):左侧分区导航 +
//! 右侧分区内容。改动直接落 `App.config` 并写盘(原子写;原版 300ms 防抖的
//! 场景在这里是离散的控件事件,不需要防抖)。
//!
//! 分区:通用 / 外观 / 翻译(provider 管理在 `settings_provider`)/ 代理 /
//! 快捷键(只读表)/ 关于。文档库分区随 M6 宫格落位。

use aimio_config::{DefaultTranslation, Language, ProxyMode, Startup};
use aimio_i18n::Text;
use cpui::{Action as _, IconName, Ui};

use crate::app::{App, MainView};
use crate::config_store::save_config;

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
        ui.column().w(180).bg_surface().children(|ui| {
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
            ui.column()
                .w_fill()
                .p(24)
                .gap(16)
                .children(|ui| match app.settings_section {
                    Section::General => render_general(app, ui),
                    Section::Appearance => render_appearance(app, ui),
                    Section::Translation => crate::settings_provider::render(app, ui),
                    Section::Proxy => render_proxy(app, ui),
                    Section::Shortcuts => render_shortcuts(app, ui),
                    Section::About => render_about(app, ui),
                });
        });
    });
}

/// 一行设置项:左标签+说明,右控件。
fn row(
    ui: &mut Ui<'_>,
    label: &'static str,
    description: &'static str,
    control: impl FnOnce(&mut Ui<'_>),
) {
    ui.row().w_fill().items_center().gap(16).children(|ui| {
        ui.column().w_fill().gap(2).children(|ui| {
            ui.text(label);
            ui.text(description).muted().text_size(13.);
        });
        control(ui);
    });
    ui.separator();
}

/// 通用:界面语言 / 启动时打开。
fn render_general(app: &mut App, ui: &mut Ui<'_>) {
    let locale = app.locale;
    ui.text(app.tr(Text::SettingsGroupInterface)).font_bold();

    row(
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

    row(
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
            let _ = locale;
        },
    );

    row(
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
}

/// 外观:默认布局 / 默认译文模式 / 页宽 / 打开文档收起侧栏。
fn render_appearance(app: &mut App, ui: &mut Ui<'_>) {
    ui.text(app.tr(Text::SettingsGroupDocument)).font_bold();

    row(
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

    row(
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

    row(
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

    row(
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
}

/// 代理:启用 / 模式 / 地址(翻译、更新、模型目录共用;原版 proxy 分区)。
fn render_proxy(app: &mut App, ui: &mut Ui<'_>) {
    ui.text(app.tr(Text::SettingsGroupProxy)).font_bold();

    row(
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

    let manual = app.config.proxy.enabled;
    if manual {
        row(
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
            row(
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
}

/// 快捷键:只读表(动作 → 键位);录制随精修阶段(原版可录制)。
fn render_shortcuts(app: &mut App, ui: &mut Ui<'_>) {
    ui.text(app.tr(Text::SettingsShortcutsApp)).font_bold();
    ui.column().w_fill().gap(2).children(|ui| {
        for (action, keystroke) in crate::shortcuts::defs() {
            ui.row()
                .w_fill()
                .items_center()
                .gap(16)
                .pb(6)
                .children(|ui| {
                    ui.text(action.name()).w_fill();
                    ui.kbd(keystroke);
                });
        }
    });
    let _ = app;
}

/// 关于:应用名、版本、许可证占位。
fn render_about(app: &mut App, ui: &mut Ui<'_>) {
    ui.text(app.tr(Text::SettingsAbout)).font_bold();
    ui.column().gap(6).children(|ui| {
        ui.row().gap(8).children(|ui| {
            ui.icon(IconName::FileText);
            ui.text(crate::document::APP_NAME).font_bold();
            ui.text(env!("CARGO_PKG_VERSION")).muted();
        });
        ui.text(format_args!(
            "Rust + cpui(CPU 渲染)· 逻辑层自 Aimio v0.1.4 迁入"
        ))
        .muted();
        ui.text("License: 保留所有权利(未定)").muted();
    });
    let _ = MainView::default();
}
