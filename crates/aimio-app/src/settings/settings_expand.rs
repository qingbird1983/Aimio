//! 设置「双击展开源码块」：目标块类型复选弹窗（`editor_expand_kinds`，Phase-29 M2）。

use aimio_config::SourceExpandKind;
use aimio_i18n::t;
use cpui::Ui;

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::setting_row;
use crate::ui::tokens::{SPACE_3, SPACE_4};

const DIALOG_KEY: &str = "settings-expand-kinds";

fn kind_label(kind: SourceExpandKind) -> &'static str {
    match kind {
        SourceExpandKind::ParagraphHeading => t!("settings-expand-kinds-paragraph-heading"),
        SourceExpandKind::List => t!("settings-expand-kinds-list"),
        SourceExpandKind::QuoteCallout => t!("settings-expand-kinds-quote-callout"),
        SourceExpandKind::Code => t!("settings-expand-kinds-code"),
        SourceExpandKind::Table => t!("settings-expand-kinds-table"),
        SourceExpandKind::MathDiagram => t!("settings-expand-kinds-math-diagram"),
        SourceExpandKind::Image => t!("settings-expand-kinds-image"),
        SourceExpandKind::Html => t!("settings-expand-kinds-html"),
        SourceExpandKind::Frontmatter => t!("settings-expand-kinds-frontmatter"),
        SourceExpandKind::Footnote => t!("settings-expand-kinds-footnote"),
    }
}

pub(crate) fn selected_summary(kinds: &[SourceExpandKind]) -> String {
    if kinds.is_empty() {
        return t!("settings-expand-kinds-none").to_string();
    }
    if kinds.len() >= SourceExpandKind::ALL.len() {
        return t!("settings-expand-kinds-all").to_string();
    }
    SourceExpandKind::ALL
        .iter()
        .filter(|kind| kinds.contains(kind))
        .map(|kind| kind_label(*kind))
        .collect::<Vec<_>>()
        .join(t!("settings-expand-kinds-separator"))
}

/// 通用页「编辑」分组里的一行：摘要按钮 + 目标类型复选弹窗。
pub(crate) fn row(app: &mut App, ui: &mut Ui<'_>) {
    let summary = selected_summary(&app.config.editor_expand_kinds);
    let mut open = false;
    setting_row(
        ui,
        t!("settings-expand-kinds"),
        t!("settings-expand-kinds-desc"),
        |ui| {
            if ui.button(summary).clicked() {
                open = true;
            }
        },
    );
    if open {
        ui.open_dialog(DIALOG_KEY);
    }
    picker(app, ui);
}

fn picker(app: &mut App, ui: &mut Ui<'_>) {
    if !ui.is_dialog_open(DIALOG_KEY) {
        return;
    }
    let mut kinds = app.config.editor_expand_kinds.clone();
    let mut changed = false;
    let mut done = false;
    ui.dialog(DIALOG_KEY)
        .title(t!("settings-expand-kinds"))
        .children(|ui| {
            ui.column().gap(SPACE_4).children(|ui| {
                let muted = ui.theme().muted_foreground;
                let size = ui.theme().font_size_sm;
                ui.text(t!("settings-expand-kinds-desc"))
                    .text_size(size)
                    .text_color(muted);
                for kind in SourceExpandKind::ALL {
                    let mut checked = kinds.contains(&kind);
                    if ui.checkbox(&mut checked, kind_label(kind)).changed() {
                        if checked {
                            kinds.push(kind);
                        } else {
                            kinds.retain(|item| *item != kind);
                        }
                        kinds.sort();
                        changed = true;
                    }
                }
                ui.row().justify_end().gap(SPACE_3).children(|ui| {
                    if ui
                        .button(t!("settings-expand-kinds-done"))
                        .primary()
                        .clicked()
                    {
                        done = true;
                    }
                });
            });
        });
    if changed {
        app.config.editor_expand_kinds = kinds;
        save_config(app);
    }
    if done {
        ui.close_dialog(DIALOG_KEY);
    }
}
