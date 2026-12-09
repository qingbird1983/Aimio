//! 设置页 › 翻译：翻译服务（免费源 / 大模型）与缓存。
//!
//! 引擎与具体服务分开：分段开关只决定用哪一类，两类各自记住选择（Q-039）。
//! 模型商本身在「模型」页管理；这里只决定当前翻译用谁。

use aimio_config::{DefaultTranslation, TranslationEngine};
use aimio_i18n::{Locale, Text, tr};
use aimio_translate::FreeSource;
use gpui_kit::component::{FocusableExt as _, button::Button, h_flex, switch::Switch, v_flex};
use gpui_kit::gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, WeakEntity,
    div, px,
};

use crate::app::App;
use crate::segmented::segmented;
use crate::settings_pages::divider;
use crate::settings_values::{CONCURRENCY_CHOICES, default_translation_value};
use crate::settings_view::{ChoiceKey, SettingsPageId};
use crate::settings_widgets::{
    DropdownCurrent, DropdownOption, Leading, ROW_PAD_X, card, group_title, muted, page_title,
    setting_row,
};
use crate::typography;

impl App {
    pub(crate) fn translation_page(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // 默认呈现方式（译文 / 对照）从通用页挪到这里：属于翻译偏好。
        let translation = self.mirror.default_translation.get();
        let translation_options: Vec<(SharedString, SharedString)> = vec![
            (
                default_translation_value(DefaultTranslation::Replace),
                tr(locale, Text::TranslationView).into(),
            ),
            (
                default_translation_value(DefaultTranslation::SideBySide),
                tr(locale, Text::TranslationSideBySideShort).into(),
            ),
        ];
        let translation_seg = segmented(
            "translation",
            &translation_options,
            default_translation_value(translation),
            self.seg_translation_from,
            self.choice_seg(ChoiceKey::DefaultTranslation, weak.clone()),
            cx,
        );

        // 并发段数（Q-068）：固定档位走 segmented；`1` 即串行。
        let concurrency = self.config.translation_concurrency();
        let serial = tr(locale, Text::SettingsConcurrencySerial);
        let concurrency_options: Vec<(SharedString, SharedString)> = CONCURRENCY_CHOICES
            .iter()
            .map(|choice| {
                let label = if *choice == 1 {
                    serial.into()
                } else {
                    SharedString::from(choice.to_string())
                };
                (SharedString::from(choice.to_string()), label)
            })
            .collect();
        let concurrency_seg = segmented(
            "concurrency",
            &concurrency_options,
            SharedString::from(concurrency.to_string()),
            self.seg_concurrency_from,
            self.choice_seg(ChoiceKey::Concurrency, weak.clone()),
            cx,
        );

        let mut service = card(cx).child(self.engine_row(locale, weak, cx));
        match self.config.features.translation.engine {
            TranslationEngine::Free => {
                service = service
                    .child(divider(cx))
                    .child(self.free_source_row(locale, weak, cx))
                    .child(divider(cx))
                    .child(self.test_row(locale, cx));
            }
            TranslationEngine::Model => {
                service = service.child(divider(cx));
                if self.has_model_providers() {
                    service = service
                        .child(self.provider_row(locale, weak, cx))
                        .child(divider(cx))
                        .child(self.model_row(locale, weak, cx))
                        .child(divider(cx))
                        .child(self.test_row(locale, cx))
                        .child(divider(cx))
                        .child(setting_row(
                            "disable-thinking-row",
                            tr(locale, Text::SettingsDisableReasoning),
                            tr(locale, Text::SettingsDisableThinkingDesc),
                            Switch::new("disable-thinking")
                                .checked(self.disable_reasoning())
                                .focus_ring(false)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    this.set_disable_reasoning(*checked, cx);
                                }))
                                .into_any_element(),
                            cx,
                        ));
                } else {
                    service = service.child(self.no_model_row(locale, cx));
                }
            }
        }

        v_flex()
            .w_full()
            .gap_2()
            .child(page_title(tr(locale, Text::SettingsTranslation), cx))
            .child(
                v_flex()
                    .w_full()
                    .gap_2()
                    .child(group_title(
                        tr(locale, Text::SettingsGroupTranslationEngine),
                        cx,
                    ))
                    .child(service),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_2()
                    .child(group_title(
                        tr(locale, Text::SettingsGroupTranslationGlobal),
                        cx,
                    ))
                    .child(
                        card(cx)
                            .child(setting_row(
                                "default-translation-row",
                                tr(locale, Text::SettingsDefaultTranslation),
                                tr(locale, Text::SettingsDefaultTranslationDesc),
                                translation_seg,
                                cx,
                            ))
                            .child(divider(cx))
                            .child(setting_row(
                                "concurrency-row",
                                tr(locale, Text::SettingsConcurrency),
                                tr(locale, Text::SettingsConcurrencyDesc),
                                concurrency_seg,
                                cx,
                            ))
                            .child(divider(cx))
                            .child(setting_row(
                                "clear-cache-row",
                                tr(locale, Text::ClearCache),
                                tr(locale, Text::ClearCacheRowDesc),
                                Button::new("clear-cache")
                                    .outline()
                                    .label(tr(locale, Text::ClearCacheButton))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.confirm_clear_cache(window, cx);
                                    }))
                                    .into_any_element(),
                                cx,
                            )),
                    ),
            )
            .into_any_element()
    }

    /// 第一行：免费源 / 大模型 的左右滑块。
    fn engine_row(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let options: Vec<(SharedString, SharedString)> = vec![
            (
                SharedString::from("free"),
                tr(locale, Text::SettingsEngineFree).into(),
            ),
            (
                SharedString::from("model"),
                tr(locale, Text::SettingsEngineModel).into(),
            ),
        ];
        let current: SharedString = match self.config.features.translation.engine {
            TranslationEngine::Free => "free".into(),
            TranslationEngine::Model => "model".into(),
        };
        let control = segmented(
            "engine",
            &options,
            current,
            self.seg_engine_from,
            self.choice_seg(ChoiceKey::EngineKind, weak.clone()),
            cx,
        );
        setting_row(
            "engine-row",
            tr(locale, Text::SettingsTranslationService),
            tr(locale, Text::SettingsTranslationServiceDesc),
            control,
            cx,
        )
        .into_any_element()
    }

    /// 免费源分支：带彩色服务商图标的下拉。
    fn free_source_row(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let source = self.free_source().unwrap_or(FreeSource::ALL[0]);
        let badge = tr(locale, Text::SettingsFreeBadge);
        let label = |source: FreeSource| format!("{}（{badge}）", source.label(locale));
        let options: Vec<DropdownOption> = FreeSource::ALL
            .into_iter()
            .map(|source| DropdownOption::free(source, label(source)))
            .collect();
        let control = self.setting_dropdown(
            "free-source",
            DropdownCurrent {
                value: source.id().into(),
                label: label(source).into(),
                leading: Leading::Free(source),
            },
            options,
            ChoiceKey::FreeSource,
            weak,
            cx,
        );
        setting_row(
            "free-source-row",
            tr(locale, Text::SettingsFreeSource),
            tr(locale, Text::SettingsFreeSourceDesc),
            control,
            cx,
        )
        .into_any_element()
    }

    /// 大模型分支：模型商下拉。
    fn provider_row(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selection = self.config.translation_selection();
        let options: Vec<DropdownOption> = self
            .config
            .providers
            .iter()
            .filter(|provider| {
                provider.is_enabled() && provider.models.iter().any(|model| model.is_enabled())
            })
            .map(|provider| DropdownOption::provider(provider, provider.name.clone()))
            .collect();
        let (current, label, leading) = match selection {
            Some((provider, _)) => (
                provider.id.clone(),
                provider.name.clone(),
                Leading::Provider {
                    name: provider.name.clone().into(),
                    base_url: provider.base_url.clone().into(),
                },
            ),
            None => (
                String::new(),
                tr(locale, Text::SettingsDefaultModelEmpty).to_owned(),
                Leading::None,
            ),
        };
        let control = self.setting_dropdown(
            "model-provider",
            DropdownCurrent {
                value: current.into(),
                label: label.into(),
                leading,
            },
            options,
            ChoiceKey::DefaultProvider,
            weak,
            cx,
        );
        setting_row(
            "model-provider-row",
            tr(locale, Text::SettingsProvider),
            tr(locale, Text::SettingsModelProviderDesc),
            control,
            cx,
        )
        .into_any_element()
    }

    /// 大模型分支：模型下拉（只列当前模型商里启用的模型）。
    fn model_row(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selection = self.config.translation_selection();
        let options: Vec<DropdownOption> = selection
            .map(|(provider, _)| {
                provider
                    .models
                    .iter()
                    .filter(|model| model.is_enabled())
                    .map(|model| DropdownOption::new(model.id.clone(), model.name.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let current = selection
            .map(|(_, model)| model.id.clone())
            .unwrap_or_default();
        let label = selection
            .map(|(_, model)| model.name.clone())
            .unwrap_or_else(|| tr(locale, Text::SettingsDefaultModelEmpty).to_owned());
        let control = self.setting_dropdown(
            "default-model",
            DropdownCurrent::new(current, label),
            options,
            ChoiceKey::DefaultModel,
            weak,
            cx,
        );
        setting_row(
            "default-model-row",
            tr(locale, Text::SettingsModel),
            tr(locale, Text::SettingsModelDesc),
            control,
            cx,
        )
        .into_any_element()
    }

    /// 测试连接行：免费源测一次短翻译，模型测 `GET /models`。
    fn test_row(&self, locale: Locale, cx: &mut Context<Self>) -> AnyElement {
        let running = self.testing;
        let button = if running {
            Button::new("test-connection")
                .outline()
                .label(tr(locale, Text::SettingsTesting))
        } else {
            Button::new("test-connection")
                .outline()
                .label(tr(locale, Text::TestConnection))
                .on_click(cx.listener(|this, _, _, cx| match this.engine_kind() {
                    TranslationEngine::Free => {
                        if let Some(source) = this.free_source() {
                            this.test_free_source(source, cx);
                        }
                    }
                    TranslationEngine::Model => this.test_current_model(cx),
                }))
        };
        let description = match self.config.features.translation.engine {
            TranslationEngine::Free => Text::SettingsTestFreeDesc,
            TranslationEngine::Model => Text::SettingsTestModelDesc,
        };
        setting_row(
            "test-connection-row",
            tr(locale, Text::TestConnection),
            tr(locale, description),
            button.into_any_element(),
            cx,
        )
        .into_any_element()
    }

    /// 大模型分支但没有任何可用模型商：空态 + 去模型页。
    fn no_model_row(&self, locale: Locale, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .w_full()
            .min_h(px(62.))
            .px(px(ROW_PAD_X))
            .py(px(17.))
            .items_center()
            .justify_between()
            .gap(px(16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(typography::small())
                    .text_color(muted(cx))
                    .child(tr(locale, Text::SettingsNoModelHint)),
            )
            .child(
                Button::new("go-models")
                    .outline()
                    .label(tr(locale, Text::SettingsGoModels))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings_page = SettingsPageId::Models;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn has_model_providers(&self) -> bool {
        self.config.providers.iter().any(|provider| {
            provider.is_enabled() && provider.models.iter().any(|model| model.is_enabled())
        })
    }
}
