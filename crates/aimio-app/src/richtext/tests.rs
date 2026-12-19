//! Phase-10 W2 Harness 行为测试：锁/两态、翻译门控、编辑输入/删除/撤销/IME/剪贴板/保存、
//! 外部修改重导入与基础块渲染（数据/几何断言）。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role, Setup};

use super::display::{DisplayKind, Marker};
use crate::app::{App, Layout};

pub(super) fn open_document(tag: &str, markdown: &str) -> (Harness<App>, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-richtext-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("doc.md");
    std::fs::write(&path, markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1300, 820),
        crate::boot::offscreen("preview", Some(path), Some(root.clone()), false),
    );
    harness.app.config_file = None;
    harness.ctx.set_keymap(crate::default_keymap());
    let deadline = Instant::now() + Duration::from_secs(15);
    while harness.app.source_doc.is_none() {
        assert!(Instant::now() < deadline, "document parse timeout");
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
    (harness, root)
}

pub(super) fn unlock(harness: &mut Harness<App>) {
    let locked = tr("richtext-lock-locked");
    harness.click(Role::Button, locked);
    harness.settle();
    assert!(!harness.app.page_locked, "lock button unlocks editing");
    assert!(harness.app.is_editing_page());
}

pub(super) fn editor_rect(harness: &Harness<App>) -> cpui::Rect {
    let label = tr("richtext-editor-label");
    harness
        .find(Role::MultilineTextInput, label)
        .expect("rich editor canvas")
        .rect()
}

/// 含关键字段落的内容坐标点击点（canvas 局部坐标）。
pub(super) fn paragraph_point(harness: &Harness<App>, needle: &str) -> (f32, f32) {
    let state = &harness.app.rich_editor;
    let index = state
        .blocks
        .iter()
        .position(|block| block.text.contains(needle))
        .expect("paragraph block");
    let block = &state.blocks[index];
    let layout = &state.cache.get(&block.key).expect("layout").layout;
    let y = state.ys[index] + layout.top_pad + layout.line_h * 0.5;
    let x = state.col_x + layout.text_x + 18.0;
    (x, y)
}

#[test]
fn lock_button_switches_modes_and_gates_translation() {
    let (mut harness, root) = open_document("modes", "# Title\n\nAlpha body.\n");
    assert!(harness.app.page_locked, "preview opens locked for reading");
    assert!(!harness.app.is_editing_page());
    let editor_label = tr("richtext-editor-label");
    assert!(
        harness
            .find(Role::MultilineTextInput, editor_label)
            .is_none(),
        "locked reading page has no rich editor canvas"
    );
    let locked = tr("richtext-lock-locked");
    let editing = tr("richtext-lock-editing");
    assert!(harness.find(Role::Button, locked).is_some());

    // 翻译进行中禁止解锁并提示（toast 入口消费 message，这里核对保持锁住且未进入编辑）。
    harness.app.running = true;
    harness.click(Role::Button, locked);
    harness.settle();
    assert!(harness.app.page_locked, "running translation blocks unlock");
    assert!(!harness.app.is_editing_page());
    harness.app.running = false;

    // 解锁：编辑页 canvas 出现，锁按钮 tooltip 切到「编辑中」。
    harness.click(Role::Button, locked);
    harness.settle();
    assert!(!harness.app.page_locked && harness.app.is_editing_page());
    assert!(
        harness
            .find(Role::MultilineTextInput, editor_label)
            .is_some()
    );
    assert!(harness.find(Role::Button, editing).is_some());

    // 布局数值断言：编辑页正文列与阅读几何同一口径（列宽/居中边距）。
    let rect = editor_rect(&harness);
    let geo = crate::workspace::reading_geometry::geometry(
        rect.w,
        harness.app.config.body_width,
        true,
        &harness.app.typography(),
    );
    assert!((harness.app.rich_editor.col_w - geo.column).abs() < 0.5);
    assert!((harness.app.rich_editor.col_x - geo.side_space()).abs() < 0.5);

    // 解锁编辑页禁用翻译：快捷键 no-op（行为面）；提示经 toast 入口消费。
    harness.shortcut(Shortcut::command('t'));
    harness.settle();
    assert!(!harness.app.translation_on && !harness.app.running);

    // 源码布局：锁按钮显示 Unlock，点击回预览并锁住。
    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    assert_eq!(harness.app.layout, Layout::Source);
    assert!(harness.app.page_locked);
    assert!(harness.find(Role::Button, locked).is_some());
    harness.click(Role::Button, locked);
    harness.settle();
    assert_eq!(harness.app.layout, Layout::Preview);
    assert!(harness.app.page_locked && !harness.app.is_editing_page());

    // 解锁后点锁按钮切回阅读页。
    harness.click(Role::Button, locked);
    harness.settle();
    assert!(harness.app.is_editing_page());
    harness.click(Role::Button, editing);
    harness.settle();
    assert_eq!(harness.app.layout, Layout::Preview);
    assert!(harness.app.page_locked);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn editing_types_undoes_redoes_and_saves_with_untouched_blocks() {
    let markdown = "# Title\n\nAlpha **bold** omega.\n\nTail paragraph.\n";
    let (mut harness, root) = open_document("edit", markdown);
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "Alpha");
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("Z");
    harness.settle();
    assert!(
        harness.app.editor.contains("omega.Z"),
        "editor={:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.starts_with("# Title\n\n"));
    assert!(harness.app.editor.ends_with("\n\nTail paragraph.\n"));
    assert!(harness.app.dirty);
    assert_eq!(harness.app.saved_text, markdown);

    // 连续打字合并为一步：再打一个字符后一次 undo 全部撤销。
    harness.type_text("Y");
    harness.settle();
    assert!(harness.app.editor.contains("omega.ZY"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(
        harness.app.editor.contains("omega.") && !harness.app.editor.contains("omega.ZY"),
        "undo typing step: {:?}",
        harness.app.editor
    );
    assert!(
        !harness.app.dirty,
        "undo back to saved content clears dirty"
    );

    harness.shortcut(Shortcut::command('z').shift());
    harness.settle();
    assert!(harness.app.editor.contains("omega.ZY"));
    assert!(harness.app.dirty);

    // 保存写回原文件、dirty 归零。
    harness.shortcut(Shortcut::command('s'));
    harness.settle();
    assert!(!harness.app.dirty);
    assert_eq!(
        std::fs::read_to_string(root.join("doc.md")).unwrap(),
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ime_commit_is_its_own_step_and_copy_cut_work() {
    let (mut harness, root) = open_document("ime", "# T\n\nHello world.\n");
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "Hello");
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();

    // IME 预编辑画在光标处（像素差分），提交为独立一步。
    let before = harness.snapshot().pixels.clone();
    harness.compose("zhong");
    let after = harness.snapshot().pixels.clone();
    assert_eq!(harness.app.rich_editor.last_preedit, "zhong");
    assert_ne!(before, after, "preedit must be painted");
    harness.type_text("中");
    harness.settle();
    assert!(harness.app.rich_editor.last_preedit.is_empty());
    assert!(harness.app.editor.contains("Hello world.中"));
    harness.type_text("x");
    harness.settle();
    assert!(harness.app.editor.contains("Hello world.中x"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(
        harness.app.editor.contains("Hello world.中") && !harness.app.editor.contains("中x"),
        "undo removes only the typing step: {:?}",
        harness.app.editor
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(harness.app.editor.contains("Hello world."));
    assert!(!harness.app.editor.contains("中"));
    harness.shortcut(Shortcut::command('z').shift());
    harness.settle();
    harness.shortcut(Shortcut::command('z').shift());
    harness.settle();
    assert!(harness.app.editor.contains("Hello world.中x"));

    // 双击选词 → 复制 → 剪切 → 撤销恢复。
    let rect = editor_rect(&harness);
    harness.click_at((rect.x + x + 20.0, rect.y + y));
    harness.click_at((rect.x + x + 20.0, rect.y + y));
    harness.settle();
    let copied = harness.shortcut(Shortcut::command('c'));
    let word = copied
        .clipboard
        .clone()
        .expect("copy puts the selected word on the clipboard");
    assert!(!word.is_empty());
    let cut = harness.shortcut(Shortcut::command('x'));
    assert_eq!(cut.clipboard.as_deref(), Some(word.as_str()));
    harness.settle();
    assert!(
        !harness.app.editor.contains(&word),
        "cut removes selection {word:?}: {:?}",
        harness.app.editor
    );
    assert!(harness.app.dirty);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(harness.app.editor.contains("Hello world.中x"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn external_edits_reimport_and_clear_history() {
    let (mut harness, root) = open_document("external", "# T\n\nBody.\n");
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "Body");
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("X");
    harness.settle();
    assert!(harness.app.editor.contains("Body.X"));
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .is_some_and(|editor| editor.history.undo_steps() > 0)
    );

    // 切到源码布局并外部改写投影（模拟源码编辑器/恢复原文）→ 回预览再解锁应重导入清历史。
    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    harness.app.editor = "# T\n\nChanged externally.\n".to_owned();
    harness.app.editor_external_change();
    assert!(harness.app.dirty);
    assert!(harness.app.rich_editor.editor.is_none());
    harness.shortcut(Shortcut::command('3'));
    harness.settle();
    assert_eq!(harness.app.layout, Layout::Preview);
    assert!(
        harness.app.page_locked,
        "returning from source locks reading"
    );
    unlock(&mut harness);
    let session = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("reimported session");
    assert_eq!(session.history.undo_steps(), 0);
    assert_eq!(session.export(), "# T\n\nChanged externally.\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "# T\n\nChanged externally.\n");

    // 清文档：回到锁住态并释放会话。
    harness.app.clear_document();
    harness.settle();
    assert!(harness.app.page_locked);
    assert!(harness.app.rich_editor.editor.is_none());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn base_blocks_render_in_editing_page() {
    let markdown = "# Title\n\nPara **bold** and `code`.\n\n- item one\n- [x] task\n\n> quote\n\n```rust\nfn main() {}\n```\n\n---\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
    let (mut harness, root) = open_document("blocks", markdown);
    // 未编辑导出保持原文逐字节一致。
    assert_eq!(harness.app.editor, markdown);
    unlock(&mut harness);
    let state = &harness.app.rich_editor;
    let kinds: Vec<DisplayKind> = state.blocks.iter().map(|block| block.kind).collect();
    assert!(kinds.contains(&DisplayKind::Heading(1)));
    assert!(kinds.contains(&DisplayKind::Paragraph));
    assert!(kinds.contains(&DisplayKind::Code));
    assert!(kinds.contains(&DisplayKind::ThematicBreak));
    assert!(
        kinds.contains(&DisplayKind::TableCell),
        "table cells render editable"
    );
    assert!(state.blocks.iter().any(|block| block.table.is_some()));
    let markers: Vec<&Marker> = state
        .blocks
        .iter()
        .filter_map(|block| block.marker.as_ref())
        .collect();
    assert!(
        markers
            .iter()
            .any(|marker| matches!(marker, Marker::Bullet { .. }))
    );
    assert!(
        markers
            .iter()
            .any(|marker| matches!(marker, Marker::Task { checked: true, .. }))
    );
    assert!(state.blocks.iter().any(
        |block| block.quote_depth > 0 && block.text.split_whitespace().next() == Some("quote")
    ));
    // 布局：高度为正、顶坐标单调、内容总高覆盖全部块。
    assert_eq!(state.ys.len(), state.blocks.len());
    assert!(state.ys.windows(2).all(|pair| pair[1] >= pair[0]));
    assert!(state.content_h > state.ys.last().copied().unwrap_or(0.0));
    // 编辑基础块不破坏其他块（标题/引用/代码/表格原字节保留）。
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "Para");
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    let text = &harness.app.editor;
    assert!(text.contains("Para **bold** and `code`.!"));
    assert!(text.starts_with("# Title\n\n"));
    assert!(text.contains("\n\n> quote\n\n```rust\nfn main() {}\n```\n\n---\n\n| A | B |"));
    let _ = std::fs::remove_dir_all(&root);
}
