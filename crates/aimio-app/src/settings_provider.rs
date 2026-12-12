//! 设置页 · 模型 / 翻译分区的数据与列表(原版 `settings_models.rs` + `settings_translation.rs`)。
//!
//! 模型页:提示、服务列表、models.dev 目录状态、添加服务与编辑对话框;
//! 翻译页:引擎 / 免费源 / 并发 + 模型基座 + 默认翻译模型。

use aimio_config::{ModelProfile, ProviderKind, ProviderProfile};
use aimio_i18n::{Text, fill};
use cpui::{IconName, Ui};

use crate::app::App;
use crate::components::{card, group_label, row_divider, setting_row};
use crate::config_store::save_config;
use crate::tokens::{SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SPACE_2, SPACE_3};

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
    crate::settings_editor::render(app, ui);
    render_add_dialog(app, ui);
}

/// 翻译分区:引擎 / 免费源 / 并发 + 模型基座 + 默认模型 + 呈现方式。
pub(crate) fn render_translation(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, app.tr(Text::SettingsGroupTranslationEngine));
    card(ui, |ui| render_engine(app, ui));
    // 模型基座:分组标题 + 添加按钮 + 列表(原版翻译页)。
    ui.row().w_fill().items_center().children(|ui| {
        group_label(ui, app.tr(Text::SettingsProviders));
        ui.spacer();
        if ui
            .button(app.tr(Text::SettingsProviderAdd))
            .small()
            .icon(IconName::Plus)
            .clicked()
        {
            app.settings_add_open = true;
            app.settings_add_filter.clear();
        }
    });
    render_providers(app, ui);
    group_label(ui, app.tr(Text::SettingsDefaultModel));
    card(ui, |ui| render_default_model(app, ui));
    crate::settings_editor::render(app, ui);
    render_add_dialog(app, ui);
}

/// 引擎 / 免费源 / 并发(临时变量改完赋回,避免与渲染闭包借 app 冲突)。
fn render_engine(app: &mut App, ui: &mut Ui<'_>) {
    let engine_label = app.tr(Text::SettingsTranslationEngine);
    let engine_desc = app.tr(Text::SettingsTranslationEngineDesc);
    let (free_label, model_label) = (
        app.tr(Text::SettingsEngineFree),
        app.tr(Text::SettingsEngineModel),
    );
    let source_label = app.tr(Text::SettingsFreeSource);
    let concurrency_label = app.tr(Text::SettingsConcurrency);
    let concurrency_desc = app.tr(Text::SettingsConcurrencyDesc);

    let engine = app.config.features.translation.engine;
    let free_source = app
        .config
        .features
        .translation
        .free_source
        .clone()
        .unwrap_or_else(|| aimio_translate::FreeSource::ALL[0].id().to_owned());
    let concurrency = app.config.features.translation.concurrency.unwrap_or(3);

    setting_row(ui, engine_label, engine_desc, |ui| {
        let mut value = engine;
        ui.segmented(&mut value).children(|group| {
            group.item(aimio_config::TranslationEngine::Free, free_label);
            group.item(aimio_config::TranslationEngine::Model, model_label);
        });
        if value != engine {
            app.config.features.translation.engine = value;
            save_config(app);
        }
    });

    if engine == aimio_config::TranslationEngine::Free {
        setting_row(ui, source_label, "", |ui| {
            let mut value = free_source.clone();
            ui.select(
                &mut value,
                &[
                    (
                        aimio_translate::FreeSource::Microsoft.id().to_owned(),
                        "Microsoft Edge",
                    ),
                    (
                        aimio_translate::FreeSource::Google.id().to_owned(),
                        "Google",
                    ),
                ],
            )
            .w(200);
            if value != free_source {
                app.config.features.translation.free_source = Some(value);
                save_config(app);
            }
        });
    }

    setting_row(ui, concurrency_label, concurrency_desc, |ui| {
        let mut value = concurrency;
        ui.number_input(&mut value, 1..=8).w(120);
        if value != concurrency {
            app.config.features.translation.concurrency = Some(value);
            save_config(app);
        }
    });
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
                    ui.text(empty).text_size(title_size).font_medium();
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
        app.settings_edit = Some(crate::settings_editor::ProviderEdit::open(Some(&id), app));
    }
    if let Some(id) = remove {
        let _ = app.config.remove_provider(&id);
        // 被删基座若是默认模型来源,清掉引用。
        app.config.ensure_translation_model();
        save_config(app);
    }
    if let Some((id, base_url, key)) = test {
        crate::settings_probe::test_connection(app, ui, &id, base_url, key);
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
            ui.icon(IconName::Server).size(20.).text_color(muted);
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
            let trigger = ui
                .button("")
                .ghost()
                .small()
                .icon(IconName::More)
                .icon_only()
                .tooltip(more)
                .response();
            let edit_label = app.tr(Text::SettingsProviderEdit);
            let test_label = app.tr(Text::TestConnection);
            let delete = app.tr(Text::SettingsRemoveFolder);
            ui.popover(&trigger).children(|ui| {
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
                            ui.text(*name).font_medium().truncate();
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
        app.settings_edit = Some(crate::settings_editor::ProviderEdit::open_preset(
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

/// 默认模型:基座 → 模型两级 select(写 features.translation.model)。
fn render_default_model(app: &mut App, ui: &mut Ui<'_>) {
    setting_row(
        ui,
        app.tr(Text::SettingsDefaultModel),
        app.tr(Text::SettingsDefaultModelDesc),
        |ui| {
            ui.column().gap(SPACE_2).children(|ui| {
                let providers = app.config.providers.clone();
                let current = app
                    .config
                    .features
                    .translation
                    .model
                    .as_ref()
                    .map(|reference| reference.provider_id.clone())
                    .unwrap_or_default();
                let mut selected_provider = current.clone();
                ui.select(
                    &mut selected_provider,
                    &providers
                        .iter()
                        .filter(|provider| provider.is_enabled())
                        .map(|provider| (provider.id.clone(), provider.name.clone()))
                        .collect::<Vec<_>>(),
                )
                .w(220);
                if selected_provider != current && !selected_provider.is_empty() {
                    let models = models_of(&app.config.providers, &selected_provider);
                    if let Some(model) = models.first() {
                        app.config
                            .set_translation_model(&selected_provider, &model.id);
                        save_config(app);
                    }
                }

                if let Some(reference) = app.config.features.translation.model.clone()
                    && let Some(provider) = app.config.provider(&reference.provider_id)
                {
                    let models = provider.models.clone();
                    let mut selected_model = reference.model_id.clone();
                    ui.select(
                        &mut selected_model,
                        &models
                            .iter()
                            .filter(|model| model.is_enabled())
                            .map(|model| (model.id.clone(), model.id.clone()))
                            .collect::<Vec<_>>(),
                    )
                    .w(220);
                    if selected_model != reference.model_id {
                        app.config
                            .set_translation_model(&reference.provider_id, &selected_model);
                        save_config(app);
                    }
                    let mut disable = app.config.translation_disable_reasoning();
                    ui.switch(&mut disable, app.tr(Text::SettingsDisableReasoning));
                    if disable != app.config.translation_disable_reasoning()
                        && let Some(model) = app
                            .config
                            .provider_mut(&reference.provider_id)
                            .and_then(|provider| provider.model_mut(&reference.model_id))
                    {
                        model.params.disable_reasoning = Some(disable);
                        save_config(app);
                    }
                }
            });
        },
    );
    let _ = ModelProfile::new("");
}

/// 指定基座下的模型列表(不存在时为空)。
fn models_of(providers: &[ProviderProfile], id: &str) -> Vec<ModelProfile> {
    providers
        .iter()
        .find(|provider| provider.id == id)
        .map(|provider| provider.models.clone())
        .unwrap_or_default()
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
        match crate::settings_probe::catalog_age_days(&app.catalog) {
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
        crate::settings_probe::refresh_catalog(app, ui);
    }
}
