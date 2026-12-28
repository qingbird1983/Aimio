//! 外观›文档的阅读排版偏好（Phase-6 W2 / Phase-27）：
//! 正文字号 / 行距 / 段落间距 = 分段档位 + 自定义 `− 数值 +` 步进器（选中自定义才滑出，
//! 初始显示当前生效值）；正文宽度四档。
//!
//! 档位只是配置绝对值的 UI 映射；改动写 `App.config`（档位点击立即落盘，步进器防抖落盘）。
//! 字号/行距/段落间距变化由 `panes::reading_body` 的 `reading_style_key` 作废旧高度表（原文/译文同清）。

use aimio_config::{
    BodyWidth, READING_FONT_SIZE_DEFAULT, READING_FONT_SIZE_LARGE, READING_FONT_SIZE_MAX,
    READING_FONT_SIZE_MIN, READING_FONT_SIZE_SMALL, READING_FONT_SIZE_XLARGE,
    READING_LINE_HEIGHT_COMPACT, READING_LINE_HEIGHT_DEFAULT, READING_LINE_HEIGHT_LOOSE,
    READING_LINE_HEIGHT_MAX, READING_LINE_HEIGHT_MIN, READING_PARAGRAPH_SPACING_COMPACT,
    READING_PARAGRAPH_SPACING_DEFAULT, READING_PARAGRAPH_SPACING_LOOSE,
    READING_PARAGRAPH_SPACING_MAX, READING_PARAGRAPH_SPACING_MIN,
};
use aimio_i18n::t;
use cpui::Ui;

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{row_divider, setting_row};
use crate::ui::motion::fold_vertical;

/// 自定义步进器宽度（DIP）。
const STEPPER_WIDTH: f32 = 132.;

/// 字号档位（Standard = 15；Custom 时值取配置绝对值）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum SizePreset {
    Small,
    Standard,
    Large,
    XLarge,
    Custom,
}

impl SizePreset {
    fn of(value: u8) -> Self {
        match value {
            READING_FONT_SIZE_SMALL => Self::Small,
            READING_FONT_SIZE_DEFAULT => Self::Standard,
            READING_FONT_SIZE_LARGE => Self::Large,
            READING_FONT_SIZE_XLARGE => Self::XLarge,
            _ => Self::Custom,
        }
    }

    fn value(self) -> Option<u8> {
        match self {
            Self::Small => Some(READING_FONT_SIZE_SMALL),
            Self::Standard => Some(READING_FONT_SIZE_DEFAULT),
            Self::Large => Some(READING_FONT_SIZE_LARGE),
            Self::XLarge => Some(READING_FONT_SIZE_XLARGE),
            Self::Custom => None,
        }
    }
}

/// 行距 / 段落间距共用档位（Standard = 默认值；Custom 时值取配置绝对值）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum RatioPreset {
    Compact,
    Standard,
    Loose,
    Custom,
}

fn matches(value: f32, target: f32) -> bool {
    (value - target).abs() < 1e-4
}

fn line_preset_of(value: f32) -> RatioPreset {
    if matches(value, READING_LINE_HEIGHT_COMPACT) {
        RatioPreset::Compact
    } else if matches(value, READING_LINE_HEIGHT_DEFAULT) {
        RatioPreset::Standard
    } else if matches(value, READING_LINE_HEIGHT_LOOSE) {
        RatioPreset::Loose
    } else {
        RatioPreset::Custom
    }
}

fn line_preset_value(preset: RatioPreset) -> Option<f32> {
    match preset {
        RatioPreset::Compact => Some(READING_LINE_HEIGHT_COMPACT),
        RatioPreset::Standard => Some(READING_LINE_HEIGHT_DEFAULT),
        RatioPreset::Loose => Some(READING_LINE_HEIGHT_LOOSE),
        RatioPreset::Custom => None,
    }
}

fn spacing_preset_of(value: f32) -> RatioPreset {
    if matches(value, READING_PARAGRAPH_SPACING_COMPACT) {
        RatioPreset::Compact
    } else if matches(value, READING_PARAGRAPH_SPACING_DEFAULT) {
        RatioPreset::Standard
    } else if matches(value, READING_PARAGRAPH_SPACING_LOOSE) {
        RatioPreset::Loose
    } else {
        RatioPreset::Custom
    }
}

fn spacing_preset_value(preset: RatioPreset) -> Option<f32> {
    match preset {
        RatioPreset::Compact => Some(READING_PARAGRAPH_SPACING_COMPACT),
        RatioPreset::Standard => Some(READING_PARAGRAPH_SPACING_DEFAULT),
        RatioPreset::Loose => Some(READING_PARAGRAPH_SPACING_LOOSE),
        RatioPreset::Custom => None,
    }
}

/// 滑出步进器：`open` 时按 fold 进度裁剪展开，高度状态保存在 `ui.local`。
fn custom_panel(ui: &mut Ui<'_>, index: u8, open: bool, content: impl FnOnce(&mut Ui<'_>)) {
    let height = ui.local(("reading-custom-h", index), || 0.0_f32);
    let measured = fold_vertical(
        ui,
        ("reading-custom-panel", index),
        open,
        height,
        0.0,
        content,
    );
    if (measured - height).abs() > 0.01 {
        ui.local_mut(
            ("reading-custom-h", index),
            || 0.0_f32,
            |value| {
                *value = measured;
            },
        );
    }
}

/// 档位选择后的本地状态：点「自定义」只进入自定义模式（不改值）；点其它档位写值并立即落盘。
fn set_custom_mode(ui: &mut Ui<'_>, index: u8, custom: bool) {
    ui.local_mut(
        ("reading-custom", index),
        || false,
        |value| {
            *value = custom;
        },
    );
}

fn font_size_row(app: &mut App, ui: &mut Ui<'_>) {
    let label = t!("settings-reading-font-size");
    setting_row(ui, label, t!("settings-reading-font-size-desc"), |ui| {
        let forced = ui.local(("reading-custom", 0_u8), || false);
        let mut selected = if forced {
            SizePreset::Custom
        } else {
            SizePreset::of(app.config.reading_font_size)
        };
        let before = selected;
        ui.segmented(&mut selected)
            .aria_label(label)
            .children(|group| {
                group.item(
                    SizePreset::Small,
                    t!("settings-reading-font-size-preset-small"),
                );
                group.item(SizePreset::Standard, t!("settings-reading-preset-standard"));
                group.item(
                    SizePreset::Large,
                    t!("settings-reading-font-size-preset-large"),
                );
                group.item(
                    SizePreset::XLarge,
                    t!("settings-reading-font-size-preset-xlarge"),
                );
                group.item(SizePreset::Custom, t!("settings-reading-preset-custom"));
            });
        if selected != before {
            set_custom_mode(ui, 0, selected == SizePreset::Custom);
            if let Some(value) = selected.value() {
                app.config.reading_font_size = value;
                save_config(app);
            }
        } else if selected == SizePreset::Custom && !forced {
            // 配置值不在档位上：进入自定义模式并保持，调到档位值也不自动跳档。
            set_custom_mode(ui, 0, true);
        }
        let open = selected == SizePreset::Custom;
        custom_panel(ui, 0, open, |ui| {
            let mut value = app.config.reading_font_size;
            let changed = ui
                .number_input(&mut value, READING_FONT_SIZE_MIN..=READING_FONT_SIZE_MAX)
                .step(1)
                .steppers_around()
                .aria_label(label)
                .w(STEPPER_WIDTH)
                .changed();
            if changed {
                app.config.reading_font_size = aimio_config::clamp_reading_font_size(value);
                app.reading_changed_at = Some(ui.elapsed().as_secs_f64());
            }
        });
    });
}

fn line_height_row(app: &mut App, ui: &mut Ui<'_>) {
    let label = t!("settings-reading-line-height");
    setting_row(ui, label, t!("settings-reading-line-height-desc"), |ui| {
        let forced = ui.local(("reading-custom", 1_u8), || false);
        let mut selected = if forced {
            RatioPreset::Custom
        } else {
            line_preset_of(app.config.reading_line_height)
        };
        let before = selected;
        ui.segmented(&mut selected)
            .aria_label(label)
            .children(|group| {
                group.item(RatioPreset::Compact, t!("settings-reading-preset-compact"));
                group.item(
                    RatioPreset::Standard,
                    t!("settings-reading-preset-standard"),
                );
                group.item(RatioPreset::Loose, t!("settings-reading-preset-loose"));
                group.item(RatioPreset::Custom, t!("settings-reading-preset-custom"));
            });
        if selected != before {
            set_custom_mode(ui, 1, selected == RatioPreset::Custom);
            if let Some(value) = line_preset_value(selected) {
                app.config.reading_line_height = value;
                save_config(app);
            }
        } else if selected == RatioPreset::Custom && !forced {
            set_custom_mode(ui, 1, true);
        }
        let open = selected == RatioPreset::Custom;
        custom_panel(ui, 1, open, |ui| {
            let mut value = app.config.reading_line_height;
            let changed = ui
                .number_input(
                    &mut value,
                    READING_LINE_HEIGHT_MIN..=READING_LINE_HEIGHT_MAX,
                )
                .step(0.1)
                .decimals(1)
                .steppers_around()
                .aria_label(label)
                .w(STEPPER_WIDTH)
                .changed();
            if changed {
                // 步进吸附后的浮点值归到一位小数再落配置。
                let rounded = (value * 10.).round() / 10.;
                app.config.reading_line_height = aimio_config::clamp_reading_line_height(rounded);
                app.reading_changed_at = Some(ui.elapsed().as_secs_f64());
            }
        });
    });
}

fn paragraph_spacing_row(app: &mut App, ui: &mut Ui<'_>) {
    let label = t!("settings-reading-paragraph-spacing");
    setting_row(
        ui,
        label,
        t!("settings-reading-paragraph-spacing-desc"),
        |ui| {
            let forced = ui.local(("reading-custom", 2_u8), || false);
            let mut selected = if forced {
                RatioPreset::Custom
            } else {
                spacing_preset_of(app.config.reading_paragraph_spacing)
            };
            let before = selected;
            ui.segmented(&mut selected)
                .aria_label(label)
                .children(|group| {
                    group.item(RatioPreset::Compact, t!("settings-reading-preset-compact"));
                    group.item(
                        RatioPreset::Standard,
                        t!("settings-reading-preset-standard"),
                    );
                    group.item(RatioPreset::Loose, t!("settings-reading-preset-loose"));
                    group.item(RatioPreset::Custom, t!("settings-reading-preset-custom"));
                });
            if selected != before {
                set_custom_mode(ui, 2, selected == RatioPreset::Custom);
                if let Some(value) = spacing_preset_value(selected) {
                    app.config.reading_paragraph_spacing = value;
                    save_config(app);
                }
            } else if selected == RatioPreset::Custom && !forced {
                set_custom_mode(ui, 2, true);
            }
            let open = selected == RatioPreset::Custom;
            custom_panel(ui, 2, open, |ui| {
                let mut value = app.config.reading_paragraph_spacing;
                let changed = ui
                    .number_input(
                        &mut value,
                        READING_PARAGRAPH_SPACING_MIN..=READING_PARAGRAPH_SPACING_MAX,
                    )
                    .step(1.0)
                    .decimals(0)
                    .steppers_around()
                    .aria_label(label)
                    .w(STEPPER_WIDTH)
                    .changed();
                if changed {
                    app.config.reading_paragraph_spacing =
                        aimio_config::clamp_reading_paragraph_spacing(value.round());
                    app.reading_changed_at = Some(ui.elapsed().as_secs_f64());
                }
            });
        },
    );
}

/// 步进器停止变化 300ms 后写盘一次，避免长按/连续调整期间每步都原子写整份配置。
pub(crate) fn poll_save(app: &mut App, ui: &mut Ui<'_>) {
    if let Some(changed_at) = app.reading_changed_at
        && ui.elapsed().as_secs_f64() - changed_at > 0.3
    {
        app.reading_changed_at = None;
        save_config(app);
    }
}

/// 文档字体/代码字体 + 正文字号、行距、段落间距、正文宽度（前后分隔线由调用方放）。
pub(crate) fn rows(app: &mut App, ui: &mut Ui<'_>) {
    crate::settings::fonts::rows(app, ui);
    row_divider(ui);
    font_size_row(app, ui);
    row_divider(ui);
    line_height_row(app, ui);
    row_divider(ui);
    paragraph_spacing_row(app, ui);
    row_divider(ui);
    setting_row(
        ui,
        t!("settings-body-width"),
        t!("settings-body-width-desc"),
        |ui| {
            let mut width = app.config.body_width;
            ui.segmented(&mut width)
                .aria_label(t!("settings-body-width"))
                .children(|group| {
                    group.item(BodyWidth::Narrow, t!("settings-width-narrow"));
                    group.item(BodyWidth::Standard, t!("settings-width-standard"));
                    group.item(BodyWidth::Wide, t!("settings-width-wide"));
                    group.item(BodyWidth::Full, t!("settings-width-full"));
                });
            if width != app.config.body_width {
                app.config.body_width = width;
                save_config(app);
            }
        },
    );
}

#[cfg(test)]
#[path = "reading_tests.rs"]
mod tests;
