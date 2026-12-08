//! 编辑弹窗左侧：该服务在目录里的模型（搜索 / 勾选 / 拉取 / 自定义添加）。

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use aimio_i18n::{Text, fill, tr};
use aimio_translate::{OpenAiCompatible, TranslationProvider};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

use super::editor::ProviderEditor;
use crate::settings_widgets::muted;
use crate::typography;

impl ProviderEditor {
    /// 测试结果走全局通知面板，不再占弹窗里的行。
    fn report_test(&self, result: Result<String, String>, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        app.update(cx, |app, cx| match result {
            Ok(text) => app.notify_success(text, cx),
            Err(text) => app.notify_error(text, cx),
        });
    }

    pub(crate) fn test_connection(&mut self, cx: &mut Context<Self>) {
        let base_url = self.base_url.read(cx).value().trim().to_owned();
        let api_key = self.resolved_api_key(cx);
        if base_url.is_empty()
            || (api_key.is_empty() && !aimio_translate::is_local_endpoint(&base_url))
        {
            self.report_test(
                Err(tr(self.locale, Text::SettingsProviderKeyMissing).to_owned()),
                cx,
            );
            return;
        }
        let locale = self.locale;
        let proxy = self
            .app
            .upgrade()
            .and_then(|app| app.read(cx).effective_proxy());
        let provider =
            Arc::new(OpenAiCompatible::new(base_url, api_key, "test").with_proxy(proxy.as_deref()));
        let started = Instant::now();
        cx.spawn(async move |this, cx| {
            let task = cx
                .background_executor()
                .spawn(async move { provider.list_models() });
            let result = task.await;
            this.update(cx, |this, cx| {
                this.report_test(
                    match result {
                        Ok(models) => Ok(fill(
                            tr(locale, Text::TestConnectionOk),
                            &[
                                ("count", &models.len().to_string()),
                                ("ms", &started.elapsed().as_millis().to_string()),
                            ],
                        )),
                        Err(error) => Err(fill(
                            tr(locale, Text::TestConnectionFailed),
                            &[("error", &error.message(locale))],
                        )),
                    },
                    cx,
                );
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn fetch_models(&mut self, cx: &mut Context<Self>) {
        let base_url = self.base_url.read(cx).value().trim().to_owned();
        let api_key = self.resolved_api_key(cx);
        if base_url.is_empty()
            || (api_key.is_empty() && !aimio_translate::is_local_endpoint(&base_url))
        {
            self.fetch_error = Some(tr(self.locale, Text::SettingsProviderKeyMissing).to_owned());
            cx.notify();
            return;
        }
        let locale = self.locale;
        let proxy = self
            .app
            .upgrade()
            .and_then(|app| app.read(cx).effective_proxy());
        let provider =
            Arc::new(OpenAiCompatible::new(base_url, api_key, "test").with_proxy(proxy.as_deref()));
        self.fetching = true;
        self.fetch_error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let task = cx
                .background_executor()
                .spawn(async move { provider.list_models() });
            let result = task.await;
            this.update(cx, |this, cx| {
                this.fetching = false;
                match result {
                    Ok(models) if !models.is_empty() => {
                        this.merge_available(models);
                        this.fetch_error = None;
                    }
                    Ok(_) => {
                        this.fetch_error = Some(if this.catalog.is_empty() {
                            tr(locale, Text::FetchModelsEmpty).to_owned()
                        } else {
                            tr(locale, Text::SettingsCatalogFallback).to_owned()
                        });
                    }
                    Err(error) => {
                        this.fetch_error = Some(if this.catalog.is_empty() {
                            fill(
                                tr(locale, Text::FetchModelsFailed),
                                &[("error", &error.message(locale))],
                            )
                        } else {
                            tr(locale, Text::SettingsCatalogFallback).to_owned()
                        });
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn merge_available(&mut self, ids: Vec<String>) {
        let mut next: Vec<String> = Vec::with_capacity(self.available.len() + ids.len());
        for id in self.catalog.iter().map(|entry| entry.id.clone()) {
            if !next.contains(&id) {
                next.push(id);
            }
        }
        for id in ids {
            if !next.contains(&id) {
                next.push(id);
            }
        }
        for model in &self.models {
            if !next.contains(&model.id) {
                next.push(model.id.clone());
            }
        }
        self.available = next;
    }

    pub(crate) fn render_left(&self, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let query = self.query.read(cx).value().to_ascii_lowercase();
        let visible: Vec<&String> = self
            .available
            .iter()
            .filter(|id| id.to_ascii_lowercase().contains(&query))
            .collect();
        let checked: HashSet<&str> = self.models.iter().map(|model| model.id.as_str()).collect();

        let mut rows: Vec<AnyElement> = Vec::with_capacity(visible.len());
        for id in &visible {
            let id = (*id).clone();
            let is_checked = checked.contains(id.as_str());
            let name = self.model_name(&id);
            let meta = self
                .catalog
                .iter()
                .find(|entry| entry.id == id)
                .map(|entry| {
                    format!(
                        "{} · {}",
                        format_tokens(entry.context_window),
                        format_tokens(entry.max_output)
                    )
                })
                .filter(|line| line != " · ");
            let click_id = id.clone();
            rows.push(
                h_flex()
                    .w_full()
                    .min_h(px(40.))
                    .items_center()
                    .gap(px(10.))
                    .px(px(8.))
                    .rounded(px(8.))
                    .hover(|this| this.bg(cx.theme().muted))
                    .child(
                        Checkbox::new(format!("pick-{id}"))
                            .checked(is_checked)
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                this.toggle_model(&click_id, *checked, cx);
                            })),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(1.))
                            .child(div().truncate().text_size(typography::text()).child(name))
                            .child(
                                h_flex()
                                    .gap(px(8.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(typography::small())
                                            .text_color(muted(cx))
                                            .child(id),
                                    )
                                    .when_some(meta, |this, meta| {
                                        this.child(
                                            div()
                                                .flex_shrink_0()
                                                .text_size(typography::small())
                                                .text_color(muted(cx))
                                                .child(meta),
                                        )
                                    }),
                            ),
                    )
                    .into_any_element(),
            );
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .px(px(8.))
                    .py(px(18.))
                    .text_size(typography::small())
                    .text_color(muted(cx))
                    .child(tr(locale, Text::SettingsProviderNoModels))
                    .into_any_element(),
            );
        }

        v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(8.))
            .child(
                h_flex().w_full().items_center().child(
                    div()
                        .text_size(typography::text())
                        .font_weight(typography::ROW_WEIGHT)
                        .child(tr(locale, Text::SettingsServiceModels)),
                ),
            )
            .child(
                Input::new(&self.query)
                    .focus_bordered(false)
                    .suffix(crate::settings_widgets::input_action(
                        "fetch-models",
                        IconName::RefreshCw,
                        tr(locale, Text::FetchModels).into(),
                        cx,
                        cx.listener(|this, _, _, cx| this.fetch_models(cx)),
                    ))
                    .w_full()
                    .text_size(typography::text()),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(typography::small())
                            .text_color(muted(cx))
                            .child(fill(
                                tr(locale, Text::SettingsSelectedCount),
                                &[
                                    ("selected", &self.models.len().to_string()),
                                    ("total", &self.available.len().to_string()),
                                ],
                            )),
                    )
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .child(
                                Button::new("pick-all")
                                    .ghost()
                                    .small()
                                    .label(tr(locale, Text::SettingsSelectAll))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.set_all_visible(true, cx);
                                    })),
                            )
                            .child(
                                Button::new("pick-none")
                                    .ghost()
                                    .small()
                                    .label(tr(locale, Text::SettingsSelectNone))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.set_all_visible(false, cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("service-models")
                    .w_full()
                    .max_h(px(300.))
                    .overflow_y_scrollbar()
                    .child(v_flex().w_full().gap(px(2.)).children(rows)),
            )
            .child(
                h_flex().w_full().gap(px(8.)).child(
                    div().flex_1().min_w_0().child(
                        Input::new(&self.manual_model)
                            .focus_bordered(false)
                            .suffix(crate::settings_widgets::input_action(
                                "add-model",
                                IconName::Plus,
                                tr(locale, Text::SettingsAddModel).into(),
                                cx,
                                cx.listener(|this, _, window, cx| {
                                    this.add_manual_model(window, cx);
                                }),
                            ))
                            .w_full()
                            .text_size(typography::text()),
                    ),
                ),
            )
            .when(self.fetching, |this| {
                this.child(
                    div()
                        .text_size(typography::small())
                        .text_color(muted(cx))
                        .child(tr(locale, Text::SettingsFetchLoading)),
                )
            })
            .when_some(self.fetch_error.as_ref(), |this, error| {
                this.child(
                    h_flex()
                        .gap(px(8.))
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .text_size(typography::small())
                                .text_color(cx.theme().danger)
                                .child(error.clone()),
                        )
                        .child(
                            Button::new("retry-fetch")
                                .outline()
                                .small()
                                .label(tr(locale, Text::SettingsFetchRetry))
                                .on_click(cx.listener(|this, _, _, cx| this.fetch_models(cx))),
                        ),
                )
            })
            .into_any_element()
    }
}

/// `1_050_000` → `1.05M`，`393_216` → `393K`；无值时返回 `—`。
pub(crate) fn format_tokens(value: Option<u32>) -> String {
    let Some(value) = value else {
        return "—".to_owned();
    };
    if value >= 1_000_000 {
        format!("{:.1}M", f64::from(value) / 1_000_000.)
    } else if value >= 1_000 {
        format!("{}K", value / 1_000)
    } else {
        value.to_string()
    }
}
