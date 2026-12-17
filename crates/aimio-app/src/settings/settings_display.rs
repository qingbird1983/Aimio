//! 设置·显示分区（Q-156）：按功能类配置要显示的格式。
//!
//! 本轮只渲染已启用的「资料库」卡片；未来分组（知识库 / 仓库管理等）卡片与
//! 已开放格式表一起追加，不预建无消费者的配置或假控件。

use aimio_config::ContentFormat;
use aimio_i18n::t;
use cpui::Ui;

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{card, group_label, row_divider, setting_row};
use crate::ui::tokens::{SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SPACE_2};

/// 每个格式的选项文案（设置页只列已开放格式；当前仅 `.md`）。
fn format_label(format: ContentFormat) -> &'static str {
    match format {
        ContentFormat::Md => t!("settings-display-format-md"),
    }
}

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, t!("settings-display-group-library"));
    card(ui, |ui| {
        // 卡片内只操作草稿副本：有改动才写回配置并提升缓存代次。
        let mut formats = app.config.display.library.formats.clone();
        let mut changed = false;
        setting_row(
            ui,
            t!("settings-display-formats"),
            t!("settings-display-formats-desc"),
            |ui| {
                ui.column().gap(SPACE_2).children(|ui| {
                    for format in ContentFormat::AVAILABLE {
                        let mut checked = formats.contains(format);
                        if ui.checkbox(&mut checked, format_label(*format)).changed() {
                            if checked {
                                formats.push(*format);
                            } else {
                                formats.retain(|item| item != format);
                            }
                            changed = true;
                        }
                    }
                });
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
        if changed {
            app.config.display.library.formats = formats;
            save_config(app);
            // 可见树 key 含格式集合；宫格卡 / 纸源 / 预取缓存按扫描代次重建统一失效。
            app.scan_epoch += 1;
        }
    });
}
