//! 外观›文档的阅读排版偏好：正文字号滑杆 / 行距滑杆 / 正文宽度四档（Phase-6 W2）。
//!
//! 改动直接写 `App.config` 并落盘；阅读区每帧由配置推导排版（`App::reading_style`），
//! 字号/行距变化由 `panes::reading_body` 的 `reading_style_key` 作废旧高度表（原文/译文同清）。

use aimio_config::{
    BodyWidth, READING_FONT_SIZE_MAX, READING_FONT_SIZE_MIN, READING_LINE_HEIGHT_MAX,
    READING_LINE_HEIGHT_MIN,
};
use aimio_i18n::t;
use cpui::Ui;

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{row_divider, setting_row};

/// 滑杆宽度（DIP）：固定宽，值变化不挤动左侧标签。
const SLIDER_WIDTH: f32 = 180.;

/// 行距显示文本：最多三位小数并去掉尾零（默认 1.625，拖动后为 0.1 步进）。
fn format_ratio(value: f32) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// 滑杆停止变化 300ms 后写盘一次，避免拖动期间每一步都原子写整份配置。
pub(crate) fn poll_save(app: &mut App, ui: &mut Ui<'_>) {
    if let Some(changed_at) = app.reading_changed_at
        && ui.elapsed().as_secs_f64() - changed_at > 0.3
    {
        app.reading_changed_at = None;
        save_config(app);
    }
}

/// 三行：正文字号、行距、正文宽度（前后分隔线由调用方放）。
pub(crate) fn rows(app: &mut App, ui: &mut Ui<'_>) {
    setting_row(
        ui,
        t!("settings-reading-font-size"),
        t!("settings-reading-font-size-desc"),
        |ui| {
            let mut size = app.config.reading_font_size;
            ui.row().items_center().gap(12.).children(|ui| {
                let changed = ui
                    .slider(&mut size, READING_FONT_SIZE_MIN..=READING_FONT_SIZE_MAX)
                    .step(1)
                    .w(SLIDER_WIDTH)
                    .aria_label(t!("settings-reading-font-size"))
                    .changed();
                if changed {
                    app.config.reading_font_size = aimio_config::clamp_reading_font_size(size);
                    app.reading_changed_at = Some(ui.elapsed().as_secs_f64());
                }
                let value = t!(
                    "settings-reading-font-size-value",
                    value = i64::from(app.config.reading_font_size)
                );
                ui.text(value).muted();
            });
        },
    );
    row_divider(ui);
    setting_row(
        ui,
        t!("settings-reading-line-height"),
        t!("settings-reading-line-height-desc"),
        |ui| {
            let mut line_height = app.config.reading_line_height;
            ui.row().items_center().gap(12.).children(|ui| {
                let changed = ui
                    .slider(
                        &mut line_height,
                        READING_LINE_HEIGHT_MIN..=READING_LINE_HEIGHT_MAX,
                    )
                    .step(0.1)
                    .w(SLIDER_WIDTH)
                    .aria_label(t!("settings-reading-line-height"))
                    .changed();
                // 只在用户拖动后写回：默认值 1.625 不在 0.1 步进上，静止时不能被吸附吞成 1.6。
                // 滑杆按步进吸附后的浮点值可能带尾差；落配置前归到一位小数。
                if changed {
                    let snapped = (line_height * 10.).round() / 10.;
                    app.config.reading_line_height =
                        aimio_config::clamp_reading_line_height(snapped);
                    app.reading_changed_at = Some(ui.elapsed().as_secs_f64());
                }
                let value = t!(
                    "settings-reading-line-height-value",
                    value = format_ratio(app.config.reading_line_height)
                );
                ui.text(value).muted();
            });
        },
    );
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
mod tests {
    use std::time::{Duration, Instant};

    use aimio_config::{Config, READING_LINE_HEIGHT_DEFAULT};
    use cpui_test::{Harness, Role, Setup};

    use super::*;

    #[test]
    fn sliders_and_four_widths_update_config_and_persist() {
        let root =
            std::env::temp_dir().join(format!("aimio-reading-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let config_file = root.join("config.json");
        let mut harness = Harness::with(
            Setup::new().size(1200, 900),
            crate::boot::offscreen("settings/appearance", None, None, false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.app.config_file = Some(config_file.clone());
        harness.settle();

        // 静止不写回：默认行距 1.625 保持原值且显示完整。
        assert_eq!(
            harness.app.config.reading_line_height,
            READING_LINE_HEIGHT_DEFAULT
        );
        let expected = t!(
            "settings-reading-line-height-value",
            value = format_ratio(harness.app.config.reading_line_height)
        );
        assert!(harness.find(Role::Label, &expected).is_some());
        // 四档宽度文案齐备，默认停在「标准」。
        for label in ["窄", "标准", "较宽", "全宽"] {
            assert!(harness.find(Role::RadioButton, label).is_some(), "{label}");
        }
        harness.click(Role::RadioButton, "窄");
        harness.settle();
        assert_eq!(harness.app.config.body_width, BodyWidth::Narrow);

        // 字号滑杆：可访问名「正文字号」，方向键改变档位并即时显示数值。
        let size_label = t!("settings-reading-font-size");
        assert!(
            harness.find(Role::Slider, size_label).is_some(),
            "size slider"
        );
        harness.click(Role::Slider, size_label);
        harness.settle();
        let before = harness.app.config.reading_font_size;
        harness.key(cpui::Key::Right);
        harness.settle();
        assert!(
            harness.app.config.reading_font_size > before,
            "right arrow raises size: {before} -> {}",
            harness.app.config.reading_font_size
        );
        let shown = t!(
            "settings-reading-font-size-value",
            value = i64::from(harness.app.config.reading_font_size)
        );
        assert!(harness.find(Role::Label, &shown).is_some(), "value {shown}");

        // 行距滑杆：End 到上限 2.2，并按 0.1 步进落值。
        let ratio_label = t!("settings-reading-line-height");
        assert!(
            harness.find(Role::Slider, ratio_label).is_some(),
            "line slider"
        );
        harness.click(Role::Slider, ratio_label);
        harness.settle();
        harness.key(cpui::Key::End);
        harness.settle();
        assert!(
            (harness.app.config.reading_line_height - READING_LINE_HEIGHT_MAX).abs() < 1e-4,
            "line height {}",
            harness.app.config.reading_line_height
        );
        let shown = t!(
            "settings-reading-line-height-value",
            value = format_ratio(harness.app.config.reading_line_height)
        );
        assert!(harness.find(Role::Label, &shown).is_some(), "value {shown}");

        // 改动落盘（滑杆防抖 300ms 后写一次）：配置文件里能读回新值。
        harness.advance(Duration::from_millis(350));
        harness.settle();
        let saved = Config::load(&config_file).expect("saved config");
        assert_eq!(saved.body_width, BodyWidth::Narrow);
        assert_eq!(
            saved.reading_font_size,
            harness.app.config.reading_font_size
        );
        assert!(
            (saved.reading_line_height - READING_LINE_HEIGHT_MAX).abs() < 1e-4,
            "saved line height {}",
            saved.reading_line_height
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 阅读区原文/译文/对照三处共享 `ReadingStyle`：改配置后段落高度随字号与行距变大，
    /// 且两套窗口高度表被清空重排。
    #[test]
    fn reading_config_live_updates_source_and_translation() {
        let root = std::env::temp_dir().join(format!("aimio-reading-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("doc.md");
        std::fs::write(
            &path,
            "# 标题\n\n这是一段用于验证阅读排版偏好实时生效的正文段落。\n",
        )
        .unwrap();

        for page in ["preview", "document+translation", "document+both"] {
            let mut harness = Harness::with(
                Setup::new().size(1200, 900),
                crate::boot::offscreen(page, Some(path.clone()), None, false),
            );
            crate::boot_offscreen::wait_idle(&mut harness, 30_000);
            let deadline = Instant::now() + Duration::from_secs(5);
            while !harness.all(Role::Label).iter().any(|node| {
                node.name().is_some_and(|name| {
                    name.contains("这是一段用于验证阅读排版偏好实时生效的正文段落。")
                })
            }) {
                assert!(Instant::now() < deadline, "{page}: 文档未落地");
                harness.frame();
                std::thread::sleep(Duration::from_millis(2));
            }
            if page != "preview" {
                assert!(harness.app.translation_on, "{page}: 应进入译文视图");
            }
            let small = harness
                .all(Role::Label)
                .into_iter()
                .find(|node| {
                    node.name().is_some_and(|name| {
                        name.contains("这是一段用于验证阅读排版偏好实时生效的正文段落。")
                    })
                })
                .expect("paragraph label")
                .rect()
                .h;

            harness.app.config.reading_font_size = 28;
            harness.app.config.reading_line_height = 2.0;
            harness.frame();
            harness.settle();
            let large = harness
                .all(Role::Label)
                .into_iter()
                .find(|node| {
                    node.name().is_some_and(|name| {
                        name.contains("这是一段用于验证阅读排版偏好实时生效的正文段落。")
                    })
                })
                .expect("paragraph label")
                .rect()
                .h;
            assert!(
                large > small * 1.5,
                "{page}: paragraph should grow with reading prefs: {small} -> {large}"
            );

            // 行距单独变化也重排：回到默认字号，加大行距后高度仍大于默认。
            harness.app.config.reading_font_size = 16;
            harness.app.config.reading_line_height = 2.2;
            harness.frame();
            harness.settle();
            let tall = harness
                .all(Role::Label)
                .into_iter()
                .find(|node| {
                    node.name().is_some_and(|name| {
                        name.contains("这是一段用于验证阅读排版偏好实时生效的正文段落。")
                    })
                })
                .expect("paragraph label")
                .rect()
                .h;
            assert!(
                tall > 26.0 && tall < large,
                "{page}: line height alone should change height: {tall}"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn show_markup_switch_updates_config_and_persists() {
        let root =
            std::env::temp_dir().join(format!("aimio-markup-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let config_file = root.join("config.json");
        let mut harness = Harness::with(
            Setup::new().size(1200, 900),
            crate::boot::offscreen("settings/appearance", None, None, false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.app.config_file = Some(config_file.clone());
        harness.settle();
        assert!(!harness.app.config.show_markup, "default off");
        let label = t!("settings-show-markup").to_string();
        harness.click(Role::Switch, label.as_str());
        harness.settle();
        assert!(harness.app.config.show_markup, "switch turns markup on");
        let saved = Config::load(&config_file).expect("saved config");
        assert!(saved.show_markup);
        harness.click(Role::Switch, label.as_str());
        harness.settle();
        assert!(!harness.app.config.show_markup, "switch turns markup off");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn input_assist_switch_updates_config_and_persists() {
        let root =
            std::env::temp_dir().join(format!("aimio-assist-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let config_file = root.join("config.json");
        let mut harness = Harness::with(
            Setup::new().size(1200, 900),
            crate::boot::offscreen("settings/appearance", None, None, false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.app.config_file = Some(config_file.clone());
        harness.settle();
        assert!(harness.app.config.input_assist, "default on");
        let label = t!("settings-input-assist").to_string();
        harness.click(Role::Switch, label.as_str());
        harness.settle();
        assert!(!harness.app.config.input_assist, "switch turns assist off");
        let saved = Config::load(&config_file).expect("saved config");
        assert!(!saved.input_assist);
        harness.click(Role::Switch, label.as_str());
        harness.settle();
        assert!(harness.app.config.input_assist, "switch turns assist on");
        let _ = std::fs::remove_dir_all(&root);
    }
}
