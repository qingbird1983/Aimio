//! 设置页 › 模型（Q-038）：默认模型级联、模型商列表、目录状态、新建 / 编辑弹窗。
//!
//! 形态对齐 Loom / PI-Desktop：每个模型商一张卡片，左侧品牌标识，右侧启用开关与
//! 「…」菜单（编辑 / 测试连接 / 删除）；底部是 models.dev 目录状态与手动更新。
//! 弹窗内容是一个独立实体 [`ProviderEditor`]（见 `editor.rs`）。

use std::cell::Cell;

use gpui_kit::AppContext as _;
use gpui_kit::assets::IconName;
use gpui_kit::base::Popover;
use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    switch::Switch,
    v_flex,
};
use gpui_kit::gpui::{
    Anchor, AnyElement, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity,
    Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_config::{Protocol, ProviderKind, ProviderProfile};
use loommd_i18n::{Locale, Text, fill, tr};

use crate::app::App;
use crate::more_menu::{MENU_WIDTH, menu_item};
use crate::provider_logo::provider_logo;
use crate::settings_pages::current_label;
use crate::settings_view::ChoiceKey;
use crate::settings_widgets::{DropdownCurrent, card, group_title, muted, setting_row};
use crate::sidebar::hover_fills;
use crate::title_bar::icon;
use crate::typography;

/// 弹窗宽度：左右两栏（可用模型 / 已添加模型）需要更宽。
const EDITOR_WIDTH: f32 = 960.;
/// 表单左侧标签列宽。
const LABEL_WIDTH: f32 = 92.;
/// 服务卡片的品牌标识尺寸。
const LOGO_SIZE: f32 = 24.;

impl App {
    /// 「模型」页：默认模型卡 + 服务卡片列表 + 目录状态。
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
            .filter(|provider| {
                provider.is_enabled() && provider.models.iter().any(|model| model.is_enabled())
            })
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
                    .filter(|model| model.is_enabled())
                    .map(|model| (model.id.clone().into(), model.id.clone().into()))
                    .collect()
            })
            .unwrap_or_default();
        let model_value: SharedString = selection
            .map(|(_, model)| model.id.clone())
            .unwrap_or_default()
            .into();
        let default_model: AnyElement = if model_options.is_empty() {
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

        let mut rows: Vec<AnyElement> = Vec::with_capacity(config.providers.len());
        for provider in &config.providers {
            let id = provider.id.clone();
            let name = provider.name.clone();
            let is_default = selection.is_some_and(|(selected, _)| selected.id == provider.id);
            let enabled = provider.is_enabled();
            let model_count = provider.models.len();

            let identity = v_flex()
                .id(format!("provider-identity-{}", provider.id))
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .cursor_pointer()
                .child(
                    h_flex()
                        .gap(px(8.))
                        .items_center()
                        .child(
                            div()
                                .truncate()
                                .text_size(typography::text())
                                .font_weight(typography::ROW_WEIGHT)
                                .child(name.clone()),
                        )
                        .when(is_default, |this| {
                            this.child(
                                div()
                                    .text_size(typography::small())
                                    .text_color(cx.theme().primary)
                                    .child(tr(locale, Text::SettingsProviderDefaultBadge)),
                            )
                        }),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(typography::small())
                        .text_color(muted(cx))
                        .child(format!(
                            "{} · {}",
                            provider_host(provider),
                            fill(
                                tr(locale, Text::SettingsProviderModelsCount),
                                &[("count", &model_count.to_string())]
                            )
                        )),
                )
                .on_click(cx.listener({
                    let id = id.clone();
                    move |this, _, window, cx| {
                        this.open_provider_editor(Some(id.clone()), window, cx);
                    }
                }));

            let menu = self.provider_menu(locale, weak, provider, cx);

            rows.push(
                card(cx)
                    .child(
                        h_flex()
                            .w_full()
                            .min_h(px(62.))
                            .items_center()
                            .gap(px(12.))
                            .px(px(16.))
                            .child(provider_logo(provider, LOGO_SIZE, cx))
                            .child(identity)
                            .when(!enabled, |this| {
                                this.child(
                                    div()
                                        .text_size(typography::small())
                                        .text_color(muted(cx))
                                        .child(tr(locale, Text::SettingsProviderDisabled)),
                                )
                            })
                            .child(
                                Switch::new(format!("provider-toggle-{}", provider.id))
                                    .checked(enabled)
                                    .cursor_pointer()
                                    .on_click(cx.listener({
                                        let id = provider.id.clone();
                                        move |this, checked: &bool, _, cx| {
                                            this.set_provider_enabled(&id, *checked, cx);
                                        }
                                    })),
                            )
                            .child(menu),
                    )
                    .into_any_element(),
            );
        }

        let catalog_line = if self.catalog.is_empty() {
            tr(locale, Text::SettingsCatalogEmpty).to_owned()
        } else {
            let base = fill(
                tr(locale, Text::SettingsCatalogLine),
                &[("count", &self.catalog.len().to_string())],
            );
            match self.catalog_age_days() {
                Some(0) => format!("{base} · {}", tr(locale, Text::SettingsCatalogToday)),
                Some(days) => format!(
                    "{base} · {}",
                    fill(
                        tr(locale, Text::SettingsCatalogUpdated),
                        &[("days", &days.to_string())]
                    )
                ),
                None => base,
            }
        };
        let refresh = if self.catalog_loading {
            Button::new("catalog-refresh")
                .outline()
                .label(tr(locale, Text::SettingsCatalogUpdating))
        } else {
            Button::new("catalog-refresh")
                .outline()
                .label(tr(locale, Text::SettingsCatalogUpdate))
                .on_click(cx.listener(|this, _, _, cx| this.refresh_catalog(cx)))
        };
        let catalog_card = card(cx)
            .child(
                h_flex()
                    .w_full()
                    .min_h(px(54.))
                    .px(px(16.))
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(typography::small())
                            .text_color(muted(cx))
                            .child(catalog_line),
                    )
                    .child(refresh),
            )
            .children(self.catalog_error.as_ref().map(|error| {
                div()
                    .px(px(16.))
                    .pb(px(10.))
                    .text_size(typography::small())
                    .text_color(cx.theme().danger)
                    .child(fill(
                        tr(locale, Text::SettingsCatalogFailed),
                        &[("error", error)],
                    ))
            }));

        v_flex()
            .w_full()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(group_title(tr(locale, Text::SettingsModels), cx))
                    .child(
                        Button::new("new-provider")
                            .primary()
                            .label(tr(locale, Text::SettingsAddProvider))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_service_picker(window, cx);
                            })),
                    ),
            )
            .child(
                card(cx).child(setting_row(
                    "default-model-row",
                    tr(locale, Text::SettingsDefaultModel),
                    tr(locale, Text::SettingsDefaultModelDesc),
                    h_flex()
                        .gap(px(8.))
                        .child(default_provider)
                        .child(default_model)
                        .into_any_element(),
                    cx,
                )),
            )
            .when(rows.is_empty(), |this| {
                this.child(
                    card(cx).child(
                        v_flex()
                            .items_center()
                            .gap(px(6.))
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
                    ),
                )
            })
            .children(rows)
            .child(catalog_card)
            .into_any_element()
    }

    /// 服务卡片右侧的「…」菜单：编辑 / 测试连接 / 删除。
    fn provider_menu(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        provider: &ProviderProfile,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = provider.id.clone();
        let name = provider.name.clone();
        let weak = weak.clone();
        Popover::new(format!("provider-menu-{}", provider.id))
            .anchor(Anchor::TopRight)
            .trigger_with({
                let color = muted(cx);
                move |_open, _window, cx| {
                    let (hover, _) = hover_fills(cx);
                    div()
                        .id("provider-menu-trigger")
                        .w(px(28.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(move |this| this.bg(hover))
                        .child(icon(IconName::Ellipsis, 16., color))
                        .into_any_element()
                }
            })
            .content({
                let weak = weak.clone();
                move |_, _, cx| {
                    let (hover, _) = hover_fills(cx);
                    let color = cx.theme().foreground;
                    let edit_weak = weak.clone();
                    let test_weak = weak.clone();
                    let delete_weak = weak.clone();
                    let edit_id = id.clone();
                    let test_id = id.clone();
                    let delete_id = id.clone();
                    let delete_name = name.clone();
                    v_flex()
                        .min_w(px(MENU_WIDTH))
                        .p(px(4.))
                        .rounded(px(10.))
                        .bg(cx.theme().popover)
                        .border_1()
                        .border_color(cx.theme().border)
                        .shadow_lg()
                        .child(menu_item(
                            "provider-menu-edit",
                            None,
                            tr(locale, Text::SettingsEdit).into(),
                            false,
                            hover,
                            color,
                            move |_, window, app| {
                                edit_weak
                                    .update(app, |this, cx| {
                                        this.settings_dropdown = None;
                                        this.open_provider_editor(
                                            Some(edit_id.clone()),
                                            window,
                                            cx,
                                        );
                                    })
                                    .ok();
                            },
                        ))
                        .child(menu_item(
                            "provider-menu-test",
                            None,
                            tr(locale, Text::TestConnection).into(),
                            false,
                            hover,
                            color,
                            move |_, _, app| {
                                test_weak
                                    .update(app, |this, cx| {
                                        this.settings_dropdown = None;
                                        this.test_provider(&test_id, cx);
                                    })
                                    .ok();
                            },
                        ))
                        .child(menu_item(
                            "provider-menu-delete",
                            None,
                            tr(locale, Text::SettingsDelete).into(),
                            false,
                            hover,
                            cx.theme().danger,
                            move |_, window, app| {
                                delete_weak
                                    .update(app, |this, cx| {
                                        this.settings_dropdown = None;
                                        this.confirm_remove_provider(
                                            delete_id.clone(),
                                            delete_name.clone(),
                                            window,
                                            cx,
                                        );
                                    })
                                    .ok();
                            },
                        ))
                        .into_any_element()
                }
            })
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
        let (kind, protocol, enabled, key_env, id, name, base_url, api_key, models) =
            match provider_id
                .as_deref()
                .and_then(|id| self.config.provider(id))
            {
                Some(provider) => (
                    provider.kind,
                    provider.protocol,
                    provider.enabled,
                    provider.key_env.clone(),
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
                        Protocol::default(),
                        None,
                        None,
                        self.config.next_provider_id(kind),
                        self.config.unique_provider_name(kind.preset_name()),
                        preset.base_url.to_owned(),
                        String::new(),
                        Vec::new(),
                    )
                }
            };
        let app_weak = cx.weak_entity();
        let catalog = loommd_translate::catalog_models_for(&self.catalog, &name, &base_url);
        let editor = cx.new(|cx| {
            ProviderEditor::new(
                app_weak, locale, editing, kind, protocol, enabled, key_env, id, name, base_url,
                api_key, models, catalog, window, cx,
            )
        });
        let title = if editing {
            tr(locale, Text::SettingsProviderEditorEdit)
        } else {
            tr(locale, Text::SettingsProviderEditorNew)
        };
        self.present_editor(editor, title, window, cx);
    }

    /// 打开「添加服务」弹窗（筛选预设服务的网格）。
    pub(crate) fn open_service_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let locale = self.locale;
        let app_weak = cx.weak_entity();
        let picker = cx.new(|cx| ServicePicker::new(app_weak, locale, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(tr(locale, Text::SettingsAddService))
                .w(px(760.))
                .child(picker.clone())
        });
    }

    /// 从「添加服务」选中一个预设：新建实例并直接进入编辑弹窗。
    pub(crate) fn open_provider_editor_from_preset(
        &mut self,
        name: String,
        base_url: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let kind = match name.as_str() {
            "DeepSeek" => ProviderKind::DeepSeek,
            "OpenCode Go" => ProviderKind::OpenCodeGo,
            "智谱 GLM" => ProviderKind::ZhipuGlm,
            _ => ProviderKind::Custom,
        };
        let id = self.config.next_provider_id(kind);
        let name = self.config.unique_provider_name(&name);
        let catalog = loommd_translate::catalog_models_for(&self.catalog, &name, &base_url);
        let app_weak = cx.weak_entity();
        let editor = cx.new(|cx| {
            ProviderEditor::new(
                app_weak,
                locale,
                false,
                kind,
                Protocol::default(),
                None,
                None,
                id,
                name,
                base_url,
                String::new(),
                Vec::new(),
                catalog,
                window,
                cx,
            )
        });
        self.present_editor(
            editor,
            tr(locale, Text::SettingsProviderEditorNew),
            window,
            cx,
        );
    }

    /// 统一的弹窗呈现：标题、宽度、首帧焦点落在 API key。
    fn present_editor(
        &self,
        editor: Entity<ProviderEditor>,
        title: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
mod picker;
mod right;
mod view;

use editor::ProviderEditor;
use picker::ServicePicker;
