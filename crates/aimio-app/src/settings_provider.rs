//! 设置页·翻译分区:翻译引擎、免费源、并发与模型商基座(provider)管理。
//!
//! 与原版 settings_provider + settings_models 系列同一职责,cpui 组件精简复刻:
//! 基座列表(name/启用/基址摘要)→ 编辑对话框(name/base_url/api_key)→
//! 默认模型(基座 → 模型两级 select)。预设回填沿用 `ProviderKind::preset()`。

use aimio_config::{ModelProfile, Protocol, ProviderKind, ProviderProfile};
use aimio_i18n::{Text, tr};
use cpui::{IconName, Ui};

use crate::app::App;
use crate::components::{card, group_label, row_divider, setting_row};
use crate::config_store::save_config;
use crate::tokens::{SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SPACE_2, SPACE_3};

/// 编辑中的基座草稿(对话框内容;确认后 upsert 回配置)。
pub(crate) struct ProviderEdit {
    /// 已有基座的 id(编辑);None = 新建。
    id: Option<String>,
    kind: ProviderKind,
    name: String,
    base_url: String,
    api_key: String,
    key_env: String,
}

/// 模型分区:提示行 + 服务列表(原版「模型」页:标题行已有添加服务按钮)。
pub(crate) fn render_models(app: &mut App, ui: &mut Ui<'_>) {
    let hint = app.tr(Text::SettingsModelsHint);
    let small = ui.theme().font_size_sm;
    ui.row().w_fill().px(SETTINGS_ROW_PAD_X).children(|ui| {
        ui.text(hint).muted().text_size(small);
    });
    render_providers(app, ui);
    render_edit_dialog(app, ui);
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
    render_edit_dialog(app, ui);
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

/// 服务列表:每行 logo / 名称 / host · N 个模型 / 启用开关 / ⋯(编辑、删除)。
///
/// 原版 settings_models.rs 的行口径;标题与「添加服务」按钮由页面层给。
fn render_providers(app: &mut App, ui: &mut Ui<'_>) {
    let mut remove: Option<String> = None;
    card(ui, |ui| {
        let providers = app.config.providers.clone();
        for (index, provider) in providers.iter().enumerate() {
            if index > 0 {
                row_divider(ui);
            }
            row(app, ui, provider, &mut remove);
        }
        if providers.is_empty() {
            let empty = app.tr(Text::SettingsProviderEmpty);
            ui.row()
                .w_fill()
                .px(SETTINGS_ROW_PAD_X)
                .py(SETTINGS_ROW_PAD_Y)
                .children(|ui| {
                    ui.text(empty).muted();
                });
        }
    });
    if let Some(id) = remove {
        let _ = app.config.remove_provider(&id);
        // 被删基座若是默认模型来源,清掉引用。
        app.config.ensure_translation_model();
        save_config(app);
    }
}

/// 一个服务行。
fn row(app: &mut App, ui: &mut Ui<'_>, provider: &ProviderProfile, remove: &mut Option<String>) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let size = ui.theme().font_size;
    let summary = format!(
        "{} · {}",
        provider_host(provider),
        aimio_i18n::fill(
            app.tr(Text::SettingsProviderModelsCount),
            &[("count", &provider.models.len().to_string())]
        )
    );
    let title = provider.name.clone();
    let enabled = provider.is_enabled();
    let id = provider.id.clone();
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
                app.settings_edit = Some(new_edit(Some(&id), app));
            }
            let mut checked = enabled;
            ui.switch(&mut checked, "");
            if checked != enabled
                && let Some(slot) = app.config.providers.iter_mut().find(|slot| slot.id == id)
            {
                slot.enabled = Some(checked);
                save_config(app);
            }
            // ⋯ 菜单:编辑 / 删除。
            let more = app.tr(Text::More);
            let trigger = ui
                .button("")
                .ghost()
                .small()
                .icon(IconName::More)
                .icon_only()
                .tooltip(more)
                .response();
            let edit = app.tr(Text::SettingsProviderEdit);
            let delete = app.tr(Text::SettingsRemoveFolder);
            ui.popover(&trigger).children(|ui| {
                if ui.menu_item(edit).icon(IconName::Edit).clicked() {
                    app.settings_edit = Some(new_edit(Some(&id), app));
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
        app.settings_edit = Some(new_edit_preset(name, base_url, app));
    }
    if cancelled {
        ui.close_dialog("provider-add");
        app.settings_add_open = false;
    }
}

/// 新建草稿:预设名称 + 基址回填(原版 open_provider_editor_from_preset)。
fn new_edit_preset(name: &str, base_url: &str, app: &App) -> ProviderEdit {
    let kind = match name {
        "DeepSeek" => ProviderKind::DeepSeek,
        "OpenCode Go" => ProviderKind::OpenCodeGo,
        "智谱 GLM" => ProviderKind::ZhipuGlm,
        _ => ProviderKind::Custom,
    };
    ProviderEdit {
        id: None,
        kind,
        name: app.config.unique_provider_name(name),
        base_url: base_url.to_owned(),
        api_key: String::new(),
        key_env: String::new(),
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

/// 打开编辑对话框:已有基座读当前值;新建(无 id)用预设回填。
fn new_edit(id: Option<&str>, app: &App) -> ProviderEdit {
    match id.and_then(|id| app.config.provider(id)) {
        Some(provider) => ProviderEdit {
            id: Some(provider.id.clone()),
            kind: provider.kind,
            name: provider.name.clone(),
            base_url: provider.base_url.clone(),
            api_key: provider.api_key.clone(),
            key_env: provider.key_env.clone().unwrap_or_default(),
        },
        None => ProviderEdit {
            id: None,
            kind: ProviderKind::Custom,
            name: String::new(),
            base_url: String::new(),
            api_key: String::new(),
            key_env: String::new(),
        },
    }
}

/// 编辑对话框:name / base_url / api_key / key_env;确认 = upsert + 写盘。
///
/// take-then-restore:草稿从 `App.settings_edit` 取出避免闭包借用,
/// 本帧未提交则放回下一帧继续(与 prompts.rs 同一模式)。
fn render_edit_dialog(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut edit) = app.settings_edit.take() else {
        return;
    };
    if ui.dialog_dismissed("provider-edit") {
        app.settings_edit = None;
        return;
    }
    if !ui.is_dialog_open("provider-edit") {
        ui.open_dialog("provider-edit");
    }
    let locale = app.locale;
    let title = if edit.id.is_some() {
        tr(locale, Text::SettingsProviderEdit)
    } else {
        tr(locale, Text::SettingsProviderAdd)
    };
    let (name_label, base_label, key_label, env_label, cancel_label, save_label) = (
        tr(locale, Text::SettingsProviderName),
        tr(locale, Text::SettingsProviderBaseUrl),
        tr(locale, Text::SettingsProviderApiKey),
        tr(locale, Text::SettingsProviderKeyEnv),
        tr(locale, Text::UnsavedCancel),
        tr(locale, Text::Save),
    );
    let mut commit = false;
    ui.dialog("provider-edit").title(title).children(|ui| {
        ui.column().w_fill().gap(SPACE_3).children(|ui| {
            ui.text_input(&mut edit.name)
                .placeholder(name_label)
                .w_fill();
            ui.text_input(&mut edit.base_url)
                .placeholder(base_label)
                .w_fill();
            ui.text_input(&mut edit.api_key)
                .password()
                .placeholder(key_label)
                .w_fill();
            ui.text_input(&mut edit.key_env)
                .placeholder(env_label)
                .w_fill();

            ui.row().justify_end().gap(SPACE_2).children(|ui| {
                if ui.button(cancel_label).ghost().clicked() {
                    ui.close_dialog("provider-edit");
                }
                if ui.button(save_label).primary().clicked() {
                    ui.close_dialog("provider-edit");
                    commit = true;
                }
            });
        });
    });
    if commit {
        // name 唯一化(原版 unique_provider_name 口径);base_url 去结尾斜杠。
        let mut name = edit.name.trim().to_owned();
        if name.is_empty() {
            name = edit.kind.preset_name().to_owned();
        }
        name = app.config.unique_provider_name(&name);
        let base_url = edit.base_url.trim().trim_end_matches('/').to_owned();
        if let Some(id) = edit.id.clone()
            && let Some(existing) = app.config.provider(&id).cloned()
        {
            let mut profile = existing;
            profile.name = name;
            profile.base_url = base_url;
            profile.api_key = edit.api_key.trim().to_owned();
            profile.key_env =
                (!edit.key_env.trim().is_empty()).then(|| edit.key_env.trim().to_owned());
            app.config.upsert_provider(profile);
        } else {
            let id = app.config.next_provider_id(edit.kind);
            let mut profile = ProviderProfile {
                id,
                name,
                kind: edit.kind,
                base_url,
                protocol: Protocol::OpenAi,
                api_key: edit.api_key.trim().to_owned(),
                key_env: (!edit.key_env.trim().is_empty()).then(|| edit.key_env.trim().to_owned()),
                enabled: Some(true),
                models: Vec::new(),
            };
            // 预设基座自带默认模型(DeepSeek/Zhipu/OpenCode Go)。
            let preset = edit.kind.preset();
            if !preset.model.is_empty() {
                profile.models.push(ModelProfile::new(preset.model));
            }
            app.config.upsert_provider(profile);
        }
        app.config.ensure_translation_model();
        save_config(app);
        app.settings_edit = None;
    } else {
        app.settings_edit = Some(edit);
    }
}
