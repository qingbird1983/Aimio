//! 编辑对话框的模型两段(原版 `settings_models/fetch.rs` + `right.rs`)。
//!
//! 上段「该服务的模型」:搜索 / 拉取 / 全选清空 / 勾选 / 手动添加;
//! 下段「已添加模型」:展开参数(上下文 / 输出可改,推理与附件按目录只读)/ 开关 / 移除。

use aimio_i18n::t;
use cpui::{IconName, Ui};

use crate::app::App;
use crate::settings::settings_editor::{Busy, ProviderEdit, Request, selected_count, tokens};
use crate::ui::tokens::{SPACE_1, SPACE_2};

/// 上段:该服务的模型(勾选写进草稿)。
pub(crate) fn available(
    app: &App,
    ui: &mut Ui<'_>,
    edit: &mut ProviderEdit,
    request: &mut Option<Request>,
) {
    let small = ui.theme().font_size_sm;
    let size = ui.theme().font_size;
    let muted = ui.theme().muted_foreground;
    let query = edit.query.to_lowercase();
    let visible: Vec<String> = edit
        .available
        .iter()
        .filter(|id| id.to_lowercase().contains(&query))
        .cloned()
        .collect();
    let mut toggles: Vec<(String, bool)> = Vec::new();
    let mut bulk: Option<bool> = None;

    ui.column().w_fill().gap(SPACE_2).children(|ui| {
        let label = t!("settings-service-models");
        let fetch_label = t!("settings-fetch-models");
        let fetching = edit.busy == Some(Busy::Fetch);
        let open = edit.available_open;
        ui.row()
            .w_fill()
            .items_center()
            .gap(SPACE_1)
            .children(|ui| {
                let chevron = if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                };
                if crate::ui::components::icon_button(ui, chevron, label).clicked() {
                    edit.available_open = !edit.available_open;
                }
                ui.text(label).text_size(size);
                ui.spacer();
                if ui
                    .button(fetch_label)
                    .outline()
                    .small()
                    .icon(IconName::Refresh)
                    .loading(fetching)
                    .disabled(edit.busy.is_some())
                    .clicked()
                {
                    *request = Some(Request::Fetch);
                }
            });
        let known = edit.available_h;
        let measured =
            crate::ui::motion::fold_vertical(ui, "available-models", open, known, SPACE_2, |ui| {
                ui.add(
                    crate::ui::input::TextField::new(&mut edit.query)
                        .placeholder(t!("settings-search-models"))
                        .w_fill(),
                );

                let count = selected_count(edit);
                let all = t!("settings-select-all");
                let none = t!("settings-select-none");
                ui.row().w_fill().items_center().children(|ui| {
                    ui.text(count).text_size(small).text_color(muted);
                    ui.spacer();
                    if ui.button(all).ghost().small().clicked() {
                        bulk = Some(true);
                    }
                    if ui.button(none).ghost().small().clicked() {
                        bulk = Some(false);
                    }
                });

                let catalog = &app.catalog;
                // 不套小滚动:列表随对话框整页滚动(原版的小滚动条会压住行)。
                ui.column().w_fill().gap(2.).children(|ui| {
                    for id in &visible {
                        let mut checked = edit.models.iter().any(|model| model.id == id.as_str());
                        let name = edit.display_name(catalog, id);
                        let meta = catalog
                            .models
                            .iter()
                            .find(|entry| entry.id == id.as_str())
                            .map(|entry| {
                                format!(
                                    "{} · {}",
                                    tokens(entry.context_window),
                                    tokens(entry.max_output)
                                )
                            })
                            .filter(|line| line != "— · —");
                        ui.row()
                            .w_fill()
                            .min_h(36.)
                            .items_center()
                            .gap(SPACE_2)
                            .px(4.)
                            .children(|ui| {
                                if ui.checkbox(&mut checked, name).changed() {
                                    toggles.push((id.clone(), checked));
                                }
                                ui.spacer();
                                if let Some(meta) = meta {
                                    ui.text(meta).text_size(small).text_color(muted);
                                }
                            });
                    }
                    if visible.is_empty() {
                        let empty = t!("settings-provider-no-models");
                        ui.text(empty).text_size(small).text_color(muted);
                    }
                });
            });
        edit.available_h = measured;
    });

    for (id, checked) in toggles {
        edit.toggle(&id, checked, &app.catalog);
    }
    if let Some(checked) = bulk {
        for id in &visible {
            edit.toggle(id, checked, &app.catalog);
        }
    }
}

/// 下段:已添加模型(开关 / 移除 / 参数)。
pub(crate) fn added(app: &App, ui: &mut Ui<'_>, edit: &mut ProviderEdit) {
    let small = ui.theme().font_size_sm;
    let size = ui.theme().font_size;
    let muted = ui.theme().muted_foreground;
    let query = edit.search_added.to_lowercase();
    let visible: Vec<usize> = edit
        .models
        .iter()
        .enumerate()
        .filter(|(_, model)| {
            model.id.to_lowercase().contains(&query) || model.name.to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect();
    let mut expand: Option<String> = None;
    let mut enable: Option<(String, bool)> = None;
    let mut remove: Option<String> = None;
    let mut sizes: Vec<(String, u32, u32)> = Vec::new();
    let mut heights: Vec<(String, f32)> = Vec::new();
    let mut manual_added = false;
    let expanded = edit.expanded.clone();

    ui.column().w_fill().gap(SPACE_2).children(|ui| {
        let label = t!("settings-added-models");
        ui.row().w_fill().items_center().gap(6.).children(|ui| {
            ui.text(label).text_size(size);
            ui.text(edit.models.len().to_string())
                .text_size(small)
                .text_color(muted);
        });
        ui.add(
            crate::ui::input::TextField::new(&mut edit.search_added)
                .placeholder(t!("settings-search-added"))
                .w_fill(),
        );
        // 同上:不套小滚动,随整页滚动。
        ui.column().w_fill().gap(SPACE_1).children(|ui| {
            for index in &visible {
                let model = &edit.models[*index];
                let id = model.id.clone();
                let open = expanded.contains(&id);
                let mut enabled = model.is_enabled();
                let name = if model.name.is_empty() {
                    model.id.clone()
                } else {
                    model.name.clone()
                };
                let summary = summary(model);
                // 已添加模型行底色:微弱浅灰(业主口径:比原 0.35 降 2~3 档);展开的参数面板同底色。
                let bg = muted.alpha(0.12);
                let radius = ui.theme().radius;
                ui.column().w_fill().rounded(radius).bg(bg).children(|ui| {
                    ui.row()
                        .w_fill()
                        .min_h(42.)
                        .items_center()
                        .gap(SPACE_2)
                        .px(SPACE_2)
                        .children(|ui| {
                            let advanced = t!("settings-advanced");
                            if crate::ui::components::icon_button(
                                ui,
                                if open {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                },
                                advanced,
                            )
                            .clicked()
                            {
                                expand = Some(id.clone());
                            }
                            ui.column().w_fill().gap(1.).children(|ui| {
                                ui.text(name.clone())
                                    .text_size(size)
                                    .truncate()
                                    .tooltip(name.clone());
                                ui.text(summary.clone())
                                    .text_size(small)
                                    .text_color(muted)
                                    .truncate()
                                    .tooltip(summary);
                            });
                            if ui
                                .switch(&mut enabled, "")
                                .aria_label(name.clone())
                                .changed()
                            {
                                enable = Some((id.clone(), enabled));
                            }
                            let remove_label = t!("settings-remove-model");
                            if ui.button(remove_label).ghost().small().clicked() {
                                remove = Some(id.clone());
                            }
                        });
                    let mut context = model.context_window.unwrap_or(0);
                    let mut output = model.max_output.unwrap_or(0);
                    let known = edit.expanded_heights.get(&id).copied().unwrap_or(0.);
                    let measured = crate::ui::motion::fold_vertical(
                        ui,
                        ("model-params", id.as_str()),
                        open,
                        known,
                        0.,
                        |ui| params(ui, model, &mut context, &mut output),
                    );
                    if context != model.context_window.unwrap_or(0)
                        || output != model.max_output.unwrap_or(0)
                    {
                        sizes.push((id.clone(), context, output));
                    }
                    if measured != known {
                        heights.push((id.clone(), measured));
                    }
                });
            }
            if visible.is_empty() {
                let empty = t!("settings-provider-no-models");
                ui.text(empty).text_size(small).text_color(muted);
            }
        });
        // 手动添加模型:自定义模型名的手动项,放在已添加模型列表下面。
        let placeholder = t!("settings-add-model-placeholder");
        let add = t!("settings-add-model");
        crate::ui::input::frame(ui, None, |ui| {
            ui.add(
                crate::ui::input::TextField::new(&mut edit.manual)
                    .placeholder(placeholder)
                    .frameless()
                    .w_fill(),
            );
            if crate::ui::components::icon_button(ui, IconName::Plus, add).clicked() {
                manual_added = true;
            }
        });
    });

    if let Some(id) = expand
        && !edit.expanded.remove(&id)
    {
        edit.expanded.insert(id);
    }
    if let Some((id, checked)) = enable
        && let Some(model) = edit.models.iter_mut().find(|model| model.id == id)
    {
        model.enabled = Some(checked);
    }
    if let Some(id) = remove {
        edit.models.retain(|model| model.id != id);
    }
    for (id, context, output) in sizes {
        if let Some(model) = edit.models.iter_mut().find(|model| model.id == id) {
            model.context_window = (context > 0).then_some(context);
            model.max_output = (output > 0).then_some(output);
        }
    }
    for (id, height) in heights {
        edit.expanded_heights.insert(id, height);
    }
    if manual_added {
        let id = edit.manual.trim().to_owned();
        if !id.is_empty() {
            if !edit.available.contains(&id) {
                edit.available.push(id.clone());
            }
            edit.toggle(&id, true, &app.catalog);
        }
        edit.manual.clear();
    }
}

/// 参数面板:上下文 / 输出可改;推理与附件按目录只读展示。
/// 四行同一列:标签左对齐,值/控件靠右对齐;参数面板与父行共用底色。
fn params(
    ui: &mut Ui<'_>,
    model: &aimio_config::ModelProfile,
    context: &mut u32,
    output: &mut u32,
) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let context_label = t!("settings-context-window");
    let output_label = t!("settings-max-output");
    let reasoning_label = t!("settings-reasoning");
    let attachments_label = t!("settings-attachments");
    let row =
        |ui: &mut Ui<'_>, label: &dyn std::fmt::Display, value: &mut dyn FnMut(&mut Ui<'_>)| {
            ui.row()
                .w_fill()
                .items_center()
                .gap(SPACE_2)
                .children(|ui| {
                    ui.text(label).text_size(small).text_color(muted);
                    ui.spacer();
                    value(ui);
                });
        };
    ui.column()
        .w_fill()
        .gap(SPACE_2)
        .pl(40.)
        .pr(SPACE_2)
        .pt(SPACE_1)
        .pb(SPACE_2)
        .children(|ui| {
            row(ui, &context_label, &mut |ui| {
                ui.number_input(context, 0..=2_000_000)
                    .steppers_around()
                    .w(110);
            });
            row(ui, &output_label, &mut |ui| {
                ui.number_input(output, 0..=200_000)
                    .steppers_around()
                    .w(110);
            });
            if !model.reasoning.is_empty() {
                row(ui, &reasoning_label, &mut |ui| {
                    ui.text(model.reasoning.join(" / "))
                        .text_size(small)
                        .text_color(muted);
                });
            }
            let mut marks: Vec<String> = Vec::new();
            if model.attachments.image {
                marks.push(t!("settings-attachment-image").to_string());
            }
            if model.attachments.pdf {
                marks.push(t!("settings-attachment-pdf").to_string());
            }
            if model.attachments.audio {
                marks.push(t!("settings-attachment-audio").to_string());
            }
            if model.attachments.video {
                marks.push(t!("settings-attachment-video").to_string());
            }
            if !marks.is_empty() {
                row(ui, &attachments_label, &mut |ui| {
                    ui.text(marks.join(" / "))
                        .text_size(small)
                        .text_color(muted);
                });
            }
        });
}

/// 行摘要:上下文 / 输出 / 推理 / 附件(原版 model_summary 的精简版)。
fn summary(model: &aimio_config::ModelProfile) -> String {
    let mut parts: Vec<String> = Vec::new();
    if model.context_window.is_some() {
        let label = t!("settings-context-window-short");
        parts.push(format!("{label} {}", tokens(model.context_window)));
    }
    if model.max_output.is_some() {
        let label = t!("settings-max-output-short");
        parts.push(format!("{label} {}", tokens(model.max_output)));
    }
    if !model.reasoning.is_empty() {
        let label = t!("settings-reasoning");
        parts.push(format!("{label} {}", model.reasoning.join("/")));
    }
    let mut marks: Vec<String> = Vec::new();
    if model.attachments.image {
        marks.push(t!("settings-attachment-image").to_string());
    }
    if model.attachments.pdf {
        marks.push(t!("settings-attachment-pdf").to_string());
    }
    if !marks.is_empty() {
        let label = t!("settings-attachments");
        parts.push(format!("{label} {}", marks.join("/")));
    }
    if parts.is_empty() {
        model.id.clone()
    } else {
        parts.join(" · ")
    }
}
