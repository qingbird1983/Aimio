//! Phase-28 只读查看器（Q-228 文本/代码、Q-229 图片）与只读门控 Harness 测试。

mod common;

use std::fs;
use std::io::Write;

use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

/// 1×1 红色 PNG（与设置显示弹窗测试同源）。
const RED_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

const SVG_WIDE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="400">
  <rect width="800" height="400" fill="#3366cc"/></svg>"##;

const STATUS_TEXT_FONT: &str = "只读";

fn source_label() -> &'static str {
    common::label("editor-source-label")
}

fn label_names(harness: &Harness<aimio_app::Offscreen>) -> Vec<String> {
    harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|element| element.name().map(str::to_owned))
        .collect()
}

fn editor_value(harness: &Harness<aimio_app::Offscreen>) -> String {
    harness
        .get(Role::MultilineTextInput, source_label())
        .node
        .value()
        .map(str::to_owned)
        .unwrap_or_default()
}

fn open_document_page(
    fixture: &common::Fixture,
    file: &std::path::Path,
) -> Harness<aimio_app::Offscreen> {
    common::open(
        "document",
        Some(file.to_path_buf()),
        Some(fixture.root.clone()),
        false,
        (1000, 700),
    )
}

#[test]
fn text_viewer_reads_only_with_language_find_and_switch_back() {
    let fixture = common::Fixture::new("viewer-text");
    let doc = fixture.write("doc.md", "# Doc\n\nBody\n");
    let notes = fixture.write("notes.txt", "first line\nsecond line\n");
    let code = fixture.write("main.rs", "fn main() {\n    let x = 1;\n}\n");

    let mut harness = open_document_page(&fixture, &notes);
    assert_eq!(harness.app.viewer_state(), "text");
    assert!(harness.app.read_only_viewer());
    assert!(harness.app.image_view().is_none());
    assert_eq!(harness.app.layout(), "preview");
    assert_eq!(harness.app.highlight_language(), "text");
    assert_eq!(editor_value(&harness), "first line\nsecond line\n");
    // 只读状态栏：只读 · N 行。
    assert!(
        label_names(&harness)
            .iter()
            .any(|name| name == "只读 · 2 行"),
        "text viewer status: {:?}",
        label_names(&harness)
    );
    // 只读窗口标题不带脏星号。
    let title = harness.app.window_title();
    assert!(
        title.contains("notes.txt") && !title.starts_with('*'),
        "title: {title}"
    );

    // 不可键入 / 粘贴 / 删除 / 回车。
    harness.click(Role::MultilineTextInput, source_label());
    harness.settle();
    harness.type_text("injected");
    harness.key(Key::Backspace);
    harness.key(Key::Delete);
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        editor_value(&harness),
        "first line\nsecond line\n",
        "readonly text viewer must ignore edits"
    );
    assert!(!harness.app.window_title().starts_with('*'));

    // 只读下可选区并复制（Ctrl+A / Ctrl+C）。
    harness.shortcut(Shortcut::command('a'));
    let copied = harness.shortcut(Shortcut::command('c'));
    assert_eq!(
        copied.clipboard.as_deref(),
        Some("first line\nsecond line\n"),
        "readonly selection and copy must work"
    );

    // Ctrl+F 只读查找：打开查找条，不提供替换开关。
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(harness.app.find_open(), "Ctrl+F opens find in text viewer");
    assert!(
        harness
            .find(Role::Button, common::label("editor-replace-toggle"))
            .is_none(),
        "readonly viewer has no replace toggle"
    );
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(!harness.app.find_open());

    // 代码文件：按扩展名高亮语言，复用同一只读路径。
    harness.app.open_path(code.clone());
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert_eq!(harness.app.viewer_state(), "text");
    assert_eq!(harness.app.highlight_language(), "rs");
    assert_eq!(editor_value(&harness), "fn main() {\n    let x = 1;\n}\n");

    // 切回 Markdown：恢复文档管线与全部能力。
    harness.app.open_path(doc.clone());
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert_eq!(harness.app.viewer_state(), "none");
    assert!(!harness.app.read_only_viewer());
    assert_eq!(harness.app.highlight_language(), "markdown");
    assert_eq!(harness.app.layout(), "split");
    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    assert_eq!(
        harness.app.layout(),
        "source",
        "markdown shortcuts restored"
    );
}

#[test]
fn text_viewer_error_states_offer_open_default() {
    let fixture = common::Fixture::new("viewer-text-errors");
    let bad = fixture.root.join("bad.txt");
    fs::write(&bad, [0x66u8, 0xFF, 0xFE, 0x67]).unwrap();
    let huge = fixture.root.join("big.log");
    let mut file = fs::File::create(&huge).unwrap();
    file.set_len(5 * 1024 * 1024 + 1).unwrap();
    file.flush().unwrap();

    let mut harness = open_document_page(&fixture, &bad);
    assert_eq!(harness.app.viewer_state(), "failed");
    assert!(harness.app.read_only_viewer());
    harness.get(Role::Label, common::label("viewer-load-failed"));
    harness.get(Role::Button, common::label("viewer-open-default-app"));
    harness.get(Role::Label, common::label("viewer-error-not-utf8"));

    harness.app.open_path(huge);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert_eq!(harness.app.viewer_state(), "failed");
    harness.get(Role::Label, common::label("viewer-load-failed"));
    harness.get(Role::Button, common::label("viewer-open-default-app"));
    assert!(
        label_names(&harness)
            .iter()
            .any(|name| name.contains("5.0 MB")),
        "too-large error should mention the 5 MiB limit: {:?}",
        label_names(&harness)
    );
}

#[test]
fn image_viewer_fits_zooms_resets_and_pans() {
    let fixture = common::Fixture::new("viewer-image");
    let doc = fixture.write("doc.md", "# Doc\n");
    let wide = fixture.write("wide.svg", SVG_WIDE);
    let tiny = fixture.root.join("tiny.png");
    fs::write(&tiny, RED_PNG).unwrap();

    let mut harness = open_document_page(&fixture, &wide);
    assert_eq!(harness.app.viewer_state(), "image");
    assert!(harness.app.read_only_viewer());
    assert_eq!(harness.app.layout(), "preview");
    // 800×400 随视口（侧栏可见）适应窗口：只缩小不放大。
    let (fit, pan) = harness.app.image_view().expect("image view");
    assert!(fit > 0 && fit <= 100, "fit percent: {fit}");
    assert_eq!(pan, (0.0, 0.0));
    let status = format!("{} · 800 × 400 · {}%", STATUS_TEXT_FONT, fit);
    let status_rect = harness.get(Role::Label, &status).rect();
    assert!(
        status_rect.y > 600.0 && status_rect.y + status_rect.h <= 700.5,
        "image viewer status bar sits at the window bottom: {status_rect:?}"
    );
    let title = harness.app.window_title();
    assert!(
        title.contains("wide.svg") && !title.starts_with('*'),
        "title: {title}"
    );

    // 滚轮放大（以指针为锚）；连续放大到 800% 上限。
    harness.scroll_at((500.0, 360.0), 0.0, -300.0);
    harness.settle();
    let zoomed = harness.app.image_view().expect("image view").0;
    assert!(zoomed > fit, "wheel zooms in: {zoomed}% > {fit}%");
    harness.scroll_at((500.0, 360.0), 0.0, -5000.0);
    harness.settle();
    assert_eq!(harness.app.image_view().map(|(pct, _)| pct), Some(800));

    // 放大后拖动平移：pan 随指针位移 (+60, +30)。
    let before = harness.app.image_view().expect("image view").1;
    harness.drag_at((500.0, 360.0), (560.0, 390.0));
    harness.settle();
    let after = harness.app.image_view().expect("image view").1;
    assert!(
        (after.0 - before.0 - 60.0).abs() < 15.0 && (after.1 - before.1 - 30.0).abs() < 15.0,
        "drag pans image: before {before:?} after {after:?}"
    );

    // Ctrl+0 复位到适应窗口。
    harness.shortcut(Shortcut::command('0'));
    harness.settle();
    assert_eq!(harness.app.image_view(), Some((fit, (0.0, 0.0))));

    // 键盘 + / - 步进缩放。
    harness.shortcut(Shortcut::new('+'));
    harness.settle();
    let plus = harness.app.image_view().expect("image view").0;
    assert!(plus > fit, "plus steps zoom in: {plus}%");
    harness.shortcut(Shortcut::new('-'));
    harness.settle();
    assert_eq!(harness.app.image_view().map(|(pct, _)| pct), Some(fit));

    // 滚轮放大后双击复位。
    harness.scroll_at((500.0, 360.0), 0.0, -400.0);
    harness.settle();
    assert!(harness.app.image_view().expect("image view").0 > fit);
    harness.click_at((500.0, 360.0));
    harness.click_at((500.0, 360.0));
    harness.settle();
    assert_eq!(harness.app.image_view(), Some((fit, (0.0, 0.0))));

    // 小图不放大（1×1 → 100%）。
    harness.app.open_path(tiny.clone());
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert_eq!(harness.app.viewer_state(), "image");
    assert_eq!(harness.app.image_view(), Some((100, (0.0, 0.0))));
    harness.get(Role::Label, "只读 · 1 × 1 · 100%");

    // 切回 Markdown 恢复。
    harness.app.open_path(doc);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert_eq!(harness.app.viewer_state(), "none");
    assert!(!harness.app.read_only_viewer());
}

#[test]
fn image_viewer_error_states() {
    let fixture = common::Fixture::new("viewer-image-errors");
    let broken = fixture.root.join("broken.png");
    fs::write(&broken, b"not an image at all").unwrap();
    let huge = fixture.root.join("huge.png");
    let mut file = fs::File::create(&huge).unwrap();
    file.set_len(256 * 1024 * 1024 + 1).unwrap();
    file.flush().unwrap();

    let mut harness = open_document_page(&fixture, &broken);
    assert_eq!(harness.app.viewer_state(), "failed");
    harness.get(Role::Label, common::label("viewer-load-failed"));
    harness.get(Role::Button, common::label("viewer-open-default-app"));
    assert!(
        label_names(&harness)
            .iter()
            .any(|name| name.contains("图片解码失败")),
        "decode failure detail: {:?}",
        label_names(&harness)
    );

    harness.app.open_path(huge);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert_eq!(harness.app.viewer_state(), "failed");
    harness.get(Role::Button, common::label("viewer-open-default-app"));
    assert!(
        label_names(&harness)
            .iter()
            .any(|name| name.contains("256.0 MB")),
        "too-large image detail: {:?}",
        label_names(&harness)
    );
}

#[test]
fn read_only_gates_hide_markdown_controls_and_shortcuts() {
    let fixture = common::Fixture::new("viewer-gates");
    let doc = fixture.write("doc.md", "# Doc\n\nBody\n");
    let notes = fixture.write("notes.txt", "alpha\nbeta\n");
    let wide = fixture.write("wide.svg", SVG_WIDE);

    let mut harness = open_document_page(&fixture, &notes);
    assert_eq!(harness.app.viewer_state(), "text");

    // 顶栏不出现锁/翻译按钮。
    for key in [
        "richtext-lock-locked",
        "richtext-lock-editing",
        "menu-translate-all",
    ] {
        assert!(
            harness.find(Role::Button, common::label(key)).is_none(),
            "readonly viewer hides top-bar control {key}"
        );
    }

    // 更多菜单只剩打开文件；没有页宽/布局/翻译/保存/导出。
    harness.click(Role::Button, common::label("menu-more"));
    harness.settle();
    harness.get(Role::MenuItem, common::label("menu-open-file"));
    for key in [
        "menu-page-width",
        "menu-save",
        "menu-save-as",
        "menu-layout-source",
        "menu-translate-all",
    ] {
        assert!(
            harness.find(Role::MenuItem, common::label(key)).is_none(),
            "readonly more-menu hides {key}"
        );
    }
    harness.key(Key::Escape);
    harness.settle();

    // 布局快捷键无效；保存/翻译/查找不触发编辑能力。
    for key in ['1', '2', '3'] {
        harness.shortcut(Shortcut::command(key));
        harness.settle();
        assert_eq!(
            harness.app.layout(),
            "preview",
            "layout shortcut {key} gated"
        );
    }
    harness.shortcut(Shortcut::command('s'));
    harness.settle();
    harness.shortcut(Shortcut::command('t'));
    harness.settle();
    assert_eq!(harness.app.viewer_state(), "text");
    assert!(!harness.app.window_title().starts_with('*'));
    harness.shortcut(Shortcut::command('h'));
    harness.settle();
    assert!(
        !harness.app.find_open(),
        "Ctrl+H replace gated in readonly viewer"
    );

    // 图片查看器：查找快捷键也不打开查找条，更多菜单同样只有打开文件。
    harness.app.open_path(wide);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert_eq!(harness.app.viewer_state(), "image");
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(!harness.app.find_open(), "image viewer has no find bar");
    harness.click(Role::Button, common::label("menu-more"));
    harness.settle();
    harness.get(Role::MenuItem, common::label("menu-open-file"));
    assert!(
        harness
            .find(Role::MenuItem, common::label("menu-save"))
            .is_none()
    );
    harness.key(Key::Escape);
    harness.settle();

    // 切回 Markdown 后全部恢复（布局快捷键、更多菜单、锁按钮、查找）。
    harness.app.open_path(doc);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert_eq!(harness.app.viewer_state(), "none");
    assert!(!harness.app.read_only_viewer());
    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    assert_eq!(harness.app.layout(), "source");
    harness.click(Role::Button, common::label("menu-more"));
    harness.settle();
    harness.get(Role::MenuItem, common::label("menu-save"));
    harness.get(Role::MenuItem, common::label("menu-layout-source"));
    harness.get(Role::Label, common::label("menu-page-width"));
    harness.key(Key::Escape);
    harness.settle();
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(harness.app.find_open(), "source find works again");
}
