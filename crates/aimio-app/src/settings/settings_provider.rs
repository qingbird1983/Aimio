//! 设置页 · 模型页的数据与列表(原版 `settings_models.rs`)。
//!
//! 提示、服务列表、models.dev 目录状态、添加服务与编辑对话框。

use aimio_config::{ProviderKind, ProviderProfile};
use aimio_i18n::{Text, fill};
use cpui::{IconName, Ui};

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{card, row_divider};
use crate::ui::tokens::{
    SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SPACE_2, SPACE_3,
};

/// 模型分区:提示行 + 服务列表 + 目录状态(标题行的添加服务由页面层给)。
pub(crate) fn render_models(app: &mut App, ui: &mut Ui<'_>) {
    let hint = app.tr(Text::SettingsModelsHint);
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    ui.row().w_fill().px(SETTINGS_ROW_PAD_X).children(|ui| {
        ui.text(hint).text_size(small).text_color(muted);
    });
    render_providers(app, ui);
    catalog_card(app, ui);
    crate::settings::settings_editor::render(app, ui);
    render_add_dialog(app, ui);
}

/// 服务列表:卡片内每行 name / host · N 个模型 / 启用开关 / ⋯(编辑、测试、删除)。
fn render_providers(app: &mut App, ui: &mut Ui<'_>) {
    let providers = app.config.providers.clone();
    let mut remove: Option<String> = None;
    let mut edit: Option<String> = None;
    let mut toggle: Option<(String, bool)> = None;
    // (id, base_url, effective key) —— 与源码菜单里的「测试连接」对应。
    let mut test: Option<(String, String, String)> = None;
    card(ui, |ui| {
        for (index, provider) in providers.iter().enumerate() {
            if index > 0 {
                row_divider(ui);
            }
            row(
                app,
                ui,
                provider,
                &mut edit,
                &mut remove,
                &mut toggle,
                &mut test,
            );
        }
        if providers.is_empty() {
            let empty = app.tr(Text::SettingsNoProviders);
            let empty_desc = app.tr(Text::SettingsNoProvidersDesc);
            let small = ui.theme().font_size_sm;
            let muted = ui.theme().muted_foreground;
            let title_size = ui.theme().font_size + 2.;
            ui.column()
                .w_fill()
                .items_center()
                .gap(6.)
                .px(SETTINGS_ROW_PAD_X)
                .py(28.)
                .children(|ui| {
                    ui.text(empty).text_size(title_size);
                    ui.text(empty_desc).text_size(small).text_color(muted);
                });
        }
    });
    if let Some((id, enabled)) = toggle
        && let Some(slot) = app.config.providers.iter_mut().find(|slot| slot.id == id)
    {
        slot.enabled = Some(enabled);
        save_config(app);
    }
    if let Some(id) = edit {
        app.settings_edit = Some(crate::settings::settings_editor::ProviderEdit::open(
            Some(&id),
            app,
        ));
    }
    if let Some(id) = remove {
        let _ = app.config.remove_provider(&id);
        // 被删基座若是默认模型来源,清掉引用。
        app.config.ensure_translation_model();
        save_config(app);
    }
    if let Some((id, base_url, key)) = test {
        crate::settings::settings_probe::test_connection(app, ui, &id, base_url, key);
    }
}

/// 一个服务行。
fn row(
    app: &App,
    ui: &mut Ui<'_>,
    provider: &ProviderProfile,
    edit: &mut Option<String>,
    remove: &mut Option<String>,
    toggle: &mut Option<(String, bool)>,
    test: &mut Option<(String, String, String)>,
) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let size = ui.theme().font_size;
    let summary = format!(
        "{} · {}",
        provider_host(provider),
        fill(
            app.tr(Text::SettingsProviderModelsCount),
            &[("count", &provider.models.len().to_string())]
        )
    );
    let title = provider.name.clone();
    let enabled = provider.is_enabled();
    let id = provider.id.clone();
    let test_target = (
        id.clone(),
        provider.base_url.clone(),
        provider.effective_api_key(),
    );
    ui.row()
        .w_fill()
        .min_h(SETTINGS_ROW_MIN_H)
        .items_center()
        .gap(SPACE_3)
        .px(SETTINGS_ROW_PAD_X)
        .py(SETTINGS_ROW_PAD_Y)
        .children(|ui| {
            ui.icon(IconName::Server)
                .size(crate::ui::tokens::ICON_LG)
                .text_color(muted);
            // 名称 + 摘要:整块可点,进编辑对话框(原版 identity 块)。
            let identity = ui
                .column()
                .w_fill()
                .gap(2.)
                .children_with_response(|ui| {
                    ui.text(title.clone()).text_size(size).truncate();
                    ui.text(summary.clone())
                        .text_size(small)
                        .text_color(muted)
                        .truncate();
                })
                .1;
            if identity.clicked() {
                *edit = Some(id.clone());
            }
            let mut checked = enabled;
            if ui.switch(&mut checked, "").changed() {
                *toggle = Some((id.clone(), checked));
            }
            // ⋯ 菜单:编辑 / 测试连接 / 删除。
            let more = app.tr(Text::More);
            let trigger = crate::ui::components::icon_button(ui, IconName::More, more);
            let edit_label = app.tr(Text::SettingsProviderEdit);
            let test_label = app.tr(Text::TestConnection);
            let delete = app.tr(Text::SettingsRemoveFolder);
            ui.dropdown_menu(&trigger).children(|ui| {
                if ui.menu_item(edit_label).icon(IconName::Edit).clicked() {
                    *edit = Some(id.clone());
                    ui.close_popover();
                }
                if ui.menu_item(test_label).icon(IconName::Play).clicked() {
                    *test = Some(test_target.clone());
                    ui.close_popover();
                }
                if ui
                    .menu_item(delete)
                    .icon(IconName::Trash)
                    .danger()
                    .clicked()
                {
                    *remove = Some(id.clone());
                    ui.close_popover();
                }
            });
        });
}

/// 基座 host(去协议与末尾斜杠),用于行摘要。
fn provider_host(provider: &ProviderProfile) -> String {
    provider
        .base_url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .split('/')
        .next()
        .unwrap_or("")
        .to_owned()
}

/// 预设服务(原版 settings_models/picker.rs 的顺序与基址;空基址 = 自定义端点)。
const PRESETS: &[(&str, &str)] = &[
    ("DeepSeek", "https://api.deepseek.com"),
    ("OpenCode Go", "https://opencode.ai/zen/go/v1"),
    ("智谱 GLM", "https://open.bigmodel.cn/api/paas/v4"),
    ("OpenAI", "https://api.openai.com/v1"),
    (
        "Google Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
    ),
    ("OpenRouter", "https://openrouter.ai/api/v1"),
    ("MiniMax", "https://api.minimax.io/v1"),
    ("月之暗面 Kimi", "https://api.moonshot.cn/v1"),
    (
        "通义千问",
        "https://dashscope.aliyuncs.com/compatible-mode/v1",
    ),
    ("硅基流动", "https://api.siliconflow.cn/v1"),
    ("火山方舟", "https://ark.cn-beijing.volces.com/api/v3"),
    ("小米 MiMo", "https://api.xiaomimimo.com/v1"),
    ("自定义端点", ""),
];

/// 「添加服务」对话框:筛选 + 预设网格(原版 picker:3 列,名称 + 基址)。
fn render_add_dialog(app: &mut App, ui: &mut Ui<'_>) {
    if !app.settings_add_open {
        return;
    }
    if ui.dialog_dismissed("provider-add") {
        app.settings_add_open = false;
        return;
    }
    if !ui.is_dialog_open("provider-add") {
        ui.open_dialog("provider-add");
    }
    let (title, hint, cancel) = (
        app.tr(Text::SettingsAddService),
        app.tr(Text::SettingsFilterServices),
        app.tr(Text::UnsavedCancel),
    );
    let filter = app.settings_add_filter.to_lowercase();
    let edge = ui.theme().border;
    let muted = ui.theme().muted_foreground;
    let mut chosen: Option<(&'static str, &'static str)> = None;
    let mut cancelled = false;
    ui.dialog("provider-add").title(title).children(|ui| {
        ui.column().w_fill().gap(SPACE_3).children(|ui| {
            let mut input = app.settings_add_filter.clone();
            if ui
                .text_input(&mut input)
                .placeholder(hint)
                .w_fill()
                .changed()
            {
                app.settings_add_filter = input;
            }
            ui.grid_cols(2).w_fill().gap(SPACE_2).children(|ui| {
                for (name, base_url) in PRESETS {
                    if !filter.is_empty()
                        && !name.to_lowercase().contains(&filter)
                        && !base_url.to_lowercase().contains(&filter)
                    {
                        continue;
                    }
                    let response = ui
                        .column()
                        .w_fill()
                        .p(SPACE_3)
                        .gap(2.)
                        .rounded(8.)
                        .border(1, edge)
                        .children_with_response(|ui| {
                            ui.text(*name).truncate();
                            ui.text(if base_url.is_empty() {
                                "—"
                            } else {
                                *base_url
                            })
                            .text_sm()
                            .text_color(muted)
                            .truncate();
                        })
                        .1;
                    if response.clicked() {
                        chosen = Some((name, base_url));
                    }
                }
            });
            ui.row().w_fill().justify_end().children(|ui| {
                if ui.button(cancel).ghost().clicked() {
                    cancelled = true;
                }
            });
        });
    });
    if let Some((name, base_url)) = chosen {
        ui.close_dialog("provider-add");
        app.settings_add_open = false;
        app.settings_edit = Some(crate::settings::settings_editor::ProviderEdit::open_preset(
            name,
            base_url,
            preset_kind(name),
            app,
        ));
    }
    if cancelled {
        ui.close_dialog("provider-add");
        app.settings_add_open = false;
    }
}

/// 预设名 → 基座种类(前三家有专属预置模型,其余走自定义端点)。
fn preset_kind(name: &str) -> ProviderKind {
    match name {
        "DeepSeek" => ProviderKind::DeepSeek,
        "OpenCode Go" => ProviderKind::OpenCodeGo,
        "智谱 GLM" => ProviderKind::ZhipuGlm,
        _ => ProviderKind::Custom,
    }
}

/// models.dev 目录状态 + 手动更新(原版模型页底部卡片)。
fn catalog_card(app: &mut App, ui: &mut Ui<'_>) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let danger = ui.theme().danger;
    let line = if app.catalog.is_empty() {
        app.tr(Text::SettingsCatalogEmpty).to_owned()
    } else {
        let base = fill(
            app.tr(Text::SettingsCatalogLine),
            &[("count", &app.catalog.len().to_string())],
        );
        match crate::settings::settings_probe::catalog_age_days(&app.catalog) {
            Some(0) => format!("{base} · {}", app.tr(Text::SettingsCatalogToday)),
            Some(days) => format!(
                "{base} · {}",
                fill(
                    app.tr(Text::SettingsCatalogUpdated),
                    &[("days", &days.to_string())]
                )
            ),
            None => base,
        }
    };
    let update = if app.catalog_loading {
        app.tr(Text::SettingsCatalogUpdating)
    } else {
        app.tr(Text::SettingsCatalogUpdate)
    };
    let error = app.catalog_error.clone();
    let mut refresh = false;
    card(ui, |ui| {
        ui.row()
            .w_fill()
            .min_h(54.)
            .items_center()
            .gap(SPACE_3)
            .px(SETTINGS_ROW_PAD_X)
            .children(|ui| {
                ui.text(line).text_size(small).text_color(muted).truncate();
                ui.spacer();
                if ui
                    .button(update)
                    .outline()
                    .small()
                    .disabled(app.catalog_loading)
                    .clicked()
                {
                    refresh = true;
                }
            });
        if let Some(error) = error {
            ui.row()
                .w_fill()
                .px(SETTINGS_ROW_PAD_X)
                .pb(10.)
                .children(|ui| {
                    ui.text(fill(
                        app.tr(Text::SettingsCatalogFailed),
                        &[("error", &error)],
                    ))
                    .text_size(small)
                    .text_color(danger);
                });
        }
    });
    if refresh {
        crate::settings::settings_probe::refresh_catalog(app, ui);
    }
}
