//! 设置页 › 翻译(原版 `settings_translation.rs`)。
//!
//! 引擎分段只决定用哪一类服务;免费源与大模型各自记住选择,模型商本身在「模型」页管理。
//! 全局组:默认呈现方式 / 并发段数 / 清除译文缓存。

use aimio_config::{DefaultTranslation, TranslationEngine};
use aimio_i18n::t;
use cpui::Ui;

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{card, group_label, row_divider, setting_row};

/// 并发档位(1 = 串行)。
const CONCURRENCY_CHOICES: [u32; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let engine = app.config.features.translation.engine;
    let has_models = app.config.providers.iter().any(|provider| {
        provider.is_enabled() && provider.models.iter().any(|model| model.is_enabled())
    });
    let testing = app.probe_rx.is_some();
    // 同页下拉（免费源/模型商/模型，自研与原生）统一宽度：按全部可选内容取最大需求，
    // 长模型名不截断、行尾对勾不挤边；切换引擎/模型商不跳宽。
    let width = select_width(app, ui);

    group_label(ui, t!("settings-group-translation-engine"));
    card(ui, |ui| {
        engine_row(app, ui, engine);
        row_divider(ui);
        match engine {
            TranslationEngine::Free => {
                free_source_row(app, ui, width);
                row_divider(ui);
                test_row(app, ui, testing, "settings-test-free-desc");
            }
            TranslationEngine::Model if has_models => {
                provider_row(app, ui, width);
                row_divider(ui);
                model_row(app, ui, width);
                row_divider(ui);
                test_row(app, ui, testing, "settings-test-model-desc");
                row_divider(ui);
                disable_reasoning_row(app, ui);
            }
            TranslationEngine::Model => no_model_row(app, ui),
        }
    });

    group_label(ui, t!("settings-group-translation-global"));
    card(ui, |ui| {
        setting_row(
            ui,
            t!("settings-default-translation"),
            t!("settings-default-translation-desc"),
            |ui| {
                let mut mode = app.config.default_translation;
                ui.segmented(&mut mode)
                    .aria_label(t!("settings-default-translation"))
                    .children(|group| {
                        group.item(DefaultTranslation::Replace, t!("menu-translation-view"));
                        group.item(
                            DefaultTranslation::SideBySide,
                            t!("menu-translation-side-by-side-short"),
                        );
                    });
                if mode != app.config.default_translation {
                    app.config.default_translation = mode;
                    app.translation_side_by_side = mode == DefaultTranslation::SideBySide;
                    // 译文视图开着时立即按新模式重建(设置页改动即刻生效)。
                    if app.translation_on {
                        app.rebuild_translation_projection();
                    }
                    save_config(app);
                }
            },
        );
        row_divider(ui);
        setting_row(
            ui,
            t!("settings-concurrency"),
            t!("settings-concurrency-desc"),
            |ui| {
                let serial = t!("settings-concurrency-serial").to_string();
                let labels: Vec<(u32, String)> = CONCURRENCY_CHOICES
                    .iter()
                    .map(|choice| {
                        let label = if *choice == 1 {
                            serial.clone()
                        } else {
                            choice.to_string()
                        };
                        (*choice, label)
                    })
                    .collect();
                let mut value = app.config.translation_concurrency();
                ui.segmented(&mut value)
                    .aria_label(t!("settings-concurrency"))
                    .children(|group| {
                        for (choice, label) in &labels {
                            group.item(*choice, label.as_str());
                        }
                    });
                if value != app.config.translation_concurrency() {
                    app.config.features.translation.concurrency = Some(value);
                    save_config(app);
                }
            },
        );
        row_divider(ui);
        setting_row(
            ui,
            t!("commands-clear-cache"),
            t!("commands-clear-cache-row-desc"),
            |ui| {
                if ui
                    .button(t!("commands-clear-cache-button"))
                    .outline()
                    .clicked()
                {
                    app.clear_cache_confirm = true;
                }
            },
        );
    });
}

/// 本页下拉统一宽度：测量免费源、启用模型商及其全部启用模型的显示名，
/// 原生模型下拉（无图标）与自研免费源/模型商下拉（带 logo）取共同最大值。
fn select_width(app: &App, ui: &Ui<'_>) -> f32 {
    let mut texts: Vec<(String, bool)> = aimio_translate::FreeSource::ALL
        .iter()
        .map(|source| (source.display_name().to_owned(), true))
        .collect();
    for provider in app.config.providers.iter().filter(|provider| {
        provider.is_enabled() && provider.models.iter().any(|model| model.is_enabled())
    }) {
        texts.push((provider.name.clone(), true));
        for model in provider.models.iter().filter(|model| model.is_enabled()) {
            let name = if model.name.is_empty() {
                model.id.clone()
            } else {
                model.name.clone()
            };
            texts.push((name, false));
        }
    }
    crate::ui::components::uniform_select_width(
        ui,
        texts
            .iter()
            .map(|(label, leading)| (label.as_str(), *leading)),
    )
}

/// 第一行:免费源 / 大模型分段。
fn engine_row(app: &mut App, ui: &mut Ui<'_>, engine: TranslationEngine) {
    let (free_label, model_label) = (t!("settings-engine-free"), t!("settings-engine-model"));
    let label = t!("settings-translation-service");
    let desc = t!("settings-translation-service-desc");
    setting_row(ui, label, desc, |ui| {
        let mut value = engine;
        ui.segmented(&mut value)
            .aria_label(t!("settings-translation-service"))
            .children(|group| {
                group.item(TranslationEngine::Free, free_label);
                group.item(TranslationEngine::Model, model_label);
            });
        if value != engine {
            app.config.features.translation.engine = value;
            save_config(app);
        }
    });
}

/// 免费源分支:服务商下拉(内建两种,无需 key),选项与触发都带官方彩色 logo。
fn free_source_row(app: &mut App, ui: &mut Ui<'_>, width: f32) {
    let current = app
        .config
        .features
        .translation
        .free_source
        .clone()
        .unwrap_or_else(|| aimio_translate::FreeSource::ALL[0].id().to_owned());
    let label = t!("settings-free-source");
    let desc = t!("settings-free-source-desc");
    let options: Vec<crate::ui::provider_select::Choice> = aimio_translate::FreeSource::ALL
        .iter()
        .map(|source| crate::ui::provider_select::Choice {
            value: source.id().to_owned(),
            label: source.display_name().to_owned(),
            logo_name: match source {
                aimio_translate::FreeSource::Microsoft => "microsoft".to_owned(),
                aimio_translate::FreeSource::Google => "google".to_owned(),
            },
            logo_url: String::new(),
            logo_hint: None,
        })
        .collect();
    setting_row(ui, label, desc, |ui| {
        if let Some(value) = crate::ui::provider_select::select(
            ui,
            &mut app.menu,
            "settings-free-source",
            width,
            Some(current.as_str()),
            &options,
            "",
        ) {
            app.config.features.translation.free_source = Some(value);
            save_config(app);
        }
    });
}

/// 大模型分支:模型商下拉(只列启用且含启用模型的)。
fn provider_row(app: &mut App, ui: &mut Ui<'_>, width: f32) {
    let current = app
        .config
        .translation_selection()
        .map(|(provider, _)| provider.id.clone())
        .unwrap_or_default();
    let label = t!("settings-provider");
    let desc = t!("settings-model-provider-desc");
    let options: Vec<crate::ui::provider_select::Choice> = app
        .config
        .providers
        .iter()
        .filter(|provider| {
            provider.is_enabled() && provider.models.iter().any(|model| model.is_enabled())
        })
        .map(|provider| crate::ui::provider_select::Choice {
            value: provider.id.clone(),
            label: provider.name.clone(),
            logo_name: provider.name.clone(),
            logo_url: provider.base_url.clone(),
            logo_hint: provider.models.first().map(|model| model.id.clone()),
        })
        .collect();
    setting_row(ui, label, desc, |ui| {
        let selection = if current.is_empty() {
            None
        } else {
            Some(current.as_str())
        };
        if let Some(value) = crate::ui::provider_select::select(
            ui,
            &mut app.menu,
            "settings-provider",
            width,
            selection,
            &options,
            "",
        ) {
            let first = app
                .config
                .provider(&value)
                .and_then(|provider| provider.models.iter().find(|model| model.is_enabled()))
                .map(|model| model.id.clone());
            if first.is_some() {
                let model = first.unwrap_or_default();
                app.config.set_translation_model(&value, &model);
                save_config(app);
            }
        }
    });
}

/// 大模型分支:模型下拉(当前模型商里启用的模型)。
fn model_row(app: &mut App, ui: &mut Ui<'_>, width: f32) {
    let selection = app
        .config
        .translation_selection()
        .map(|(provider, model)| (provider.id.clone(), model.id.clone()));
    let options: Vec<(String, String)> = selection
        .as_ref()
        .and_then(|(provider_id, _)| app.config.provider(provider_id))
        .map(|provider| {
            provider
                .models
                .iter()
                .filter(|model| model.is_enabled())
                .map(|model| {
                    let name = if model.name.is_empty() {
                        model.id.clone()
                    } else {
                        model.name.clone()
                    };
                    (model.id.clone(), name)
                })
                .collect()
        })
        .unwrap_or_default();
    let current = selection.map(|(_, model)| model).unwrap_or_default();
    let provider = app
        .config
        .translation_selection()
        .map(|(provider, _)| provider.id.clone());
    let label = t!("settings-model");
    let desc = t!("settings-model-desc");
    setting_row(ui, label, desc, |ui| {
        let mut value = current.clone();
        ui.select(&mut value, &options).w(width).aria_label(label);
        if value != current
            && let Some(provider) = provider.clone()
        {
            app.config.set_translation_model(&provider, &value);
            save_config(app);
        }
    });
}

/// 测试连接行:免费源测一句短翻译,模型测 `GET /models`(结果走通知行)。
fn test_row(app: &mut App, ui: &mut Ui<'_>, testing: bool, description: &'static str) {
    let label = t!("settings-test-connection");
    let button = if testing {
        t!("settings-testing").to_string()
    } else {
        label.to_string()
    };
    let mut run = false;
    setting_row(ui, label, aimio_i18n::tr(description), |ui| {
        if ui.button(button).outline().disabled(testing).clicked() {
            run = true;
        }
    });
    if !run {
        return;
    }
    match app.config.features.translation.engine {
        TranslationEngine::Free => {
            let source = app
                .config
                .features
                .translation
                .free_source
                .as_deref()
                .and_then(aimio_translate::FreeSource::from_id)
                .unwrap_or(aimio_translate::FreeSource::ALL[0]);
            crate::settings::settings_probe::test_free_source(app, ui, source);
        }
        TranslationEngine::Model => {
            let target = app.config.translation_selection().map(|(provider, model)| {
                (
                    provider.base_url.clone(),
                    provider.effective_api_key(),
                    model.id.clone(),
                )
            });
            if let Some((base_url, api_key, model)) = target {
                crate::settings::settings_probe::test_model(
                    app,
                    ui,
                    base_url,
                    api_key,
                    model,
                    app.config.translation_disable_reasoning(),
                );
            }
        }
    }
}

/// 关闭思考模式开关(只影响之后的翻译请求)。
fn disable_reasoning_row(app: &mut App, ui: &mut Ui<'_>) {
    setting_row(
        ui,
        t!("settings-disable-reasoning"),
        t!("settings-disable-thinking-desc"),
        |ui| {
            let mut value = app.config.translation_disable_reasoning();
            ui.switch(&mut value, "")
                .aria_label(t!("settings-disable-reasoning"));
            if value != app.config.translation_disable_reasoning() {
                app.config.features.translation.disable_reasoning = Some(value);
                if let Some((provider_id, model_id)) = app
                    .config
                    .features
                    .translation
                    .model
                    .as_ref()
                    .map(|reference| (reference.provider_id.clone(), reference.model_id.clone()))
                    && let Some(model) = app
                        .config
                        .provider_mut(&provider_id)
                        .and_then(|provider| provider.model_mut(&model_id))
                {
                    model.params.disable_reasoning = Some(value);
                }
                save_config(app);
            }
        },
    );
}

/// 大模型分支但没有任何可用模型商:提示 + 去模型页。
fn no_model_row(app: &mut App, ui: &mut Ui<'_>) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let hint = t!("settings-no-model-hint");
    let go = t!("settings-go-models");
    let mut open_models = false;
    ui.row()
        .w_fill()
        .min_h(crate::ui::tokens::SETTINGS_ROW_MIN_H)
        .items_center()
        .gap(crate::ui::tokens::SPACE_4)
        .px(crate::ui::tokens::SETTINGS_ROW_PAD_X)
        .py(crate::ui::tokens::SETTINGS_ROW_PAD_Y)
        .children(|ui| {
            ui.text(hint).text_size(small).text_color(muted);
            ui.spacer();
            if ui.button(go).outline().clicked() {
                open_models = true;
            }
        });
    if open_models {
        app.settings_section = crate::settings::Section::Models;
    }
}
