//! 编辑弹窗右侧：已添加模型与逐个参数面板。

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    switch::Switch,
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    div, px,
};
use loommd_i18n::{Locale, Text, tr};

use super::editor::ProviderEditor;
use super::fetch::format_tokens;
use crate::settings_widgets::muted;
use crate::typography;

/// 上下文窗口预设（token）。
const CONTEXT_PRESETS: [u32; 4] = [128_000, 256_000, 512_000, 1_000_000];
/// 最大输出预设（token）。
const OUTPUT_PRESETS: [u32; 6] = [4_096, 8_192, 16_384, 32_768, 65_536, 131_072];

impl ProviderEditor {
    pub(crate) fn render_right(&self, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let query = self.search_added.read(cx).value().to_ascii_lowercase();
        let visible: Vec<&loommd_config::ModelProfile> = self
            .models
            .iter()
            .filter(|model| {
                model.id.to_ascii_lowercase().contains(&query)
                    || model.name.to_ascii_lowercase().contains(&query)
            })
            .collect();

        let mut rows: Vec<AnyElement> = Vec::with_capacity(visible.len());
        for model in visible {
            let id = model.id.clone();
            let open = self.expanded.contains(&id);
            let enabled = model.is_enabled();
            let summary = model_summary(model, locale);
            let expand_id = id.clone();
            let toggle_id = id.clone();
            let remove_id = id.clone();
            let row = h_flex()
                .w_full()
                .min_h(px(42.))
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .rounded(px(8.))
                .bg(cx.theme().muted)
                .child(
                    Button::new(format!("expand-{id}"))
                        .ghost()
                        .small()
                        .icon(if open {
                            gpui_kit::assets::IconName::ChevronDown
                        } else {
                            gpui_kit::assets::IconName::ChevronRight
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.expanded.contains(&expand_id) {
                                this.expanded.remove(&expand_id);
                            } else {
                                this.expanded.insert(expand_id.clone());
                            }
                            cx.notify();
                        })),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(1.))
                        .child(div().truncate().text_size(typography::text()).child(
                            if model.name.is_empty() {
                                model.id.clone()
                            } else {
                                model.name.clone()
                            },
                        ))
                        .child(
                            div()
                                .truncate()
                                .text_size(typography::small())
                                .text_color(muted(cx))
                                .child(summary),
                        ),
                )
                .child(
                    Switch::new(format!("model-toggle-{id}"))
                        .checked(enabled)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                            this.update_model(&toggle_id, |model| {
                                model.enabled = Some(*checked);
                            });
                            cx.notify();
                        })),
                )
                .child(
                    Button::new(format!("remove-model-{id}"))
                        .ghost()
                        .small()
                        .label(tr(locale, Text::SettingsRemoveModel))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.models.retain(|model| model.id != remove_id);
                            cx.notify();
                        })),
                );

            let mut card = v_flex().w_full().gap(px(0.)).child(row);
            if open {
                card = card.child(self.render_params(&id, cx));
            }
            rows.push(card.into_any_element());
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
                h_flex().w_full().items_center().justify_between().child(
                    h_flex()
                        .gap(px(6.))
                        .items_center()
                        .child(
                            div()
                                .text_size(typography::text())
                                .font_weight(typography::ROW_WEIGHT)
                                .child(tr(locale, Text::SettingsAddedModels)),
                        )
                        .child(
                            div()
                                .text_size(typography::small())
                                .text_color(muted(cx))
                                .child(self.models.len().to_string()),
                        ),
                ),
            )
            .child(
                Input::new(&self.search_added)
                    .focus_bordered(false)
                    .w_full()
                    .text_size(typography::text()),
            )
            .child(
                div()
                    .id("added-models")
                    .w_full()
                    .max_h(px(390.))
                    .overflow_y_scrollbar()
                    .child(v_flex().w_full().gap(px(6.)).children(rows)),
            )
            .into_any_element()
    }

    /// 单个模型的参数：上下文 / 输出用预设 chips 即时写入；推理与附件按目录只读展示。
    fn render_params(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let Some(model) = self.models.iter().find(|model| model.id == id) else {
            return div().into_any_element();
        };
        let model_id = model.id.clone();
        let context = model.context_window;
        let output = model.max_output;
        let reasoning = model.reasoning.clone();
        let disable_reasoning = model.params.disable_reasoning.unwrap_or(false);
        let attachments = model.attachments.clone();

        let mut context_chips: Vec<AnyElement> = Vec::with_capacity(CONTEXT_PRESETS.len());
        for preset in CONTEXT_PRESETS {
            let active = context == Some(preset);
            let button = if active {
                Button::new(format!("ctx-{model_id}-{preset}")).primary()
            } else {
                Button::new(format!("ctx-{model_id}-{preset}")).outline()
            };
            let model_id = model_id.clone();
            context_chips.push(
                button
                    .small()
                    .label(format_tokens(Some(preset)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.update_model(&model_id, |model| {
                            model.context_window = Some(preset);
                        });
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }

        let mut output_chips: Vec<AnyElement> = Vec::with_capacity(OUTPUT_PRESETS.len());
        for preset in OUTPUT_PRESETS {
            let active = output == Some(preset);
            let button = if active {
                Button::new(format!("out-{model_id}-{preset}")).primary()
            } else {
                Button::new(format!("out-{model_id}-{preset}")).outline()
            };
            let model_id = model_id.clone();
            output_chips.push(
                button
                    .small()
                    .label(format_tokens(Some(preset)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.update_model(&model_id, |model| {
                            model.max_output = Some(preset);
                        });
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }

        let mut reasoning_tags: Vec<AnyElement> = Vec::new();
        for level in &reasoning {
            reasoning_tags.push(
                div()
                    .px(px(6.))
                    .py(px(2.))
                    .rounded(px(5.))
                    .bg(cx.theme().muted)
                    .text_size(typography::small())
                    .child(level.clone())
                    .into_any_element(),
            );
        }
        let mut attachment_tags: Vec<AnyElement> = Vec::new();
        for (label, on) in [
            (Text::SettingsAttachmentImage, attachments.image),
            (Text::SettingsAttachmentPdf, attachments.pdf),
            (Text::SettingsAttachmentAudio, attachments.audio),
            (Text::SettingsAttachmentVideo, attachments.video),
        ] {
            if on {
                attachment_tags.push(
                    div()
                        .px(px(6.))
                        .py(px(2.))
                        .rounded(px(5.))
                        .bg(cx.theme().muted)
                        .text_size(typography::small())
                        .child(tr(locale, label))
                        .into_any_element(),
                );
            }
        }
        if attachment_tags.is_empty() {
            attachment_tags.push(
                div()
                    .text_size(typography::small())
                    .text_color(muted(cx))
                    .child("—")
                    .into_any_element(),
            );
        }

        let toggle_id = model_id.clone();
        v_flex()
            .w_full()
            .gap(px(8.))
            .pl(px(36.))
            .pr(px(8.))
            .pb(px(10.))
            .child(
                h_flex()
                    .gap(px(6.))
                    .items_center()
                    .child(
                        div()
                            .w(px(72.))
                            .flex_shrink_0()
                            .text_size(typography::small())
                            .text_color(muted(cx))
                            .child(tr(locale, Text::SettingsContextWindow)),
                    )
                    .children(context_chips),
            )
            .child(
                h_flex()
                    .gap(px(6.))
                    .items_center()
                    .child(
                        div()
                            .w(px(72.))
                            .flex_shrink_0()
                            .text_size(typography::small())
                            .text_color(muted(cx))
                            .child(tr(locale, Text::SettingsMaxOutput)),
                    )
                    .children(output_chips),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(
                        div()
                            .w(px(72.))
                            .flex_shrink_0()
                            .text_size(typography::small())
                            .text_color(muted(cx))
                            .child(tr(locale, Text::SettingsReasoning)),
                    )
                    .child(
                        Switch::new(format!("reasoning-toggle-{model_id}"))
                            .checked(!disable_reasoning)
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                this.update_model(&toggle_id, |model| {
                                    model.params.disable_reasoning = Some(!*checked);
                                });
                                cx.notify();
                            })),
                    )
                    .children(reasoning_tags),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(
                        div()
                            .w(px(72.))
                            .flex_shrink_0()
                            .text_size(typography::small())
                            .text_color(muted(cx))
                            .child(tr(locale, Text::SettingsAttachments)),
                    )
                    .children(attachment_tags),
            )
            .into_any_element()
    }
}

/// 行内摘要：上下文 · 输出 · 推理等级。
fn model_summary(model: &loommd_config::ModelProfile, locale: Locale) -> String {
    let mut parts = vec![
        format!(
            "{} {}",
            tr(locale, Text::SettingsContextWindowShort),
            format_tokens(model.context_window)
        ),
        format!(
            "{} {}",
            tr(locale, Text::SettingsMaxOutputShort),
            format_tokens(model.max_output)
        ),
    ];
    if !model.reasoning.is_empty() {
        parts.push(model.reasoning.join("/"));
    }
    parts.join(" · ")
}
