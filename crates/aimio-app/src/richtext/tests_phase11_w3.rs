//! Phase-11 W3 Harness 行为测试：选区浮动工具栏（显示/翻转/不丢焦点/激活态/转换下拉/Esc）、
//! 斜杠命令菜单（触发/过滤/键盘/点击/清理一步撤销/上下文门控/滚动）、宽表横向滚动（几何/
//! clamp/滚轮/拖动/命中/光标/裁剪）、方向键同列与跨格选区/越界、单元格 `<br>` 探针。

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::layout;
use super::tests::{editor_rect, open_document, paragraph_point, unlock};
use crate::app::App;

fn shift_key(harness: &mut Harness<App>, key: Key) {
    harness.shortcut(Shortcut::new(key).shift());
    harness.settle();
}

fn click_block(harness: &mut Harness<App>, needle: &str) {
    let rect = editor_rect(harness);
    let (x, y) = paragraph_point(harness, needle);
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
}

fn select_line(harness: &mut Harness<App>, needle: &str) {
    click_block(harness, needle);
    harness.key(Key::Home);
    harness.settle();
    shift_key(harness, Key::End);
}

fn line_top_window(harness: &Harness<App>, needle: &str) -> (f32, f32) {
    let state = &harness.app.rich_editor;
    let index = state
        .blocks
        .iter()
        .position(|block| block.text.contains(needle))
        .expect("block");
    let block = &state.blocks[index];
    let cached = state.cache.get(&block.key).expect("layout");
    let (_, line) = layout::line_for_offset(&cached.layout.lines, 0);
    let rect = editor_rect(harness);
    (
        rect.y + state.ys[index] + cached.layout.top_pad + line.top,
        cached.layout.line_h,
    )
}

fn pixel(harness: &Harness<App>, x: f32, y: f32) -> u32 {
    let snapshot = harness.snapshot();
    let width = snapshot.width as usize;
    let height = snapshot.height as usize;
    let px = (x.max(0.0) as usize).min(width - 1);
    let py = (y.max(0.0) as usize).min(height - 1);
    snapshot.pixels[py * width + px] & 0x00ff_ffff
}

#[test]
fn floating_toolbar_position_flip_actions_and_convert_dropdown() {
    // 首行选区：上方不足 → 翻到选区下方；按钮在正文列内、28px 方形、点击不丢焦点。
    let (mut harness, root) = open_document("w3-toolbar-top", "Alpha beta\n\nTail\n");
    unlock(&mut harness);
    select_line(&mut harness, "Alpha");
    let labels = [
        "settings-editor-selection-bold",
        "settings-editor-selection-italic",
        "settings-editor-selection-strike",
        "settings-editor-selection-highlight",
        "settings-editor-selection-code",
        "settings-editor-selection-link",
    ];
    for key in labels {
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
    assert!(
        bold.rect().y > line_top + line_h,
        "first-line selection flips toolbar below: toolbar y={} line_bottom={}",
        bold.rect().y,
        line_top + line_h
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
    assert_eq!(harness.app.editor, "**Alpha beta**\n\nTail\n");
    assert!(harness.app.rich_editor.focused, "click keeps editor focus");
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .is_some_and(|editor| !editor.selection.is_empty())
    );
    // 点击转换下拉并选择无序列表（命令层同一分发；回焦）。
    let convert = harness.get(Role::Button, tr("richtext-menu-convert"));
    harness.click_at(convert.center());
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-target-heading-1"));
    harness.get(Role::MenuItem, tr("richtext-target-blockquote"));
    harness.click(Role::MenuItem, tr("richtext-target-bullet-list"));
    harness.settle();
    assert_eq!(harness.app.editor, "- **Alpha beta**\n\nTail\n");
    assert!(harness.app.rich_editor.focused);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "**Alpha beta**\n\nTail\n");
    let _ = std::fs::remove_dir_all(&root);

    // 非首段选区：上方有空间时工具栏放在选区上方。
    let (mut harness, root) = open_document(
        "w3-toolbar-above",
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
}

#[test]
fn floating_toolbar_active_state_escape_and_source_hide() {
    // 全选加粗文本 → 加粗按钮激活（底色像素与未激活按钮不同）；再点取消加粗。
    let (mut harness, root) = open_document("w3-toolbar-active", "**bold**\n");
    unlock(&mut harness);
    select_line(&mut harness, "bold");
    let bold = harness.get(Role::Button, tr("settings-editor-selection-bold"));
    let italic = harness.get(Role::Button, tr("settings-editor-selection-italic"));
    let active_px = pixel(&harness, bold.rect().x + 1.5, bold.rect().y + 1.5);
    let inactive_px = pixel(&harness, italic.rect().x + 1.5, italic.rect().y + 1.5);
    assert_ne!(active_px, inactive_px, "active bold button lit");
    harness.click(Role::Button, tr("settings-editor-selection-bold"));
    harness.settle();
    assert_eq!(harness.app.editor, "bold\n");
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
    assert_eq!(harness.app.editor, "**bold**\n");

    // Esc 收起工具栏但保留选区与焦点；选区变化后重新出现。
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
            .is_some_and(|editor| !editor.selection.is_empty())
    );
    shift_key(&mut harness, Key::Left);
    assert!(
        harness
            .find(Role::Button, tr("settings-editor-selection-bold"))
            .is_some()
    );
    let _ = std::fs::remove_dir_all(&root);

    // 源码框内选区不显示浮动工具栏。
    let (mut harness, root) = open_document("w3-toolbar-source", "$$\nx = 1\n$$\n");
    unlock(&mut harness);
    select_line(&mut harness, "x = 1");
    assert!(
        harness
            .find(Role::Button, tr("settings-editor-selection-bold"))
            .is_none(),
        "source box keeps keyboard/native UI"
    );
    let _ = std::fs::remove_dir_all(&root);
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

#[test]
fn slash_menu_trigger_filter_cleanup_undo_and_mouse_confirm() {
    // 打开与过滤：`/hea` 匹配 6 个标题，清至空后 `bg` 只匹配表格。
    let (mut harness, root) = open_document("w3-slash-filter", "hello\n\nTail\n");
    unlock(&mut harness);
    slash_after(&mut harness, "hello", "");
    assert!(harness.app.rich_editor.slash.is_some());
    let menu = harness.app.rich_editor.slash.as_ref().unwrap();
    assert_eq!(menu.query, "");
    assert_eq!(menu.trigger_offset, 0);
    assert_eq!(harness.app.editor, "/hello\n\nTail\n");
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
    // 键盘 ↓ 选标题 2，Enter 清理 `/hea` 并转换（一步 Structure 撤销）。
    harness.key(Key::Down);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.editor, "## hello\n\nTail\n");
    assert!(harness.app.rich_editor.slash.is_none());
    assert!(harness.app.rich_editor.focused);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "/heahello\n\nTail\n");
    let _ = std::fs::remove_dir_all(&root);

    // 点击候选项确认（quote）：转引用并清理查询文本。
    let (mut harness, root) = open_document("w3-slash-click", "alpha\n\nTail\n");
    unlock(&mut harness);
    slash_after(&mut harness, "alpha", "quote");
    assert_eq!(harness.all(Role::MenuItem).len(), 1);
    harness.click(Role::MenuItem, tr("richtext-target-blockquote"));
    harness.settle();
    assert!(
        harness.app.editor.starts_with("> alpha\n"),
        "editor={:?}",
        harness.app.editor
    );
    assert!(harness.app.rich_editor.focused);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "/quotealpha\n\nTail\n");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn slash_menu_gate_whitespace_escape_scroll_and_contexts() {
    // 空白关闭保留文本；Esc 关闭保留文本且不失焦。
    let (mut harness, root) = open_document("w3-slash-space", "alpha\n\nTail\n");
    unlock(&mut harness);
    slash_after(&mut harness, "alpha", "");
    harness.type_text(" ");
    harness.settle();
    assert!(harness.app.rich_editor.slash.is_none());
    assert_eq!(harness.app.editor, "/ alpha\n\nTail\n");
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
    assert_eq!(harness.app.editor, "/alpha\n\nTail\n");
    assert!(harness.app.rich_editor.focused);
    // 非空白前 `/` 不触发（在 "alpha" 后连打 "a/"）。
    harness.type_text("a/");
    harness.settle();
    assert!(harness.app.rich_editor.slash.is_none());
    let _ = std::fs::remove_dir_all(&root);

    // 菜单超出视口 60% 滚动：初始只显示部分项；↓ 16 次滚到最后一项「图片」。
    let (mut harness, root) = open_document("w3-slash-scroll", "alpha\n\nTail\n");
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

    // 上下文门控：列表/引用/代码块/表格内不触发；顶层标题允许。
    for (tag, markdown, needle) in [
        ("w3-slash-list", "- item\n", "item"),
        ("w3-slash-quote", "> quote\n", "quote"),
        ("w3-slash-code", "```\ncode\n```\n", "code"),
        ("w3-slash-table", "| A |\n| --- |\n| x |\n", "x"),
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
    let (mut harness, root) = open_document("w3-slash-heading", "## title\n");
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
