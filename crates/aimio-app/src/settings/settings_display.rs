//! 设置·显示分区（Q-156 / Phase-28）：按类别配置资料库要显示的格式。
//!
//! 卡片只放摘要按钮；点开居中弹窗按 文档类 / 代码类 / 图片类 分组勾选（勾选即生效）。
//! 本轮只渲染已启用的「资料库」卡片；未来分组（知识库 / 仓库管理等）卡片与
//! 已开放格式表一起追加，不预建无消费者的配置或假控件。

use aimio_config::{ContentFormat, FormatCategory};
use aimio_i18n::t;
use cpui::Ui;

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{card, group_label, row_divider, setting_row};
use crate::ui::tokens::{SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SPACE_2, SPACE_3, SPACE_4};

/// 弹窗的框架 dialog key（`ui.dialog` / `ui.open_dialog` / `ui.close_dialog` 共用）。
const DIALOG_KEY: &str = "settings-display-formats";

fn format_label(format: ContentFormat) -> &'static str {
    match format {
        ContentFormat::Md => t!("settings-display-format-md"),
        ContentFormat::Txt => t!("settings-display-format-txt"),
        ContentFormat::Code => t!("settings-display-format-code"),
        ContentFormat::Image => t!("settings-display-format-image"),
    }
}

fn format_short_label(format: ContentFormat) -> &'static str {
    match format {
        ContentFormat::Md => t!("settings-display-short-md"),
        ContentFormat::Txt => t!("settings-display-short-txt"),
        ContentFormat::Code => t!("settings-display-short-code"),
        ContentFormat::Image => t!("settings-display-short-image"),
    }
}

fn category_label(category: FormatCategory) -> &'static str {
    match category {
        FormatCategory::Document => t!("settings-display-category-document"),
        FormatCategory::Code => t!("settings-display-category-code"),
        FormatCategory::Image => t!("settings-display-category-image"),
    }
}

/// 卡片按钮摘要：按固定顺序列出已选类别的短名；全不选时显示「未选择」。
pub(crate) fn selected_summary(formats: &[ContentFormat]) -> String {
    if formats.is_empty() {
        return t!("settings-display-none").to_string();
    }
    ContentFormat::AVAILABLE
        .iter()
        .filter(|format| formats.contains(format))
        .map(|format| format_short_label(*format))
        .collect::<Vec<_>>()
        .join(" · ")
}

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, t!("settings-display-group-library"));
    let formats = app.config.display.library.formats.clone();
    let summary = selected_summary(&formats);
    let mut open = false;
    card(ui, |ui| {
        setting_row(
            ui,
            t!("settings-display-formats"),
            t!("settings-display-formats-desc"),
            |ui| {
                if ui.button(summary).clicked() {
                    open = true;
                }
            },
        );
        let muted = ui.theme().muted_foreground;
        let size = ui.theme().font_size_sm;
        row_divider(ui);
        ui.column()
            .w_fill()
            .px(SETTINGS_ROW_PAD_X)
            .py(SETTINGS_ROW_PAD_Y)
            .gap(SPACE_2)
            .children(|ui| {
                ui.text(t!("settings-display-formats-note"))
                    .text_size(size)
                    .text_color(muted);
                if formats.is_empty() {
                    ui.text(t!("settings-display-formats-empty"))
                        .text_size(size)
                        .text_color(muted);
                }
            });
    });
    if open {
        ui.open_dialog(DIALOG_KEY);
    }
    render_picker(app, ui);
}

/// 格式选择弹窗：按 文档类 / 代码类 / 图片类 分组勾选；即时写配置并提升缓存代次。
fn render_picker(app: &mut App, ui: &mut Ui<'_>) {
    if !ui.is_dialog_open(DIALOG_KEY) {
        return;
    }
    let mut formats = app.config.display.library.formats.clone();
    let mut changed = false;
    let mut done = false;
    ui.dialog(DIALOG_KEY)
        .title(t!("settings-display-formats"))
        .children(|ui| {
            ui.column().gap(SPACE_4).children(|ui| {
                for category in FormatCategory::ALL {
                    ui.column().gap(SPACE_2).children(|ui| {
                        let muted = ui.theme().muted_foreground;
                        let size = ui.theme().font_size_sm;
                        ui.text(category_label(*category))
                            .text_size(size)
                            .text_color(muted);
                        for format in category.formats() {
                            let mut checked = formats.contains(&format);
                            if ui.checkbox(&mut checked, format_label(format)).changed() {
                                if checked {
                                    formats.push(format);
                                } else {
                                    formats.retain(|item| *item != format);
                                }
                                changed = true;
                            }
                        }
                    });
                }
                ui.column().gap(SPACE_2).children(|ui| {
                    let muted = ui.theme().muted_foreground;
                    let size = ui.theme().font_size_sm;
                    ui.text(t!("settings-display-formats-note"))
                        .text_size(size)
                        .text_color(muted);
                    if formats.is_empty() {
                        ui.text(t!("settings-display-formats-empty"))
                            .text_size(size)
                            .text_color(muted);
                    }
                });
                ui.row().justify_end().gap(SPACE_3).children(|ui| {
                    if ui.button(t!("settings-display-done")).primary().clicked() {
                        done = true;
                    }
                });
            });
        });
    if changed {
        app.config.display.library.formats = formats;
        save_config(app);
        // 可见树 key 含格式集合；宫格卡 / 纸源 / 预取缓存按扫描代次重建统一失效。
        app.scan_epoch += 1;
    }
    if done {
        ui.close_dialog(DIALOG_KEY);
    }
}
