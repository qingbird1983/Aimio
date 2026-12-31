//! Phase-13 M1c Harness 行为测试：选区浮动工具栏、斜杠命令菜单、右键菜单与代码语言条。

use aimio_i18n::tr;
use aimio_markdown::document::InlineObject;
use aimio_markdown::scene::HitPayload;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::{editor_rect, open_document, open_document_with, paragraph_screen_point, unlock};
use crate::app::App;

fn shift_key(harness: &mut Harness<App>, key: Key) {
    harness.shortcut(Shortcut::new(key).shift());
    harness.settle();
}

fn click_block(harness: &mut Harness<App>, needle: &str) {
    let (x, y) = paragraph_screen_point(harness, needle);
    harness.click_at((x, y));
    harness.settle();
}

fn select_line(harness: &mut Harness<App>, needle: &str) {
    click_block(harness, needle);
    harness.key(Key::Home);
    harness.settle();
    shift_key(harness, Key::End);
}

/// 含关键字段落首行顶的窗口 y 与行高（取自基座 `LaidDoc`）。
fn line_top_window(harness: &Harness<App>, needle: &str) -> (f32, f32) {
    let laid = harness.app.rich_editor.laid.as_ref().expect("base layout");
    let (bi, block) = laid
        .blocks
        .iter()
        .enumerate()
        .find(|(_, block)| block.text.contains(needle))
        .expect("block");
    let line = block.lines.first().expect("laid line");
    let rect = editor_rect(harness);
    (rect.y + laid.tops[bi] + line.top, line.line_h)
}

fn pixel(harness: &Harness<App>, x: f32, y: f32) -> u32 {
    let snapshot = harness.snapshot();
    let width = snapshot.width as usize;
    let height = snapshot.height as usize;
    let px = (x.max(0.0) as usize).min(width - 1);
    let py = (y.max(0.0) as usize).min(height - 1);
    snapshot.pixels[py * width + px] & 0x00ff_ffff
}

fn slash_after(harness: &mut Harness<App>, needle: &str, query: &str) {
    click_block(harness, needle);
    harness.key(Key::Home);
    harness.settle();
    harness.type_text("/");
    harness.settle();
    if !query.is_empty() {
        harness.type_text(query);
        harness.settle();
    }
}

/// 行内公式命中中心的窗口坐标（基座 `Scene.hits`）。
fn math_hit_center(harness: &Harness<App>) -> (f32, f32) {
    let editor = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich editor");
    let hit = harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| {
            let HitPayload::InlineObject { pos } = &hit.payload else {
                return None;
            };
            let object = editor
                .doc
                .text_at(pos)?
                .runs
                .iter()
                .find(|run| run.range.start == pos.offset)?
                .marks
                .inline
                .clone()?;
            matches!(object, InlineObject::Math(_)).then_some(hit.rect)
        })
        .expect("math scene hit");
    let rect = editor_rect(harness);
    (
        rect.x + hit.x + hit.width * 0.5,
        rect.y + hit.y + hit.height * 0.5,
    )
}

#[test]
fn floating_toolbar_position_flip_active_escape_and_convert() {
    // 首行选区：上方不足 → 翻到选区下方；按钮在正文列内、28px 方形、点击不丢焦点。
    let (mut harness, root) = open_document("m1c-toolbar-top", "Alpha beta\n\nTail\n");
    unlock(&mut harness);
    select_line(&mut harness, "Alpha");
    for key in [
        "settings-editor-selection-bold",
        "settings-editor-selection-italic",
        "settings-editor-selection-strike",
        "settings-editor-selection-highlight",
        "settings-editor-selection-code",
        "settings-editor-selection-link",
    ] {
        let button = harness.get(Role::Button, tr(key));
        assert!(
            (button.rect().w - 28.0).abs() < 0.6 && (button.rect().h - 28.0).abs() < 0.6,
            "{key} is 28x28: {:?}",
            button.rect()
        );
    }
    let convert = harness.get(Role::Button, tr("richtext-menu-convert"));
    let bold = harness.get(Role::Button, tr("settings-editor-selection-bold"));
    let (line_top, line_h) = line_top_window(&harness, "Alpha");
    let editor = editor_rect(&harness);
    // 编辑态文档顶留 8z 焦点环余量后，首行上方可容纳工具栏；要求不遮挡选区。
    let toolbar = bold.rect();
    assert!(
        toolbar.y + toolbar.h <= line_top || toolbar.y >= line_top + line_h,
        "selection toolbar clears the line: toolbar={:?} line_top={} line_h={}",
        toolbar,
        line_top,
        line_h
    );
    assert!(bold.rect().x >= editor.x + harness.app.rich_editor.col_x - 0.5);
    assert!(
        convert.rect().x + convert.rect().w
            <= editor.x + harness.app.rich_editor.col_x + harness.app.rich_editor.col_w + 0.5
    );

    // 点击加粗：包装选区且保留选区与编辑焦点。
    let bold_center = bold.center();
    harness.click_at(bold_center);
    harness.settle();
    assert_eq!(harness.app.text.text(), "**Alpha beta**\n\nTail\n");
    assert!(harness.app.rich_editor.focused, "click keeps editor focus");
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .is_some_and(|editor| !editor.doc_selection().is_empty())
    );
    // 点击转换下拉并选择无序列表（命令层同一分发；回焦）。
    let convert = harness.get(Role::Button, tr("richtext-menu-convert"));
    harness.click_at(convert.center());
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-target-heading-1"));
    harness.get(Role::MenuItem, tr("richtext-target-blockquote"));
    harness.click(Role::MenuItem, tr("richtext-target-bullet-list"));
    harness.settle();
    assert_eq!(harness.app.text.text(), "- **Alpha beta**\n\nTail\n");
    assert!(harness.app.rich_editor.focused);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "**Alpha beta**\n\nTail\n");
    let _ = std::fs::remove_dir_all(&root);

    // 非首段选区：上方有空间时工具栏放在选区上方。
    let (mut harness, root) = open_document(
        "m1c-toolbar-above",
        "Intro paragraph\n\nBody alpha\n\nMore body\n\nTail\n",
    );
    unlock(&mut harness);
    select_line(&mut harness, "Body alpha");
    let bold = harness.get(Role::Button, tr("settings-editor-selection-bold"));
    let (line_top, _) = line_top_window(&harness, "Body alpha");
    assert!(
        bold.rect().y + bold.rect().h + 4.0 <= line_top + 0.5,
        "toolbar sits above selection: bottom={} line_top={line_top}",
        bold.rect().y + bold.rect().h
    );
    let _ = std::fs::remove_dir_all(&root);

    // 全选加粗文本 → 加粗按钮激活；再点取消加粗；Esc 收起且选区变化重现。
    let (mut harness, root) = open_document("m1c-toolbar-active", "**bold**\n");
    unlock(&mut harness);
    select_line(&mut harness, "bold");
    let bold = harness.get(Role::Button, tr("settings-editor-selection-bold"));
    let italic = harness.get(Role::Button, tr("settings-editor-selection-italic"));
    let active_px = pixel(&harness, bold.rect().x + 1.5, bold.rect().y + 1.5);
    let inactive_px = pixel(&harness, italic.rect().x + 1.5, italic.rect().y + 1.5);
    assert_ne!(active_px, inactive_px, "active bold button lit");
    harness.click(Role::Button, tr("settings-editor-selection-bold"));
    harness.settle();
    assert_eq!(harness.app.text.text(), "bold\n");
    let away = (editor_rect(&harness).x + 3.0, editor_rect(&harness).y + 3.0);
    harness.move_to(away);
    harness.settle();
    let italic = harness.get(Role::Button, tr("settings-editor-selection-italic"));
    let bold = harness.get(Role::Button, tr("settings-editor-selection-bold"));
    let toggled_px = pixel(&harness, bold.rect().x + 1.5, bold.rect().y + 1.5);
    let plain_px = pixel(&harness, italic.rect().x + 1.5, italic.rect().y + 1.5);
    assert_eq!(toggled_px, plain_px, "bold no longer active");
    harness.click(Role::Button, tr("settings-editor-selection-bold"));
    harness.settle();
    assert_eq!(harness.app.text.text(), "**bold**\n");
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        harness
            .find(Role::Button, tr("settings-editor-selection-bold"))
            .is_none()
    );
    assert!(harness.app.rich_editor.focused);
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .is_some_and(|editor| !editor.doc_selection().is_empty())
    );
    shift_key(&mut harness, Key::Left);
    assert!(
        harness
            .find(Role::Button, tr("settings-editor-selection-bold"))
            .is_some()
    );
    let _ = std::fs::remove_dir_all(&root);

    // 源码框内选区不显示浮动工具栏。
    let (mut harness, root) = open_document("m1c-toolbar-source", "<div>x = 1</div>\n");
    unlock(&mut harness);
    super::reveal_source_containing(&mut harness, "x = 1");
    select_line(&mut harness, "x = 1");
    assert!(
        harness
            .find(Role::Button, tr("settings-editor-selection-bold"))
            .is_none(),
        "source box keeps keyboard/native UI"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn slash_menu_trigger_filter_cleanup_and_scroll() {
    // 打开与过滤：`/hea` 匹配 6 个标题，清至空后 `bg` 只匹配表格。
    let (mut harness, root) = open_document("m1c-slash-filter", "hello\n\nTail\n");
    unlock(&mut harness);
    slash_after(&mut harness, "hello", "");
    assert!(harness.app.rich_editor.slash.is_some());
    let menu = harness.app.rich_editor.slash.as_ref().unwrap();
    assert_eq!(menu.query, "");
    assert_eq!(menu.trigger_offset, 0);
    assert_eq!(harness.app.text.text(), "/hello\n\nTail\n");
    harness.get(Role::MenuItem, tr("richtext-target-paragraph"));
    harness.type_text("hea");
    harness.settle();
    assert_eq!(harness.app.rich_editor.slash.as_ref().unwrap().query, "hea");
    assert_eq!(
        harness.all(Role::MenuItem).len(),
        6,
        "hea matches headings only"
    );
    for _ in 0..3 {
        harness.key(Key::Backspace);
        harness.settle();
    }
    harness.type_text("bg");
    harness.settle();
    assert_eq!(harness.all(Role::MenuItem).len(), 1);
    harness.get(Role::MenuItem, tr("richtext-insert-table"));
    harness.key(Key::Backspace);
    harness.settle();
    harness.key(Key::Backspace);
    harness.settle();
    harness.type_text("hea");
    harness.settle();
    assert_eq!(harness.all(Role::MenuItem).len(), 6);
    harness.key(Key::Down);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.text.text(), "## hello\n\nTail\n");
    assert!(harness.app.rich_editor.slash.is_none());
    assert!(harness.app.rich_editor.focused);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "/heahello\n\nTail\n");
    let _ = std::fs::remove_dir_all(&root);

    // 点击候选项确认（quote）：转引用并清理查询文本。
    let (mut harness, root) = open_document("m1c-slash-click", "alpha\n\nTail\n");
    unlock(&mut harness);
    slash_after(&mut harness, "alpha", "quote");
    assert_eq!(harness.all(Role::MenuItem).len(), 1);
    harness.click(Role::MenuItem, tr("richtext-target-blockquote"));
    harness.settle();
    assert!(
        harness.app.text.text().starts_with("> alpha\n"),
        "editor={:?}",
        harness.app.text.text()
    );
    assert!(harness.app.rich_editor.focused);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "/quotealpha\n\nTail\n");
    let _ = std::fs::remove_dir_all(&root);

    // 空白关闭保留文本；Esc 关闭保留文本且不失焦；非空白前 `/` 不触发。
    let (mut harness, root) = open_document("m1c-slash-space", "alpha\n\nTail\n");
    unlock(&mut harness);
    slash_after(&mut harness, "alpha", "");
    harness.type_text(" ");
    harness.settle();
    assert!(harness.app.rich_editor.slash.is_none());
    assert_eq!(harness.app.text.text(), "/ alpha\n\nTail\n");
    assert!(harness.app.rich_editor.focused);
    harness.key(Key::Backspace);
    harness.settle();
    harness.key(Key::Backspace);
    harness.settle();
    harness.type_text("/");
    harness.settle();
    assert!(harness.app.rich_editor.slash.is_some());
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.slash.is_none());
    assert_eq!(harness.app.text.text(), "/alpha\n\nTail\n");
    assert!(harness.app.rich_editor.focused);
    harness.type_text("a/");
    harness.settle();
    assert!(harness.app.rich_editor.slash.is_none());
    let _ = std::fs::remove_dir_all(&root);

    // 菜单超出视口 60% 滚动：初始只显示部分项；↓ 16 次滚到最后一项「图片」。
    let (mut harness, root) = open_document("m1c-slash-scroll", "alpha\n\nTail\n");
    unlock(&mut harness);
    slash_after(&mut harness, "alpha", "");
    let visible = harness.all(Role::MenuItem).len();
    assert!(visible < 17, "menu clips to 60% viewport: {visible}");
    harness.get(Role::MenuItem, tr("richtext-target-paragraph"));
    for _ in 0..16 {
        harness.key(Key::Down);
        harness.settle();
    }
    harness.get(Role::MenuItem, tr("richtext-insert-image"));
    assert!(
        harness
            .find(Role::MenuItem, tr("richtext-target-paragraph"))
            .is_none(),
        "selected row kept visible by scrolling"
    );
    harness.key(Key::Escape);
    harness.settle();
    let _ = std::fs::remove_dir_all(&root);

    // 上下文门控：代码块/表格内不触发；顶层标题允许（列表/引用容器内自 Phase-20 M2 起允许）。
    for (tag, markdown, needle) in [
        ("m1c-slash-code", "```\ncode\n```\n", "code"),
        ("m1c-slash-table", "| A |\n| --- |\n| x |\n", "x"),
    ] {
        let (mut harness, root) = open_document(tag, markdown);
        unlock(&mut harness);
        slash_after(&mut harness, needle, "");
        assert!(
            harness.app.rich_editor.slash.is_none(),
            "{tag} must not trigger slash menu"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    let (mut harness, root) = open_document("m1c-slash-heading", "## title\n");
    unlock(&mut harness);
    slash_after(&mut harness, "title", "");
    assert!(
        harness.app.rich_editor.slash.is_some(),
        "top-level heading allows slash menu"
    );
    harness.key(Key::Escape);
    harness.settle();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn context_menu_commands_code_language_and_inline_object_edit() {
    let (mut harness, root) = open_document("m1c-menu", "Hello\n\nTail\n");
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "Hello");
    harness.secondary_click_at((x, y));
    harness.settle();
    for key in [
        "richtext-menu-convert",
        "richtext-menu-insert",
        "richtext-menu-paste-plain",
        "menu-undo",
        "settings-editor-selection-bold",
    ] {
        harness.get(Role::MenuItem, tr(key));
    }
    harness.click(Role::MenuItem, tr("richtext-menu-convert"));
    harness.settle();
    for key in [
        "richtext-target-paragraph",
        "richtext-target-heading-1",
        "richtext-target-heading-6",
        "richtext-target-bullet-list",
        "richtext-target-ordered-list",
        "richtext-target-task-list",
        "richtext-target-blockquote",
        "richtext-target-code-block",
    ] {
        harness.get(Role::MenuItem, tr(key));
    }
    harness.click(Role::MenuItem, tr("richtext-target-heading-2"));
    harness.settle();
    assert_eq!(harness.app.text.text(), "## Hello\n\nTail\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "Hello\n\nTail\n");

    // 插入分组展开并插入表格；一步撤销。
    let (x, y) = paragraph_screen_point(&harness, "Hello");
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-menu-insert"));
    harness.settle();
    for key in [
        "richtext-insert-table",
        "richtext-insert-code-block",
        "richtext-insert-math-block",
        "richtext-insert-callout",
        "richtext-insert-thematic-break",
        "richtext-insert-image",
    ] {
        harness.get(Role::MenuItem, tr(key));
    }
    harness.click(Role::MenuItem, tr("richtext-insert-table"));
    harness.settle();
    assert!(
        harness
            .app
            .text
            .text()
            .contains("|  |  |  |\n| --- | --- | --- |\n|  |  |  |"),
        "editor={:?}",
        harness.app.text.text()
    );
    assert!(harness.app.text.text().contains("Tail"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "Hello\n\nTail\n");
    let _ = std::fs::remove_dir_all(&root);

    // 光标在链接内：右键菜单出现编辑链接/移除链接，移除后恢复纯文本。
    let (mut harness, root) = open_document("m1c-menu-link", "[link](https://e.test)\n");
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "link");
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-link-edit-action"));
    harness.get(Role::MenuItem, tr("richtext-link-remove-action"));
    harness.click(Role::MenuItem, tr("richtext-link-remove-action"));
    harness.settle();
    assert_eq!(harness.app.text.text(), "link\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    let (x, y) = paragraph_screen_point(&harness, "link");
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-link-edit-action"));
    harness.settle();
    assert!(harness.app.rich_editor.link_edit.is_some());
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.link_edit.is_none());
    let _ = std::fs::remove_dir_all(&root);

    // 只读代码块右键：显示代码语言/复制；语言条应用一步撤销。
    let (mut harness, root) = open_document("m1c-menu-code", "```rs\nfn main() {}\n```\n");
    unlock(&mut harness);
    let (x, y) = {
        let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
        let (bi, block) = laid
            .blocks
            .iter()
            .enumerate()
            .find(|(_, block)| block.text.contains("fn main"))
            .expect("code block");
        let line = block.lines.first().expect("code line");
        let rect = editor_rect(&harness);
        (
            rect.x + line.left + 12.0,
            rect.y + laid.tops[bi] + line.top + line.line_h * 0.5,
        )
    };
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-code-language-action"));
    harness.get(Role::MenuItem, tr("richtext-code-copy-action"));
    harness.click(Role::MenuItem, tr("richtext-code-language-action"));
    harness.settle();
    assert!(harness.app.rich_editor.lang_edit.is_some());
    assert_eq!(harness.all(Role::TextInput).len(), 1);
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("toml");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.text.text().starts_with("```toml\n"),
        "editor={:?}",
        harness.app.text.text()
    );
    assert!(harness.app.rich_editor.lang_edit.is_none());
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(harness.app.text.text().starts_with("```rs\n"));
    let _ = std::fs::remove_dir_all(&root);

    // 行内公式右键：编辑公式项打开 M1b 浮层。
    let (mut harness, root) = open_document("m1c-menu-math", "Use $x^2$ here\n");
    unlock(&mut harness);
    let (mx, my) = math_hit_center(&harness);
    harness.secondary_click_at((mx, my));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-inline-math-edit"));
    harness.settle();
    assert!(harness.app.rich_editor.math_edit.is_some());
    harness.key(Key::Escape);
    harness.settle();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn selection_toolbar_enter_and_exit_use_panel_motion() {
    // 开启动效：工具栏本体按 motion::fold 淡入淡出；淡出中快照保留但不响应点击。
    let (mut harness, root) = open_document_with("m1c-toolbar-motion", "Alpha beta\n", true);
    unlock(&mut harness);
    click_block(&mut harness, "Alpha");
    harness.key(Key::Home);
    harness.settle();
    harness.shortcut(Shortcut::new(Key::End).shift());
    harness.advance(std::time::Duration::from_millis(16));
    assert!(
        harness.app.rich_editor.toolbar.bar.is_some(),
        "entering toolbar keeps snapshot"
    );
    let entering = harness.get(Role::Button, tr("settings-editor-selection-bold"));
    harness.settle();
    let settled = harness.get(Role::Button, tr("settings-editor-selection-bold"));
    assert!(
        entering.rect().y - settled.rect().y <= 4.5 && settled.rect().y - entering.rect().y <= 0.6,
        "sliding toolbar settles within the 4px rise"
    );

    harness.key(Key::Escape);
    harness.advance(std::time::Duration::from_millis(16));
    assert!(
        harness.app.rich_editor.toolbar.dismissed,
        "Esc dismisses toolbar"
    );
    assert!(
        harness.app.rich_editor.toolbar.bar.is_some(),
        "fading toolbar keeps snapshot"
    );
    let fading = harness.get(Role::Button, tr("settings-editor-selection-bold"));
    harness.click_at(fading.center());
    assert_eq!(
        harness.app.text.text(),
        "Alpha beta\n",
        "fading toolbar ignores clicks"
    );
    harness.settle();
    assert!(
        harness.app.rich_editor.toolbar.bar.is_none(),
        "snapshot dropped after fade"
    );
    let _ = std::fs::remove_dir_all(&root);
}
