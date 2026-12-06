//! 设置页 › 模型（Q-038）：默认模型级联、模型商列表、新建 / 编辑弹窗。
//!
//! 弹窗内容是一个独立实体 [`ProviderEditor`]，避免在 `App::render` 里读自身实体
//! （P-010 坑 2）；保存时经 `WeakEntity<App>` 写配置并重建 provider。

use std::cell::Cell;

use gpui_kit::AppContext as _;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, Focusable as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, WeakEntity, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_config::{ProviderKind, ProviderProfile};
use loommd_i18n::{Locale, Text, fill, tr};

use crate::app::App;
use crate::settings_pages::{current_label, divider};
use crate::settings_view::ChoiceKey;
use crate::settings_widgets::{DropdownCurrent, card, group_title, muted, setting_row};
use crate::typography;

/// 弹窗宽度：容纳地址 / key 与模型列表，又不至于占满窗口。
const EDITOR_WIDTH: f32 = 620.;
/// 表单左侧标签列宽。
const LABEL_WIDTH: f32 = 92.;

impl App {
    /// 「模型」页：默认模型卡 + 模型商列表。
    pub(crate) fn models_page(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let config = &self.config;
        let selection = config.default_selection();
        let provider_options: Vec<(SharedString, SharedString)> = config
            .providers
            .iter()
            .filter(|provider| !provider.models.is_empty())
            .map(|provider| (provider.id.clone().into(), provider.name.clone().into()))
            .collect();
        let provider_current: SharedString = selection
            .map(|(provider, _)| provider.id.clone())
            .unwrap_or_default()
            .into();
        let default_provider: AnyElement = if provider_options.is_empty() {
            div()
                .text_size(typography::text())
                .text_color(muted(cx))
                .child(tr(locale, Text::SettingsDefaultModelEmpty))
                .into_any_element()
        } else {
            self.setting_dropdown(
                "default-provider",
                DropdownCurrent {
                    value: provider_current.clone(),
                    label: current_label(&provider_options, &provider_current),
                },
                provider_options,
                ChoiceKey::DefaultProvider,
                weak,
                cx,
            )
        };
        let model_options: Vec<(SharedString, SharedString)> = selection
            .map(|(provider, _)| {
                provider
                    .models
                    .iter()
                    .map(|model| (model.id.clone().into(), model.id.clone().into()))
                    .collect()
            })
            .unwrap_or_default();
        let model_value: SharedString = selection
            .map(|(_, model)| model.id.clone())
            .unwrap_or_default()
            .into();
        let default_model: AnyElement = if model_options.is_empty() {
            // 没有模型商时上面已经显示一次「未配置模型」，这里不再重复。
            div().into_any_element()
        } else {
            self.setting_dropdown(
                "default-model",
                DropdownCurrent {
                    value: model_value.clone(),
                    label: current_label(&model_options, &model_value),
                },
                model_options,
                ChoiceKey::DefaultModel,
                weak,
                cx,
            )
        };
        let has_providers = !config.providers.is_empty();
        let defaults = setting_row(
            "default-model-row",
            tr(locale, Text::SettingsDefaultModel),
            tr(locale, Text::SettingsDefaultModelDesc),
            h_flex()
                .gap(px(8.))
                .child(default_provider)
                .child(default_model)
                .into_any_element(),
            cx,
        );

        let mut rows: Vec<AnyElement> = Vec::with_capacity(config.providers.len());
        for provider in &config.providers {
            let is_default = selection.is_some_and(|(selected, _)| selected.id == provider.id);
            let mut controls = h_flex().flex_shrink_0().gap(px(6.));
            controls = controls.child(
                Button::new(format!("edit-provider-{}", provider.id))
                    .ghost()
                    .small()
                    .label(tr(locale, Text::SettingsEdit))
                    .on_click(cx.listener({
                        let id = provider.id.clone();
                        move |this, _, window, cx| {
                            this.open_provider_editor(Some(id.clone()), window, cx);
                        }
                    })),
            );
            controls = controls.child(
                Button::new(format!("delete-provider-{}", provider.id))
                    .ghost()
                    .small()
                    .label(tr(locale, Text::SettingsDelete))
                    .on_click(cx.listener({
                        let id = provider.id.clone();
                        let name = provider.name.clone();
                        move |this, _, window, cx| {
                            this.confirm_remove_provider(id.clone(), name.clone(), window, cx);
                        }
                    })),
            );
            let count = provider.models.len();
            let count_text = if count == 0 {
                tr(locale, Text::SettingsProviderNoModels).to_owned()
            } else {
                fill(
                    tr(locale, Text::SettingsProviderModelsCount),
                    &[("count", &count.to_string())],
                )
            };
            rows.push(
                h_flex()
                    .w_full()
                    .min_h(px(56.))
                    .items_center()
                    .gap(px(12.))
                    .px(px(18.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                h_flex()
                                    .gap(px(8.))
                                    .items_center()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(typography::text())
                                            .font_weight(typography::ROW_WEIGHT)
                                            .child(provider.name.clone()),
                                    )
                                    .when(is_default, |this| {
                                        this.child(
                                            div()
                                                .text_size(typography::small())
                                                .text_color(cx.theme().primary)
                                                .child(tr(
                                                    locale,
                                                    Text::SettingsProviderDefaultBadge,
                                                )),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(typography::small())
                                    .text_color(muted(cx))
                                    .child(format!("{} · {count_text}", provider_host(provider))),
                            ),
                    )
                    .child(controls)
                    .into_any_element(),
            );
        }

        let list: AnyElement = if has_providers {
            card(cx)
                .children(rows)
                .child(divider(cx))
                .child(
                    div().p(px(12.)).child(
                        h_flex().w_full().justify_end().child(
                            Button::new("new-provider")
                                .primary()
                                .label(tr(locale, Text::SettingsNewProvider))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_provider_editor(None, window, cx);
                                })),
                        ),
                    ),
                )
                .into_any_element()
        } else {
            card(cx)
                .child(
                    v_flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(18.))
                        .py(px(28.))
                        .child(
                            div()
                                .text_size(typography::title())
                                .font_weight(typography::HEADING_WEIGHT)
                                .child(tr(locale, Text::SettingsNoProviders)),
                        )
                        .child(
                            div()
                                .text_size(typography::small())
                                .text_color(muted(cx))
                                .child(tr(locale, Text::SettingsNoProvidersDesc)),
                        ),
                )
                .child(divider(cx))
                .child(setting_row(
                    "new-provider-row",
                    "",
                    "",
                    Button::new("new-provider-empty")
                        .primary()
                        .label(tr(locale, Text::SettingsNewProvider))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_provider_editor(None, window, cx);
                        }))
                        .into_any_element(),
                    cx,
                ))
                .into_any_element()
        };

        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsModels), cx))
            .child(card(cx).child(defaults))
            .child(list)
            .into_any_element()
    }

    /// 打开新建 / 编辑弹窗。`provider_id` 为 `None` 时是新建。
    pub(crate) fn open_provider_editor(
        &mut self,
        provider_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let editing = provider_id.is_some();
        let (kind, id, name, base_url, api_key, models) = match provider_id
            .as_deref()
            .and_then(|id| self.config.provider(id))
        {
            Some(provider) => (
                provider.kind,
                provider.id.clone(),
                provider.name.clone(),
                provider.base_url.clone(),
                provider.api_key.clone(),
                provider.models.clone(),
            ),
            None => {
                let kind = ProviderKind::DeepSeek;
                let preset = kind.preset();
                (
                    kind,
                    self.config.next_provider_id(kind),
                    self.config.unique_provider_name(kind.preset_name()),
                    preset.base_url.to_owned(),
                    String::new(),
                    Vec::new(),
                )
            }
        };
        let app_weak = cx.weak_entity();
        let editor = cx.new(|cx| {
            ProviderEditor::new(
                app_weak, locale, editing, kind, id, name, base_url, api_key, models, window, cx,
            )
        });
        let title = if editing {
            tr(locale, Text::SettingsProviderEditorEdit)
        } else {
            tr(locale, Text::SettingsProviderEditorNew)
        };
        let first_frame = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first_frame.replace(false) {
                let handle = editor.read(cx).api_key.read(cx).focus_handle(cx);
                handle.focus(window, cx);
            }
            dialog
                .title(title)
                .w(px(EDITOR_WIDTH))
                .overlay_closable(false)
                .child(editor.clone())
        });
    }

    /// 删除确认；默认模型回退由 `Config::remove_provider` 负责。
    fn confirm_remove_provider(
        &mut self,
        id: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let weak = cx.weak_entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let weak = weak.clone();
            let id = id.clone();
            alert
                .title(tr(locale, Text::SettingsDeleteTitle))
                .description(fill(
                    tr(locale, Text::SettingsDeleteDesc),
                    &[("name", &name)],
                ))
                .show_cancel(true)
                .ok_text(tr(locale, Text::SettingsDeleteConfirm))
                .on_ok({
                    let weak = weak.clone();
                    let id = id.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, cx| this.remove_provider(&id, cx))
                            .ok();
                        true
                    }
                })
        });
    }
}

/// 模型商 URL 只显示主机部分；空地址显示占位。
fn provider_host(provider: &ProviderProfile) -> String {
    provider
        .base_url
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}

mod editor;
mod fetch;
mod view;

use editor::ProviderEditor;
