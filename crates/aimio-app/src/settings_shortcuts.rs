//! 设置 › 快捷键(原版 `settings_shortcuts.rs`):分组列表 + 点击键位录制 + 恢复默认。
//!
//! 动作表在 `shortcuts.rs`(DEFS 单一真源);键位读写都走 `config.shortcuts`,
//! 录制后立刻重建键位表,菜单与设置页显示同一份配置。

use aimio_i18n::Text;
use cpui::{IconName, Ui};

use crate::app::App;
use crate::components::{card, group_label, row_divider};
use crate::config_store::save_config;
use crate::tokens::{SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SPACE_3};

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let query = app.shortcut_query.trim().to_lowercase();
    let mut shown = 0usize;
    for group in crate::shortcuts::Group::ALL {
        let defs: Vec<&'static crate::shortcuts::Def> = crate::shortcuts::defs()
            .iter()
            .filter(|def| {
                def.group == group
                    && (query.is_empty() || app.tr(def.label).to_lowercase().contains(&query))
            })
            .collect();
        if defs.is_empty() {
            continue;
        }
        shown += defs.len();
        group_label(ui, app.tr(group.label()));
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
        let empty = app.tr(Text::SettingsShortcutsEmpty);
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
fn row(app: &mut App, ui: &mut Ui<'_>, def: &'static crate::shortcuts::Def) {
    let captured = app.shortcut_capture == Some(def.id);
    let custom = app.config.shortcuts.contains_key(def.id);
    let stroke = crate::shortcuts::stroke(&app.config, def.id).map(beautify);
    let label = app.tr(def.label);
    let (recording, reset_label) = (app.tr(Text::ShortcutRecording), app.tr(Text::ShortcutReset));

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
                && ui
                    .button("")
                    .ghost()
                    .small()
                    .icon(IconName::Trash)
                    .icon_only()
                    .tooltip(reset_label)
                    .clicked()
            {
                app.config.shortcuts.remove(def.id);
                ui.set_keymap(crate::shortcuts::keymap(&app.config.shortcuts));
                save_config(app);
            }
            let text = if captured {
                recording
            } else {
                stroke.as_deref().unwrap_or("—")
            };
            if ui.button(text).outline().small().w(150.).clicked() {
                app.shortcut_capture = Some(def.id);
            }
        });
}

/// `mod-shift-s` → `Ctrl+Shift+S`;配置里已美化的文本原样保留。
fn beautify(stroke: &str) -> String {
    stroke
        .split('-')
        .map(|part| match part.to_lowercase().as_str() {
            "mod" | "secondary" | "cmd" | "ctrl" | "control" => "Ctrl".to_owned(),
            "shift" => "Shift".to_owned(),
            "alt" | "option" => "Alt".to_owned(),
            other => other.to_uppercase(),
        })
        .collect::<Vec<_>>()
        .join("+")
}
