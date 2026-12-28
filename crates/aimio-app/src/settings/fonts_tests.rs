//! 外观 › 文档字体 / 代码字体下拉测试（Phase-27 Q-225-B：加载/搜索/选择/校验/回退）。

use std::path::PathBuf;
use std::sync::Arc;

use aimio_config::Config;
use aimio_i18n::t;
use cpui_test::{Harness, Role, Setup};

use super::*;

fn settings_harness(tag: &str) -> (Harness<App>, PathBuf) {
    let root =
        std::env::temp_dir().join(format!("aimio-font-settings-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut harness = Harness::with(
        Setup::new()
            .size(1200, 900)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("settings/appearance", None, None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.config_file = Some(root.join("config.json"));
    harness.settle();
    (harness, root)
}

fn catalog(entries: &[(&str, bool)]) -> Arc<Vec<FontChoice>> {
    Arc::new(
        entries
            .iter()
            .map(|(name, monospaced)| FontChoice {
                name: (*name).to_owned(),
                aliases: Vec::new(),
                monospaced: *monospaced,
            })
            .collect(),
    )
}

fn find_label(harness: &Harness<App>, needle: &str) -> bool {
    harness
        .all(Role::Label)
        .into_iter()
        .any(|node| node.name().is_some_and(|name| name.contains(needle)))
}

#[test]
fn loading_state_disables_fonts_until_catalog_arrives() {
    let (mut harness, root) = settings_harness("loading");
    assert!(find_label(&harness, "正在读取系统字体"), "loading hint");
    assert!(
        harness
            .find(Role::Button, t!("settings-reading-font"))
            .is_none()
    );

    harness.app.font_prefs.catalog = Some(catalog(&[("Arial", false)]));
    harness.frame();
    harness.settle();
    assert!(!find_label(&harness, "正在读取系统字体"));
    assert!(
        harness
            .find(Role::Button, t!("settings-reading-font"))
            .is_some()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn font_dropdown_searches_lists_styles_and_applies_immediately() {
    let (mut harness, root) = settings_harness("select");
    harness.app.font_prefs.catalog = Some(catalog(&[
        ("No Such Font", false),
        ("Arial", false),
        ("Consolas", true),
    ]));
    harness.frame();
    harness.settle();

    // 代码字体行附带建议等宽字体的小字说明。
    assert!(find_label(
        &harness,
        "行内代码和代码块用这个字体，建议选等宽字体。"
    ));

    // 文档字体：搜索过滤 → 选中 → 即时应用并落盘。
    let doc_label = t!("settings-reading-font");
    harness.click(Role::Button, doc_label);
    harness.settle();
    harness.click(Role::TextInput, t!("settings-font-search"));
    harness.settle();
    harness.type_text("ari");
    harness.settle();
    let typed = harness
        .get(Role::TextInput, t!("settings-font-search"))
        .node
        .value()
        .map(str::to_owned);
    assert_eq!(typed.as_deref(), Some("ari"), "search input receives text");
    let menu_items: Vec<String> = harness
        .all(Role::MenuItem)
        .into_iter()
        .filter_map(|node| node.name().map(str::to_owned))
        .collect();
    assert!(harness.find(Role::MenuItem, "Arial").is_some());
    assert!(
        harness.find(Role::MenuItem, "Consolas").is_none(),
        "search filters the list: {menu_items:?}"
    );
    harness.click(Role::MenuItem, "Arial");
    harness.settle();
    assert_eq!(harness.app.config.reading_font.as_deref(), Some("Arial"));
    let applied = harness.ctx.current_fonts().expect("fonts switched");
    assert_eq!(
        applied.stacks[8].fonts,
        vec![cpui::FontSpec::Name("Arial".into())]
    );
    let saved = Config::load(&root.join("config.json")).expect("saved");
    assert_eq!(saved.reading_font.as_deref(), Some("Arial"));

    // 代码字体：等宽排前并带标注（条目文本由列表行显示），选择 Consolas 生效。
    let code_label = t!("settings-reading-code-font");
    harness.click(Role::Button, code_label);
    harness.settle();
    harness.click(Role::MenuItem, "Consolas");
    harness.settle();
    assert_eq!(
        harness.app.config.reading_code_font.as_deref(),
        Some("Consolas")
    );
    let applied = harness.ctx.current_fonts().expect("fonts switched");
    assert_eq!(
        applied.stacks[9].fonts,
        vec![cpui::FontSpec::Name("Consolas".into())]
    );
    assert!(applied.stacks[9].monospaced);
    let saved = Config::load(&root.join("config.json")).expect("saved");
    assert_eq!(saved.reading_code_font.as_deref(), Some("Consolas"));

    // 选回「跟随主题」清空配置并恢复空字体栈。
    harness.click(Role::Button, code_label);
    harness.settle();
    harness.click(Role::MenuItem, t!("settings-font-follow"));
    harness.settle();
    assert_eq!(harness.app.config.reading_code_font, None);
    let applied = harness.ctx.current_fonts().expect("fonts switched");
    assert!(applied.stacks[9].fonts.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn unavailable_font_selection_keeps_previous_value_and_shows_hint() {
    let (mut harness, root) = settings_harness("invalid");
    harness.app.font_prefs.catalog = Some(catalog(&[("Arial", false), ("No Such Font", false)]));
    harness.frame();
    harness.settle();

    let doc_label = t!("settings-reading-font");
    harness.click(Role::Button, doc_label);
    harness.settle();
    harness.click(Role::MenuItem, "Arial");
    harness.settle();
    assert_eq!(harness.app.config.reading_font.as_deref(), Some("Arial"));

    harness.click(Role::Button, doc_label);
    harness.settle();
    harness.click(Role::MenuItem, "No Such Font");
    harness.settle();
    assert_eq!(
        harness.app.config.reading_font.as_deref(),
        Some("Arial"),
        "unusable font leaves the previous value"
    );
    assert!(find_label(&harness, t!("settings-font-unavailable")));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn missing_configured_font_falls_back_to_theme_with_hint() {
    let (mut harness, root) = settings_harness("missing");
    harness.app.config.reading_font = Some("No Such Font".to_owned());
    harness.app.font_prefs.catalog = Some(catalog(&[("Arial", false)]));
    harness.frame();
    harness.settle();
    assert!(find_label(
        &harness,
        "字体“No Such Font”不可用，已回退为跟随主题"
    ));
    assert_eq!(
        harness.app.config.reading_font.as_deref(),
        Some("No Such Font"),
        "configured value is kept for the user to replace"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn appearance_document_rows_follow_the_planned_order() {
    let (mut harness, root) = settings_harness("order");
    harness.app.font_prefs.catalog = Some(catalog(&[("Arial", false)]));
    harness.frame();
    harness.settle();
    let order = [
        "文档默认显示",
        "文档字体",
        "代码字体",
        "正文字号",
        "行距",
        "段落间距",
        "正文宽度",
        "显示 Markdown 标记",
        "输入辅助",
        "分屏滚动同步",
        "显示状态栏内容",
    ];
    let labels = harness.all(Role::Label);
    let mut last = f32::NEG_INFINITY;
    for name in order {
        let y = labels
            .iter()
            .filter(|node| node.name() == Some(name))
            .map(|node| node.rect().y)
            .fold(f32::INFINITY, f32::min);
        assert!(y.is_finite(), "row label {name:?} shown");
        assert!(y >= last, "row {name:?} at {y} must follow {last}");
        last = y;
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn catalog_sort_puts_monospace_first_and_matches_aliases() {
    let mut list = vec![
        FontChoice {
            name: "Zeta".to_owned(),
            aliases: Vec::new(),
            monospaced: false,
        },
        FontChoice {
            name: "Beta Mono".to_owned(),
            aliases: Vec::new(),
            monospaced: true,
        },
        FontChoice {
            name: "Alpha Mono".to_owned(),
            aliases: Vec::new(),
            monospaced: true,
        },
        FontChoice {
            name: "Alpha".to_owned(),
            aliases: vec!["微软雅黑".to_owned()],
            monospaced: false,
        },
    ];
    sort_catalog(&mut list);
    let names: Vec<&str> = list.iter().map(|font| font.name.as_str()).collect();
    assert_eq!(names, ["Alpha Mono", "Beta Mono", "Alpha", "Zeta"]);
    assert!(list[2].matches("雅黑"), "aliases take part in search");
    assert!(list[1].matches("mono"));
    assert!(!list[3].matches("alpha"));
}
