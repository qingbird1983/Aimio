//! 设置 › 快捷键(原版 `settings_shortcuts.rs`):分组列表 + 点击键位录制 + 恢复默认。
//!
//! 动作表在 `aimio-actions`(唯一真源,经 `shortcuts::defs()` 读取);键位读写都走 `config.shortcuts`,
//! 录制后立刻重建键位表,菜单与设置页显示同一份配置。

use aimio_i18n::t;
use cpui::{IconName, Ui};

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{card, group_label, row_divider};
use crate::ui::tokens::{SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SPACE_3};

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let query = app.shortcut_query.trim().to_lowercase();
    let mut shown = 0usize;
    for group in crate::shell::shortcuts::Group::ALL {
        let defs: Vec<&'static crate::shell::shortcuts::ActionSpec> =
            crate::shell::shortcuts::defs()
                .iter()
                .filter(|def| {
                    def.group == group
                        && (query.is_empty()
                            || aimio_i18n::tr(def.label)
                                .to_string()
                                .to_lowercase()
                                .contains(&query))
                })
                .collect();
        if defs.is_empty() {
            continue;
        }
        shown += defs.len();
        group_label(ui, aimio_i18n::tr(group.label_key()));
        card(ui, |ui| {
            for (index, def) in defs.iter().enumerate() {
                if index > 0 {
                    row_divider(ui);
                }
                row(app, ui, def);
            }
        });
    }
    if shown == 0 {
        let empty = t!("settings-shortcuts-empty");
        let muted = ui.theme().muted_foreground;
        card(ui, |ui| {
            ui.row()
                .w_fill()
                .px(SETTINGS_ROW_PAD_X)
                .py(SETTINGS_ROW_PAD_Y)
                .children(|ui| {
                    ui.text(empty).text_color(muted);
                });
        });
    }
}

/// 一行:动作名 + (自定义时)恢复默认 + 键位按钮(点击进入录制)。
fn row(app: &mut App, ui: &mut Ui<'_>, def: &'static crate::shell::shortcuts::ActionSpec) {
    let captured = app.shortcut_capture == Some(def.id);
    let custom = app.config.shortcuts.contains_key(def.id);
    let stroke =
        crate::shell::shortcuts::stroke(&app.config, def.id).map(crate::shell::shortcuts::beautify);
    let label = aimio_i18n::tr(def.label);
    let (recording, reset_label) = (
        t!("settings-shortcut-recording"),
        t!("settings-shortcut-reset"),
    );

    ui.row()
        .w_fill()
        .min_h(SETTINGS_ROW_MIN_H)
        .items_center()
        .gap(SPACE_3)
        .px(SETTINGS_ROW_PAD_X)
        .py(SETTINGS_ROW_PAD_Y)
        .children(|ui| {
            ui.text(label).w_fill().truncate();
            if custom
                && crate::ui::components::icon_button(ui, IconName::Trash, reset_label).clicked()
            {
                app.config.shortcuts.remove(def.id);
                ui.set_keymap(crate::shell::shortcuts::keymap(&app.config.shortcuts));
                save_config(app);
            }
            let text = if captured {
                recording.to_string()
            } else {
                stroke.clone().unwrap_or_else(|| "—".to_owned())
            };
            if ui.button(text).outline().small().w(150.).clicked() {
                app.shortcut_capture = Some(def.id);
            }
        });
}
