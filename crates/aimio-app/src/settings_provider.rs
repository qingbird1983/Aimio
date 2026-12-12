//! 设置页·翻译分区:翻译引擎、免费源、并发与模型商基座(provider)管理。
//!
//! 与原版 settings_provider + settings_models 系列同一职责,cpui 组件精简复刻:
//! 基座列表(name/启用/基址摘要)→ 编辑对话框(name/base_url/api_key)→
//! 默认模型(基座 → 模型两级 select)。预设回填沿用 `ProviderKind::preset()`。

use aimio_config::{ModelProfile, Protocol, ProviderKind, ProviderProfile};
use aimio_i18n::{Text, tr};
use cpui::{IconName, Ui};

use crate::app::App;
use crate::components::{card, group_label, setting_row};
use crate::config_store::save_config;
use crate::tokens::{SPACE_1, SPACE_2, SPACE_3, SPACE_4};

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

/// 翻译分区渲染。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, app.tr(Text::SettingsGroupTranslationEngine));
    card(ui, |ui| render_engine(app, ui));
    // 基座列表自带标题行(标题 + 添加按钮)。
    render_providers(app, ui);
    group_label(ui, app.tr(Text::SettingsDefaultModel));
    card(ui, |ui| render_default_model(app, ui));

    // 编辑对话框(模态;有草稿时每帧声明)。
    render_edit_dialog(app, ui);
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

/// 基座列表:标题行(添加按钮)+ 卡片内每行 name / base_url / 启用开关 / 编辑 / 删除。
fn render_providers(app: &mut App, ui: &mut Ui<'_>) {
    ui.row().w_fill().items_center().children(|ui| {
        group_label(ui, app.tr(Text::SettingsProviders));
        ui.spacer();
        if ui
            .button(app.tr(Text::SettingsProviderAdd))
            .small()
            .icon(IconName::Plus)
            .clicked()
        {
            // 新建走预设菜单(简单版:直接建自定义实例,编辑对话框里改基址)。
            let id = app.config.next_provider_id(ProviderKind::Custom);
            let mut profile = ProviderProfile {
                id,
                name: app
                    .config
                    .unique_provider_name(ProviderKind::Custom.preset_name()),
                kind: ProviderKind::Custom,
                base_url: String::new(),
                protocol: Protocol::OpenAi,
                api_key: String::new(),
                key_env: None,
                enabled: Some(true),
                models: Vec::new(),
            };
            let edit_id = profile.id.clone();
            app.config.upsert_provider(std::mem::take(&mut profile));
            save_config(app);
            app.settings_edit = Some(new_edit(Some(&edit_id), app));
        }
    });

    let mut remove: Option<String> = None;
    card(ui, |ui| {
        for provider in app.config.providers.clone() {
            ui.row()
                .w_fill()
                .items_center()
                .gap(SPACE_2)
                .px(SPACE_4)
                .py(SPACE_3)
                .children(|ui| {
                    let mut enabled = provider.is_enabled();
                    ui.switch(&mut enabled, "");
                    if enabled != provider.is_enabled()
                        && let Some(slot) = app
                            .config
                            .providers
                            .iter_mut()
                            .find(|slot| slot.id == provider.id)
                    {
                        slot.enabled = Some(enabled);
                        save_config(app);
                    }
                    ui.column().w_fill().gap(SPACE_1).children(|ui| {
                        ui.text(provider.name.clone());
                        let small = ui.theme().font_size_sm;
                        ui.text(provider.base_url.clone()).muted().text_size(small);
                    });
                    if ui.button("").ghost().small().icon(IconName::Edit).clicked() {
                        app.settings_edit = Some(new_edit(Some(&provider.id), app));
                    }
                    if ui
                        .button("")
                        .ghost()
                        .small()
                        .icon(IconName::Trash)
                        .clicked()
                    {
                        remove = Some(provider.id.clone());
                    }
                });
        }
        if app.config.providers.is_empty() {
            ui.column().w_fill().p(SPACE_4).children(|ui| {
                ui.text(app.tr(Text::SettingsProviderEmpty)).muted();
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
