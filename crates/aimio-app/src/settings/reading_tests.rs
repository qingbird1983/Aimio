//! 外观›文档 阅读偏好设置测试（Phase-27：档位/自定义步进器/段落间距/默认显示编辑）。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aimio_config::{Config, DefaultLayout, READING_LINE_HEIGHT_DEFAULT};
use cpui_test::{Harness, Role, Setup};

use super::*;

fn settings_harness(tag: &str) -> (Harness<App>, PathBuf) {
    let root = std::env::temp_dir().join(format!(
        "aimio-reading-settings-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1200, 900),
        crate::boot::offscreen("settings/appearance", None, None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.config_file = Some(root.join("config.json"));
    harness.settle();
    (harness, root)
}

/// 在 `row_label` 这一行内点击名为 `option` 的分段按钮（三组档位共用「标准」「自定义」等文案，
/// 按与行标签的纵向距离选出属于该行的项）。
fn click_option(harness: &mut Harness<App>, row_label: &str, option: &str) {
    let row_y = harness
        .all(Role::Label)
        .into_iter()
        .find(|node| node.name() == Some(row_label))
        .unwrap_or_else(|| panic!("row label {row_label:?}"))
        .rect()
        .y;
    let target = harness
        .all(Role::RadioButton)
        .into_iter()
        .filter(|node| node.name() == Some(option))
        .min_by(|a, b| {
            (a.rect().y - row_y)
                .abs()
                .partial_cmp(&(b.rect().y - row_y).abs())
                .unwrap()
        })
        .unwrap_or_else(|| panic!("option {option:?} in row {row_label:?}"));
    harness.click_at(target.center());
    harness.settle();
}

fn spin_value(harness: &Harness<App>) -> f64 {
    harness
        .only(Role::SpinButton)
        .node
        .numeric_value()
        .expect("spin numeric value")
}

fn click_spin(harness: &mut Harness<App>) {
    let center = harness.only(Role::SpinButton).center();
    harness.click_at(center);
    harness.settle();
}

#[test]
fn font_size_presets_and_custom_stepper_persist() {
    let (mut harness, root) = settings_harness("font-size");
    assert_eq!(harness.app.config.reading_font_size, 15);

    click_option(&mut harness, "正文字号", "小");
    assert_eq!(harness.app.config.reading_font_size, 13);
    let saved = Config::load(&root.join("config.json")).expect("saved");
    assert_eq!(saved.reading_font_size, 13);

    // 点自定义不改值，滑出步进器显示当前使用值（13）。
    click_option(&mut harness, "正文字号", "自定义");
    assert_eq!(harness.app.config.reading_font_size, 13);
    assert!((spin_value(&harness) - 13.0).abs() < 1e-6);

    // 上箭头步进 1；防抖 300ms 后写盘。
    click_spin(&mut harness);
    harness.key(cpui::Key::Up);
    harness.settle();
    assert_eq!(harness.app.config.reading_font_size, 14);
    harness.advance(Duration::from_millis(350));
    harness.settle();
    let saved = Config::load(&root.join("config.json")).expect("saved");
    assert_eq!(saved.reading_font_size, 14);

    // 切回标准：写回 15、步进器收起。
    click_option(&mut harness, "正文字号", "标准");
    assert_eq!(harness.app.config.reading_font_size, 15);
    assert!(harness.all(Role::SpinButton).is_empty(), "panel hidden");

    // 其余档位值。
    click_option(&mut harness, "正文字号", "大");
    assert_eq!(harness.app.config.reading_font_size, 17);
    click_option(&mut harness, "正文字号", "特大");
    assert_eq!(harness.app.config.reading_font_size, 19);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn line_height_presets_and_custom_stepper() {
    let (mut harness, root) = settings_harness("line-height");
    assert_eq!(
        harness.app.config.reading_line_height,
        READING_LINE_HEIGHT_DEFAULT
    );
    assert!((harness.app.config.reading_line_height - 1.4).abs() < 1e-6);

    click_option(&mut harness, "行距", "紧凑");
    assert!((harness.app.config.reading_line_height - 1.2).abs() < 1e-6);

    click_option(&mut harness, "行距", "自定义");
    assert!((harness.app.config.reading_line_height - 1.2).abs() < 1e-6);
    assert!((spin_value(&harness) - 1.2).abs() < 1e-6);

    click_spin(&mut harness);
    harness.key(cpui::Key::Up);
    harness.settle();
    assert!((harness.app.config.reading_line_height - 1.3).abs() < 1e-5);
    harness.advance(Duration::from_millis(350));
    harness.settle();
    let saved = Config::load(&root.join("config.json")).expect("saved");
    assert!((saved.reading_line_height - 1.3).abs() < 1e-5);

    click_option(&mut harness, "行距", "宽松");
    assert!((harness.app.config.reading_line_height - 1.6).abs() < 1e-6);
    assert!(harness.all(Role::SpinButton).is_empty(), "panel hidden");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn paragraph_spacing_presets_and_custom_stepper() {
    let (mut harness, root) = settings_harness("paragraph-spacing");
    assert!((harness.app.config.reading_paragraph_spacing - 8.0).abs() < 1e-6);

    click_option(&mut harness, "段落间距", "紧凑");
    assert!((harness.app.config.reading_paragraph_spacing - 4.0).abs() < 1e-6);
    click_option(&mut harness, "段落间距", "宽松");
    assert!((harness.app.config.reading_paragraph_spacing - 12.0).abs() < 1e-6);
    let saved = Config::load(&root.join("config.json")).expect("saved");
    assert!((saved.reading_paragraph_spacing - 12.0).abs() < 1e-6);

    click_option(&mut harness, "段落间距", "自定义");
    assert!((spin_value(&harness) - 12.0).abs() < 1e-6);
    click_spin(&mut harness);
    harness.key(cpui::Key::Down);
    harness.settle();
    assert!((harness.app.config.reading_paragraph_spacing - 11.0).abs() < 1e-6);
    harness.advance(Duration::from_millis(350));
    harness.settle();
    let saved = Config::load(&root.join("config.json")).expect("saved");
    assert!((saved.reading_paragraph_spacing - 11.0).abs() < 1e-6);

    click_option(&mut harness, "段落间距", "标准");
    assert!((harness.app.config.reading_paragraph_spacing - 8.0).abs() < 1e-6);
    assert!(harness.all(Role::SpinButton).is_empty(), "panel hidden");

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

        // 行距单独变化也重排：标准字号 + 大行距后高度大于默认。
        harness.app.config.reading_font_size = 15;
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

/// 段落间距只改变块间距（标准 8 → 宽松 12），正文行高不变。
#[test]
fn paragraph_spacing_changes_block_gap() {
    let root = std::env::temp_dir().join(format!("aimio-reading-gap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("doc.md");
    std::fs::write(&path, "第一段测试文字。\n\n第二段测试文字。\n").unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1200, 900),
        crate::boot::offscreen("preview", Some(path), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    let deadline = Instant::now() + Duration::from_secs(5);
    let two_labels = |harness: &Harness<App>| {
        let find = |needle: &str| {
            harness
                .all(Role::Label)
                .into_iter()
                .find(|node| node.name().is_some_and(|name| name.contains(needle)))
                .unwrap_or_else(|| panic!("label {needle}"))
                .rect()
        };
        (find("第一段测试文字。"), find("第二段测试文字。"))
    };
    while !harness.all(Role::Label).iter().any(|node| {
        node.name()
            .is_some_and(|name| name.contains("第一段测试文字。"))
    }) {
        assert!(Instant::now() < deadline, "文档未落地");
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
    assert!((harness.app.typography().block_gap - 8.0).abs() < 1e-4);
    let (first, second) = two_labels(&harness);
    let base_gap = second.y - (first.y + first.h);

    harness.app.config.reading_paragraph_spacing = 12.0;
    harness.frame();
    harness.settle();
    assert!((harness.app.typography().block_gap - 12.0).abs() < 1e-4);
    let (first, second) = two_labels(&harness);
    let wide_gap = second.y - (first.y + first.h);
    assert!(
        (wide_gap - base_gap - 4.0).abs() < 1.5,
        "paragraph gap should grow by 4px: {base_gap} -> {wide_gap}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 默认显示「编辑」：新开文档解析就绪后自动解锁进入所见即所得编辑页。
#[test]
fn default_layout_edit_opens_editing_page() {
    let root = std::env::temp_dir().join(format!("aimio-reading-edit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("doc.md");
    std::fs::write(&path, "# 标题\n\n打开即编辑。\n").unwrap();
    let mut app = crate::boot::offscreen("empty", None, None, false);
    app.config.default_layout = DefaultLayout::Edit;
    app.open_document(path);
    let mut harness = Harness::with(Setup::new().size(1200, 900), app);
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    assert_eq!(harness.app.layout, crate::app::Layout::Preview);
    assert!(
        !harness.app.page_locked && harness.app.is_editing_page(),
        "edit default unlocks WYSIWYG after load"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn show_markup_switch_updates_config_and_persists() {
    let root = std::env::temp_dir().join(format!("aimio-markup-settings-{}", std::process::id()));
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
    // Phase-27 字体/排版偏好行加入后，显示标记行在首屏下方。
    harness.scroll_at((900., 450.), 0., 400.);
    harness.settle();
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
    let root = std::env::temp_dir().join(format!("aimio-assist-settings-{}", std::process::id()));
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
    // Phase-27 字体/排版偏好行加入后，输入辅助行在首屏下方。
    harness.scroll_at((900., 450.), 0., 500.);
    harness.settle();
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
