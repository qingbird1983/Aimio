//! 编辑对话框的模型两段(原版 `settings_models/fetch.rs` + `right.rs`)。
//!
//! 上段「该服务的模型」:搜索 / 拉取 / 全选清空 / 勾选 / 手动添加;
//! 下段「已添加模型」:展开参数(上下文 / 输出可改,推理与附件按目录只读)/ 开关 / 移除。

use aimio_i18n::Text;
use cpui::{IconName, Ui};

use crate::app::App;
use crate::settings_editor::{ProviderEdit, Request, fetch_hint, selected_count, tokens};
use crate::tokens::{SPACE_1, SPACE_2};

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
    let mut manual_added = false;

    ui.column().w_fill().gap(SPACE_2).children(|ui| {
        let label = app.tr(Text::SettingsServiceModels);
        let fetch_label = if edit.busy {
            app.tr(Text::SettingsFetchLoading)
        } else {
            app.tr(Text::FetchModels)
        };
        ui.row().w_fill().items_center().children(|ui| {
            ui.text(label).text_size(size).font_medium();
            ui.spacer();
            if ui
                .button(fetch_label)
                .outline()
                .small()
                .icon(IconName::Refresh)
                .disabled(edit.busy)
                .clicked()
            {
                *request = Some(Request::Fetch);
            }
        });
        ui.text_input(&mut edit.query)
            .placeholder(app.tr(Text::SettingsSearchModels))
            .w_fill();

        let count = selected_count(app, edit);
        let all = app.tr(Text::SettingsSelectAll);
        let none = app.tr(Text::SettingsSelectNone);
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
        ui.scroll().w_fill().max_h(120.).children(|ui| {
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
                    let empty = app.tr(Text::SettingsProviderNoModels);
                    ui.text(empty).text_size(small).text_color(muted);
                }
            });
        });

        let placeholder = app.tr(Text::SettingsAddModelPlaceholder);
        let add = app.tr(Text::SettingsAddModel);
        ui.row()
            .w_fill()
            .gap(SPACE_2)
            .items_center()
            .children(|ui| {
                ui.text_input(&mut edit.manual)
                    .placeholder(placeholder)
                    .w_fill();
                if ui.button(add).outline().small().clicked() {
                    manual_added = true;
                }
            });
        fetch_hint(app, ui, edit, request);
    });

    for (id, checked) in toggles {
        edit.toggle(&id, checked, &app.catalog);
    }
    if let Some(checked) = bulk {
        for id in &visible {
            edit.toggle(id, checked, &app.catalog);
        }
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
    let expanded = edit.expanded.clone();

    ui.column().w_fill().gap(SPACE_2).children(|ui| {
        let label = app.tr(Text::SettingsAddedModels);
        ui.row().w_fill().items_center().gap(6.).children(|ui| {
            ui.text(label).text_size(size).font_medium();
            ui.text(edit.models.len().to_string())
                .text_size(small)
                .text_color(muted);
        });
        ui.text_input(&mut edit.search_added)
            .placeholder(app.tr(Text::SettingsSearchAdded))
            .w_fill();
        ui.scroll().w_fill().max_h(120.).children(|ui| {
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
                    let summary = summary(app, model);
                    let bg = muted.alpha(0.35);
                    ui.column().w_fill().children(|ui| {
                        ui.row()
                            .w_fill()
                            .min_h(42.)
                            .items_center()
                            .gap(SPACE_2)
                            .px(SPACE_2)
                            .rounded(8.)
                            .bg(bg)
                            .children(|ui| {
                                let advanced = app.tr(Text::SettingsAdvanced);
                                if crate::components::icon_button(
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
                                    ui.text(name).text_size(size).truncate();
                                    ui.text(summary)
                                        .text_size(small)
                                        .text_color(muted)
                                        .truncate();
                                });
                                if ui.switch(&mut enabled, "").changed() {
                                    enable = Some((id.clone(), enabled));
                                }
                                let remove_label = app.tr(Text::SettingsRemoveModel);
                                if ui.button(remove_label).ghost().small().clicked() {
                                    remove = Some(id.clone());
                                }
                            });
                        if open {
                            let mut context = model.context_window.unwrap_or(0);
                            let mut output = model.max_output.unwrap_or(0);
                            params(ui, app, model, &mut context, &mut output);
                            if context != model.context_window.unwrap_or(0)
                                || output != model.max_output.unwrap_or(0)
                            {
                                sizes.push((id.clone(), context, output));
                            }
                        }
                    });
                }
                if visible.is_empty() {
                    let empty = app.tr(Text::SettingsProviderNoModels);
                    ui.text(empty).text_size(small).text_color(muted);
                }
            });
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
}

/// 参数面板:上下文 / 输出可改;推理与附件按目录只读展示。
fn params(
    ui: &mut Ui<'_>,
    app: &App,
    model: &aimio_config::ModelProfile,
    context: &mut u32,
    output: &mut u32,
) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let context_label = app.tr(Text::SettingsContextWindow);
    let output_label = app.tr(Text::SettingsMaxOutput);
    ui.column()
        .w_fill()
        .gap(SPACE_1)
        .pl(32.)
        .pr(SPACE_2)
        .pb(SPACE_2)
        .children(|ui| {
            ui.row().gap(SPACE_2).items_center().children(|ui| {
                ui.text(context_label).text_size(small).text_color(muted);
                ui.number_input(context, 0..=2_000_000).w(110);
                ui.text(output_label).text_size(small).text_color(muted);
                ui.number_input(output, 0..=200_000).w(110);
            });
            if !model.reasoning.is_empty() {
                let label = app.tr(Text::SettingsReasoning);
                ui.text(format!("{label}: {}", model.reasoning.join(" / ")))
                    .text_size(small)
                    .text_color(muted);
            }
            let mut marks: Vec<&str> = Vec::new();
            if model.attachments.image {
                marks.push(app.tr(Text::SettingsAttachmentImage));
            }
            if model.attachments.pdf {
                marks.push(app.tr(Text::SettingsAttachmentPdf));
            }
            if model.attachments.audio {
                marks.push(app.tr(Text::SettingsAttachmentAudio));
            }
            if model.attachments.video {
                marks.push(app.tr(Text::SettingsAttachmentVideo));
            }
            if !marks.is_empty() {
                let label = app.tr(Text::SettingsAttachments);
                ui.text(format!("{label}: {}", marks.join(" / ")))
                    .text_size(small)
                    .text_color(muted);
            }
        });
}

/// 行摘要:上下文 / 输出 / 推理 / 附件(原版 model_summary 的精简版)。
fn summary(app: &App, model: &aimio_config::ModelProfile) -> String {
    let mut parts: Vec<String> = Vec::new();
    if model.context_window.is_some() {
        let label = app.tr(Text::SettingsContextWindowShort);
        parts.push(format!("{label} {}", tokens(model.context_window)));
    }
    if model.max_output.is_some() {
        let label = app.tr(Text::SettingsMaxOutputShort);
        parts.push(format!("{label} {}", tokens(model.max_output)));
    }
    if !model.reasoning.is_empty() {
        let label = app.tr(Text::SettingsReasoning);
        parts.push(format!("{label} {}", model.reasoning.join("/")));
    }
    let mut marks: Vec<&str> = Vec::new();
    if model.attachments.image {
        marks.push(app.tr(Text::SettingsAttachmentImage));
    }
    if model.attachments.pdf {
        marks.push(app.tr(Text::SettingsAttachmentPdf));
    }
    if !marks.is_empty() {
        let label = app.tr(Text::SettingsAttachments);
        parts.push(format!("{label} {}", marks.join("/")));
    }
    if parts.is_empty() {
        model.id.clone()
    } else {
        parts.join(" · ")
    }
}
