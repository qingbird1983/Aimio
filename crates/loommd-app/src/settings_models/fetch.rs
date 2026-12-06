use std::sync::Arc;
use std::time::Instant;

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
use loommd_config::ModelProfile;
use loommd_i18n::{Text, fill, tr};
use loommd_translate::{OpenAiCompatible, TranslationProvider};

use super::ProviderEditor;
use crate::settings_widgets::muted;
use crate::typography;

impl ProviderEditor {
    pub(crate) fn set_all_visible(&mut self, checked: bool, cx: &mut Context<Self>) {
        let query = self.query.read(cx).value().to_ascii_lowercase();
        for id in self
            .fetched
            .iter()
            .filter(|id| id.to_ascii_lowercase().contains(&query))
        {
            if checked {
                self.checked.insert(id.clone());
            } else {
                self.checked.remove(id);
            }
        }
    }

    pub(crate) fn confirm_picker(&mut self) {
        let mut next: Vec<ModelProfile> = Vec::new();
        for id in &self.fetched {
            if !self.checked.contains(id) {
                continue;
            }
            let model = self
                .models
                .iter()
                .find(|model| &model.id == id)
                .cloned()
                .unwrap_or_else(|| ModelProfile::new(id.clone()));
            next.push(model);
        }
        // 手动添加、且本次拉取没返回的模型保留在末尾。
        for model in &self.models {
            if !self.fetched.contains(&model.id) {
                next.push(model.clone());
            }
        }
        self.models = next;
        self.picker_open = false;
        self.fetch_error = None;
    }

    pub(crate) fn test_connection(&mut self, cx: &mut Context<Self>) {
        let base_url = self.base_url.read(cx).value().trim().to_owned();
        let api_key = self.api_key.read(cx).value().trim().to_owned();
        if base_url.is_empty() || api_key.is_empty() {
            self.test_result = Some(Err(
                tr(self.locale, Text::SettingsProviderKeyMissing).to_owned()
            ));
            cx.notify();
            return;
        }
        let locale = self.locale;
        let provider = Arc::new(OpenAiCompatible::new(base_url, api_key, "test"));
        let started = Instant::now();
        cx.spawn(async move |this, cx| {
            let task = cx
                .background_executor()
                .spawn(async move { provider.list_models() });
            let result = task.await;
            this.update(cx, |this, cx| {
                this.test_result = Some(match result {
                    Ok(models) => Ok((models.len(), started.elapsed().as_millis())),
                    Err(error) => Err(error.message(locale)),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn fetch_models(&mut self, cx: &mut Context<Self>) {
        let base_url = self.base_url.read(cx).value().trim().to_owned();
        let api_key = self.api_key.read(cx).value().trim().to_owned();
        if base_url.is_empty() || api_key.is_empty() {
            self.picker_open = true;
            self.fetch_error = Some(tr(self.locale, Text::SettingsProviderKeyMissing).to_owned());
            cx.notify();
            return;
        }
        let locale = self.locale;
        let provider = Arc::new(OpenAiCompatible::new(base_url, api_key, "test"));
        self.fetching = true;
        self.picker_open = true;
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
                        this.checked = this
                            .models
                            .iter()
                            .map(|model| model.id.clone())
                            .filter(|id| models.contains(id))
                            .collect();
                        this.fetched = models;
                        this.fetch_error = None;
                    }
                    Ok(_) => {
                        this.fetched.clear();
                        this.fetch_error = Some(tr(locale, Text::FetchModelsEmpty).to_owned());
                    }
                    Err(error) => {
                        this.fetched.clear();
                        this.fetch_error = Some(fill(
                            tr(locale, Text::FetchModelsFailed),
                            &[("error", &error.message(locale))],
                        ));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn render_picker(&self, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let query = self.query.read(cx).value().to_ascii_lowercase();
        let visible: Vec<String> = self
            .fetched
            .iter()
            .filter(|id| id.to_ascii_lowercase().contains(&query))
            .cloned()
            .collect();
        let (bg, border) = {
            let theme = cx.theme();
            (theme.background, theme.border)
        };
        let mut rows: Vec<AnyElement> = Vec::with_capacity(visible.len());
        for id in &visible {
            let checked = self.checked.contains(id);
            let model_id = id.clone();
            rows.push(
                Checkbox::new(format!("pick-model-{id}"))
                    .checked(checked)
                    .label(id.clone())
                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                        if *checked {
                            this.checked.insert(model_id.clone());
                        } else {
                            this.checked.remove(&model_id);
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        v_flex()
            .w_full()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(10.))
            .border_1()
            .border_color(border)
            .bg(bg)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(8.))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.query)
                                .focus_bordered(false)
                                .w_full()
                                .text_size(typography::text()),
                        ),
                    )
                    .child(
                        Button::new("pick-all")
                            .outline()
                            .small()
                            .label(tr(locale, Text::SettingsSelectAll))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_all_visible(true, cx);
                            })),
                    )
                    .child(
                        Button::new("pick-none")
                            .outline()
                            .small()
                            .label(tr(locale, Text::SettingsSelectNone))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_all_visible(false, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .id("model-picker-list")
                    .w_full()
                    .max_h(px(220.))
                    .overflow_y_scrollbar()
                    .child(v_flex().gap(px(6.)).children(rows)),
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
                                    ("selected", &self.checked.len().to_string()),
                                    ("total", &self.fetched.len().to_string()),
                                ],
                            )),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(
                                Button::new("pick-cancel")
                                    .ghost()
                                    .small()
                                    .label(tr(locale, Text::UnsavedCancel))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.picker_open = false;
                                        this.fetch_error = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("pick-confirm")
                                    .primary()
                                    .small()
                                    .label(tr(locale, Text::SettingsConfirm))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_picker();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}
