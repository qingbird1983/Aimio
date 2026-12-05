//! 设置页 › 翻译：provider 地址 / 模型 / key / 思考模式 / 清除缓存。

use gpui_kit::component::{button::Button, h_flex, input::Input, switch::Switch, v_flex};
use gpui_kit::gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, px,
};
use loommd_config::ProviderKind;
use loommd_i18n::{Locale, Text, tr};

use crate::app::App;
use crate::settings_pages::{current_label, divider};
use crate::settings_view::{ChoiceKey, provider_kind_value};
use crate::settings_widgets::{DropdownCurrent, card, group_title, setting_row};

impl App {
    pub(crate) fn translation_page(&self, locale: Locale, cx: &mut Context<Self>) -> AnyElement {
        let disable_reasoning = self.mirror.disable_reasoning.get();
        let api_key = self.api_key_input.clone();
        let base_url = self.settings_base_url.clone();
        let model = self.settings_model.clone();
        let weak = cx.weak_entity();
        let kind_options: Vec<(SharedString, SharedString)> = ProviderKind::ALL
            .iter()
            .map(|kind| {
                let label = match kind {
                    ProviderKind::DeepSeek => Text::ProviderDeepSeek,
                    ProviderKind::OpenCodeGo => Text::ProviderOpenCodeGo,
                    ProviderKind::ZhipuGlm => Text::ProviderZhipuGlm,
                    ProviderKind::Custom => Text::ProviderCustom,
                };
                (provider_kind_value(*kind).into(), tr(locale, label).into())
            })
            .collect();
        let kind_value: SharedString = provider_kind_value(self.config.provider.kind).into();
        let provider = self.setting_dropdown(
            "provider-kind",
            DropdownCurrent {
                value: kind_value.clone(),
                label: current_label(&kind_options, &kind_value),
            },
            kind_options,
            ChoiceKey::Provider,
            &weak,
            cx,
        );
        let model_options: Vec<(SharedString, SharedString)> = self
            .fetched_models
            .iter()
            .map(|id| (id.clone().into(), id.clone().into()))
            .collect();
        let model_value: SharedString = self
            .config
            .provider
            .model
            .clone()
            .unwrap_or_default()
            .into();
        // 拉取成功后出现：从这里挑一个填进模型框（仍保留手填）。
        let model_list = (!model_options.is_empty()).then(|| {
            let list = self.setting_dropdown(
                "fetched-model",
                DropdownCurrent {
                    value: model_value.clone(),
                    label: current_label(&model_options, &model_value),
                },
                model_options,
                ChoiceKey::FetchedModel,
                &weak,
                cx,
            );
            v_flex()
                .child(divider(cx))
                .child(setting_row(
                    "model-list-row",
                    tr(locale, Text::SettingsModelList),
                    tr(locale, Text::SettingsModelListDesc),
                    list,
                    cx,
                ))
                .into_any_element()
        });
        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsTranslation), cx))
            .child(
                card(cx)
                    .child(setting_row(
                        "provider-kind-row",
                        tr(locale, Text::SettingsProvider),
                        tr(locale, Text::SettingsProviderDesc),
                        provider,
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "base-url-row",
                        tr(locale, Text::SettingsBaseUrl),
                        tr(locale, Text::SettingsBaseUrlDesc),
                        Input::new(&base_url)
                            .focus_bordered(false)
                            .w(px(360.))
                            .text_size(crate::typography::text())
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "model-row",
                        tr(locale, Text::SettingsModel),
                        SharedString::from(""),
                        Input::new(&model)
                            .focus_bordered(false)
                            .w(px(360.))
                            .text_size(crate::typography::text())
                            .into_any_element(),
                        cx,
                    ))
                    .children(model_list)
                    .child(divider(cx))
                    .child(setting_row(
                        "api-key-row",
                        tr(locale, Text::SettingsApiKey),
                        tr(locale, Text::SettingsApiKeyDesc),
                        Input::new(&api_key)
                            .focus_bordered(false)
                            .mask_toggle()
                            .w(px(360.))
                            .text_size(crate::typography::text())
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "reasoning-row",
                        tr(locale, Text::SettingsDisableReasoning),
                        tr(locale, Text::SettingsDisableReasoningDesc),
                        Switch::new("settings-reasoning")
                            .checked(disable_reasoning)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.set_disable_reasoning(*checked, cx);
                            }))
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "provider-models-row",
                        tr(locale, Text::FetchModels),
                        tr(locale, Text::FetchModelsDesc),
                        h_flex()
                            .gap(px(8.))
                            .child(
                                Button::new("fetch-models")
                                    .outline()
                                    .label(tr(locale, Text::FetchModels))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.fetch_models(window, cx);
                                    }))
                                    .into_any_element(),
                            )
                            .child(
                                Button::new("test-connection")
                                    .outline()
                                    .label(tr(locale, Text::TestConnection))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.test_connection(cx);
                                    }))
                                    .into_any_element(),
                            )
                            .into_any_element(),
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
            )
            .into_any_element()
    }
}
