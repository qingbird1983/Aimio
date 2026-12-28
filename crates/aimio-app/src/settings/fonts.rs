//! 外观 › 文档：文档字体 / 代码字体下拉（Phase-27 Q-225-B）。
//!
//! 系统字体列表由启动后台线程预扫（`cpui::installed_fonts`）；就绪前显示「读取中」禁用。
//! 下拉带搜索与限高滚动，等宽字体排前并标注；选中后 `FontSpec::check` 校验，可用才写入
//! 配置并即时换字体（`ui.set_fonts`），不可用留在原值并给行内提示。配置字体缺失时回退
//! 跟随主题并提示；缺字由系统回退。

use std::sync::Arc;

use aimio_i18n::t;
use cpui::Ui;

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{menu_align, row_divider, select_trigger, setting_row};
use crate::ui::input::TextField;
use crate::ui::menu_system::{Item, custom_item, dropdown};

const FONT_SELECT_WIDTH: f32 = 220.;
const FONT_PANEL_WIDTH: f32 = 280.;
const FONT_LIST_MAX_H: f32 = 280.;

/// 系统字体条目（只保留下拉需要的字段）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FontChoice {
    pub(crate) name: String,
    pub(crate) aliases: Vec<String>,
    pub(crate) monospaced: bool,
}

impl FontChoice {
    fn matches(&self, needle: &str) -> bool {
        needle.is_empty()
            || self.name.to_lowercase().contains(needle)
            || self
                .aliases
                .iter()
                .any(|alias| alias.to_lowercase().contains(needle))
    }
}

/// 字体目录状态：后台预扫结果 + 在途通道（就绪前 `catalog` 为 `None`）。
#[derive(Default)]
pub(crate) struct FontPrefs {
    pub(crate) catalog: Option<Arc<Vec<FontChoice>>>,
    pub(crate) rx: Option<std::sync::mpsc::Receiver<Vec<FontChoice>>>,
    /// 仅在真实应用启动时置位；测试直接注入 `catalog`。
    pub(crate) preload: bool,
}

/// 等宽字体排前，组内按名称不区分大小写排序。
pub(crate) fn sort_catalog(list: &mut [FontChoice]) {
    list.sort_by_cached_key(|font| {
        (
            !font.monospaced,
            font.name.to_lowercase(),
            font.name.clone(),
        )
    });
}

/// 每帧收割/启动系统字体后台预扫。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>) {
    if app.font_prefs.catalog.is_none() && app.font_prefs.rx.is_none() && app.font_prefs.preload {
        let (tx, rx) = std::sync::mpsc::channel();
        let waker = ui.waker();
        std::thread::spawn(move || {
            let list: Vec<FontChoice> = cpui::installed_fonts()
                .iter()
                .map(|family| FontChoice {
                    name: family.name.clone(),
                    aliases: family.aliases.clone(),
                    monospaced: family.monospaced,
                })
                .collect();
            let _ = tx.send(list);
            waker.wake();
        });
        app.font_prefs.rx = Some(rx);
    }
    if let Some(rx) = app.font_prefs.rx.as_ref() {
        match rx.try_recv() {
            Ok(mut list) => {
                sort_catalog(&mut list);
                app.font_prefs.catalog = Some(Arc::new(list));
                app.font_prefs.rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                app.font_prefs.catalog = Some(Arc::new(Vec::new()));
                app.font_prefs.rx = None;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FontField {
    Document,
    Code,
}

#[derive(Clone)]
enum FontPick {
    Follow,
    Named(String),
}

impl FontField {
    fn key(self) -> &'static str {
        match self {
            Self::Document => "doc",
            Self::Code => "code",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Document => t!("settings-reading-font"),
            Self::Code => t!("settings-reading-code-font"),
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Document => t!("settings-reading-font-desc"),
            Self::Code => t!("settings-reading-code-font-desc"),
        }
    }

    fn configured(self, app: &App) -> Option<&str> {
        match self {
            Self::Document => app.config.reading_font.as_deref(),
            Self::Code => app.config.reading_code_font.as_deref(),
        }
    }

    fn set(self, app: &mut App, value: Option<String>) {
        match self {
            Self::Document => app.config.reading_font = value,
            Self::Code => app.config.reading_code_font = value,
        }
    }
}

/// 两行：文档字体、代码字体（前后分隔线由调用方放）。
pub(crate) fn rows(app: &mut App, ui: &mut Ui<'_>) {
    font_row(app, ui, FontField::Document);
    row_divider(ui);
    font_row(app, ui, FontField::Code);
}

fn font_row(app: &mut App, ui: &mut Ui<'_>, field: FontField) {
    let label = field.label();
    let description = field.description();
    setting_row(ui, label, description, |ui| {
        font_control(app, ui, field, label);
    });
}

fn font_control(app: &mut App, ui: &mut Ui<'_>, field: FontField, label: &str) {
    let theme = ui.theme();
    let (size, small, muted, danger) = (
        theme.font_size,
        theme.font_size_sm,
        theme.muted_foreground,
        theme.danger,
    );
    let configured = field.configured(app).map(str::to_owned);
    let configured_ok = configured
        .as_deref()
        .map(|name| {
            ui.local_mut(
                ("settings-font-valid", field.key()),
                || None::<(String, bool)>,
                |slot| {
                    if slot.as_ref().is_none_or(|(cached, _)| cached != name) {
                        let ok = cpui::FontSpec::Name(name.to_owned()).check().is_ok();
                        *slot = Some((name.to_owned(), ok));
                    }
                    slot.as_ref().is_some_and(|(_, ok)| *ok)
                },
            )
        })
        .unwrap_or(true);
    let missing = configured.as_deref().filter(|_| !configured_ok);
    let follow_label = t!("settings-font-follow");
    let effective = if missing.is_some() {
        follow_label.to_string()
    } else {
        configured
            .clone()
            .unwrap_or_else(|| follow_label.to_string())
    };

    let control = ui.column().w(FONT_SELECT_WIDTH).items_end().gap(4.);
    control.children(|ui| {
        if let Some(catalog) = app.font_prefs.catalog.clone() {
            let trigger = select_trigger(
                ui,
                &app.menu,
                field.key(),
                FONT_SELECT_WIDTH,
                label.to_string(),
                |ui| {
                    ui.text(effective.clone()).text_size(size).truncate();
                },
            );
            let align = menu_align(ui, &trigger);
            let current = configured.as_deref().filter(|_| missing.is_none());
            let picked = dropdown(ui, &mut app.menu, &trigger, align, |m| {
                m.width(FONT_PANEL_WIDTH);
                let field_key = field.key();
                let catalog = Arc::clone(&catalog);
                let current = current.map(str::to_owned);
                m.custom(move |ui| font_menu(ui, field_key, &catalog, current.as_deref()))
            });
            if let Some(pick) = picked {
                match pick {
                    FontPick::Follow => {
                        field.set(app, None);
                        apply_fonts(app, ui);
                        clear_error(ui, field);
                    }
                    FontPick::Named(name) => {
                        if cpui::FontSpec::Name(name.clone()).check().is_err() {
                            ui.local_mut(
                                ("settings-font-error", field.key()),
                                || None::<String>,
                                |slot| *slot = Some(t!("settings-font-unavailable").to_string()),
                            );
                            ui.request_repaint();
                        } else {
                            field.set(app, Some(name));
                            apply_fonts(app, ui);
                            clear_error(ui, field);
                        }
                    }
                }
            }
        } else {
            // 系统字体仍在后台读取：禁用态占位。
            ui.row()
                .w(FONT_SELECT_WIDTH)
                .h(theme.control_height)
                .px(10.)
                .items_center()
                .rounded(theme.radius)
                .bg(theme.surface)
                .border(1, theme.border)
                .children(|ui| {
                    ui.text(t!("settings-font-loading"))
                        .text_size(size)
                        .text_color(muted)
                        .truncate();
                });
        }
        let select_error = ui.local(("settings-font-error", field.key()), || None::<String>);
        let hint = if let Some(name) = missing {
            Some(t!("settings-font-missing-fallback", name = name.to_owned()).to_string())
        } else {
            select_error
        };
        if let Some(hint) = hint {
            ui.text(hint).text_size(small).text_color(danger);
        }
    });
}

fn clear_error(ui: &mut Ui<'_>, field: FontField) {
    ui.local_mut(
        ("settings-font-error", field.key()),
        || None::<String>,
        |slot| {
            *slot = None;
        },
    );
}

/// 写入配置并即时换字体：`ui.set_fonts` 在帧末应用到共享字体系统，下一帧按新字体重排。
fn apply_fonts(app: &mut App, ui: &mut Ui<'_>) {
    let fonts = crate::preview::fonts::document_fonts_for(
        app.config.reading_font.as_deref(),
        app.config.reading_code_font.as_deref(),
    );
    ui.set_fonts(fonts);
    ui.request_repaint();
    save_config(app);
}

fn font_menu(
    ui: &mut Ui<'_>,
    field_key: &'static str,
    catalog: &[FontChoice],
    current: Option<&str>,
) -> Option<FontPick> {
    let mut picked = None;
    let width = ui.available_width();
    ui.column().w(width).gap(6.).children(|ui| {
        let search_key = ("font-search", field_key);
        let mut query = ui.local(search_key, String::new);
        let search_hint = t!("settings-font-search");
        let changed = ui
            .add(
                TextField::new(&mut query)
                    .placeholder(search_hint)
                    .aria_label(search_hint)
                    .w_fill(),
            )
            .changed();
        if changed {
            ui.local_mut(search_key, String::new, |slot| *slot = query.clone());
        }
        let needle = query.trim().to_lowercase();
        let follow = Item::new(t!("settings-font-follow")).checked(current.is_none());
        if custom_item(ui, follow, width, false) {
            picked = Some(FontPick::Follow);
        }
        ui.column().w_fill().py(2.).children(|ui| {
            ui.separator();
        });
        ui.scroll().w_fill().max_h(FONT_LIST_MAX_H).children(|ui| {
            ui.column().w_fill().children(|ui| {
                let mut any = false;
                for choice in catalog.iter().filter(|choice| choice.matches(&needle)) {
                    any = true;
                    let mut item = Item::new(choice.name.clone())
                        .checked(current == Some(choice.name.as_str()));
                    if choice.monospaced {
                        item = item.shortcut_if(Some(t!("settings-font-monospace").to_string()));
                    }
                    if custom_item(ui, item, width, false) {
                        picked = Some(FontPick::Named(choice.name.clone()));
                    }
                }
                if !any {
                    ui.column().w_fill().px(8.).py(8.).children(|ui| {
                        let muted = ui.theme().muted_foreground;
                        let small = ui.theme().font_size_sm;
                        ui.text(t!("settings-font-no-match"))
                            .text_size(small)
                            .text_color(muted);
                    });
                }
            });
        });
        if picked.is_some() {
            ui.local_mut(search_key, String::new, |slot| slot.clear());
        }
    });
    picked
}

#[cfg(test)]
#[path = "fonts_tests.rs"]
mod tests;
