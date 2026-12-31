//! 编辑页基础行为测试（Phase-12 M4d）：锁/解锁、基础文本输入/撤销/IME/复制剪切/保存、
//! 外部修改重导入、显示统一基座（只读属性块不改写、图片不隐藏成源码、公式源码框保留）。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role, Setup};

use crate::app::{App, Layout};

pub(super) fn open_document(tag: &str, markdown: &str) -> (Harness<App>, PathBuf) {
    open_document_with(tag, markdown, false)
}

pub(super) fn open_document_with(
    tag: &str,
    markdown: &str,
    motion: bool,
) -> (Harness<App>, PathBuf) {
    let root =
        std::env::temp_dir().join(format!("aimio-markdown-doc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("doc.md");
    std::fs::write(&path, markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().motion(motion).size(1300, 820),
        crate::boot::offscreen("preview", Some(path), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.config_file = None;
    harness.ctx.set_keymap(crate::default_keymap());
    let deadline = Instant::now() + Duration::from_secs(15);
    while !harness.app.units_ready {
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

/// 展开包含指定源码文本的媒体块源码卡（Phase-22 默认折叠）。
pub(super) fn reveal_source_containing(harness: &mut Harness<App>, needle: &str) {
    let ids: Vec<_> = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich editor")
        .doc
        .blocks
        .iter()
        .filter(|block| match &block.kind {
            aimio_markdown::document::BlockKind::MathBlock { tex } => tex.contains(needle),
            aimio_markdown::document::BlockKind::Image { source } => source.contains(needle),
            aimio_markdown::document::BlockKind::CodeBlock { .. } => {
                block.text.text.contains(needle)
            }
            aimio_markdown::document::BlockKind::HtmlBlock { raw } => raw.contains(needle),
            _ => false,
        })
        .map(|block| block.id)
        .collect();
    assert!(!ids.is_empty(), "media source containing {needle:?}");
    for id in ids {
        harness.app.rich_editor.source_open = Some(id);
        harness.app.rich_editor.source_media.insert(id, None);
        harness.app.display.expand(id);
    }
    harness.settle();
}

/// 含关键字段落的内容坐标点击点（canvas 局部坐标，取自基座 `LaidDoc` 行几何）。
pub(super) fn paragraph_point(harness: &Harness<App>, needle: &str) -> (f32, f32) {
    let laid = harness.app.rich_editor.laid.as_ref().expect("base layout");
    let (bi, block) = laid
        .blocks
        .iter()
        .enumerate()
        .find(|(_, block)| block.text.contains(needle))
        .expect("paragraph block");
    let offset = block.text.find(needle).unwrap_or(0);
    let line = block
        .lines
        .iter()
        .find(|line| offset >= line.range.start && offset < line.range.end)
        .or_else(|| block.lines.iter().find(|line| offset <= line.range.end))
        .or_else(|| block.lines.first())
        .expect("laid line");
    let y = laid.tops[bi] + line.top + line.line_h * 0.5;
    let x = line.left + 6.0;
    (x, y)
}

/// 含关键字段落的窗口坐标点击点（canvas 矩形 + 内容坐标）。
pub(super) fn paragraph_screen_point(harness: &Harness<App>, needle: &str) -> (f32, f32) {
    let rect = editor_rect(harness);
    let (x, y) = paragraph_point(harness, needle);
    (rect.x + x, rect.y + y)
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

    harness.app.running = true;
    harness.click(Role::Button, locked);
    harness.settle();
    assert!(harness.app.page_locked, "running translation blocks unlock");
    assert!(!harness.app.is_editing_page());
    harness.app.running = false;

    harness.click(Role::Button, locked);
    harness.settle();
    assert!(!harness.app.page_locked && harness.app.is_editing_page());
    assert!(
        harness
            .find(Role::MultilineTextInput, editor_label)
            .is_some()
    );
    assert!(harness.find(Role::Button, editing).is_some());

    let rect = editor_rect(&harness);
    assert!(
        (harness.app.rich_editor.col_w - rect.w).abs() < 0.5,
        "canvas matches content column width"
    );
    assert!(harness.app.rich_editor.col_x >= 0.0);
    assert!(harness.app.rich_editor.laid.is_some());

    harness.shortcut(Shortcut::command('t'));
    harness.settle();
    assert!(!harness.app.translation_on && !harness.app.running);

    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    assert_eq!(harness.app.layout, Layout::Source);
    assert!(harness.app.page_locked);
    // Q-236：源码页不再显示锁（切回预览走「更多」布局入口）；直接落布局继续锁断言。
    assert!(harness.find(Role::Button, locked).is_none());
    harness.app.set_layout(Layout::Preview);
    harness.settle();
    assert!(harness.app.page_locked && !harness.app.is_editing_page());
    assert!(harness.find(Role::Button, locked).is_some());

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
    let (x, y) = paragraph_screen_point(&harness, "Alpha");
    harness.click_at((x, y));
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
    let (x, y) = paragraph_screen_point(&harness, "Hello");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();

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
    let (x, y) = paragraph_screen_point(&harness, "Hello");
    harness.click_at((x + 20.0, y));
    harness.click_at((x + 20.0, y));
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
    let (x, y) = paragraph_screen_point(&harness, "Body");
    harness.click_at((x, y));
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

    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    harness
        .app
        .replace_source_external("# T\n\nChanged externally.\n");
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

    harness.app.clear_document();
    harness.settle();
    assert!(harness.app.page_locked);
    assert!(harness.app.rich_editor.editor.is_none());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn base_blocks_render_in_editing_page_and_code_blocks_edit() {
    let markdown = "# Title\n\nPara **bold** and `code`.\n\n- item one\n- [x] task\n\n> quote\n\n> [!NOTE]\n> 说明正文\n\n```rust\nfn main() {}\n```\n\n---\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
    let (mut harness, root) = open_document("blocks", markdown);
    assert_eq!(harness.app.editor, markdown);
    unlock(&mut harness);
    let laid = harness
        .app
        .rich_editor
        .laid
        .as_ref()
        .expect("base layout")
        .clone();
    use aimio_markdown::typeset::Item;
    let all_items: Vec<&Item> = laid
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .collect();
    assert!(
        all_items
            .iter()
            .any(|item| matches!(item, Item::FillCorners { .. })),
        "code card header rendered by base"
    );
    assert!(
        all_items
            .iter()
            .any(|item| matches!(item, Item::Border { .. })),
        "callout/table border rendered by base"
    );
    assert!(
        all_items
            .iter()
            .any(|item| matches!(item, Item::Checkbox { .. })),
        "task checkbox rendered by base"
    );
    assert!(
        laid.blocks
            .iter()
            .any(|block| block.text.contains("fn main"))
    );
    assert!(
        laid.blocks
            .iter()
            .any(|block| block.text.contains("说明正文"))
    );
    assert!(
        laid.blocks
            .iter()
            .any(|block| block.text.contains("item one"))
    );
    assert!(laid.blocks.iter().any(|block| block.text.contains("quote")));

    // 基础文本仍可编辑，且不破坏其它块原字节。
    let (x, y) = paragraph_screen_point(&harness, "Para");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(harness.app.editor.contains("Para **bold** and `code`.!"));
    assert!(
        harness
            .app
            .editor
            .contains("\n\n```rust\nfn main() {}\n```\n\n---\n\n| A | B |")
    );

    // M2a：代码块可点击进入编辑（基座行映射），输入经模型事务并可撤销。
    let laid = harness
        .app
        .rich_editor
        .laid
        .as_ref()
        .expect("base layout")
        .clone();
    let (bi, code_block) = laid
        .blocks
        .iter()
        .enumerate()
        .find(|(_, block)| block.text.contains("fn main"))
        .expect("code block");
    let line = code_block.lines.first().expect("code line");
    let code_y = laid.tops[bi] + line.top + line.line_h * 0.5;
    let code_x = line.left + 8.0;
    let rect = editor_rect(&harness);
    harness.click_at((rect.x + code_x, rect.y + code_y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("@");
    harness.settle();
    assert!(
        harness.app.editor.contains("```rust\nfn main() {}@\n```"),
        "code block accepts edits: {:?}",
        harness.app.editor
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(
        harness.app.editor.contains("```rust\nfn main() {}\n```"),
        "code edit undoes cleanly: {:?}",
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn image_renders_like_preview_and_formula_edits_in_popup() {
    let markdown = "![Alt text](pic.png)\n\n$$\nE = mc^2\n$$\n";
    let (mut harness, root) = open_document("image-formula", markdown);
    unlock(&mut harness);
    let laid = harness
        .app
        .rich_editor
        .laid
        .as_ref()
        .expect("base layout")
        .clone();
    use aimio_markdown::typeset::Item;
    // 图片走基座预览渲染（占位 + alt 无障碍名），不隐藏成源码框。
    let image_block = laid
        .blocks
        .iter()
        .find(|block| {
            block
                .items
                .iter()
                .any(|item| matches!(item, Item::A11yImage { .. }))
        })
        .expect("image block");
    assert!(
        !image_block
            .items
            .iter()
            .any(|item| matches!(item, Item::Border { .. })),
        "image must not be wrapped in a source box"
    );
    assert!(
        image_block
            .items
            .iter()
            .any(|item| matches!(item, Item::A11yImage { label, .. } if label == "Alt text")),
        "image keeps preview accessibility/caption semantics"
    );

    // 块公式点击打开与行内公式同一浮层，提交后写回 tex。
    let laid = harness.app.rich_editor.laid.clone().expect("base layout");
    let (bi, math) = laid
        .blocks
        .iter()
        .enumerate()
        .find_map(|(bi, block)| {
            block.items.iter().find_map(|item| match item {
                Item::Math { rect, .. } => Some((bi, *rect)),
                _ => None,
            })
        })
        .expect("math block");
    let rect = editor_rect(&harness);
    harness.click_at((
        rect.x + math.x + math.width * 0.5,
        rect.y + laid.tops[bi] + math.y + math.height * 0.5,
    ));
    harness.settle();
    assert!(
        harness.app.rich_editor.math_edit.is_some(),
        "clicking block math opens formula popup"
    );
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("a^2+b^2");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.editor.contains("$$\na^2+b^2\n$$"),
        "block formula popup writes back tex: {:?}",
        harness.app.editor
    );
    assert!(harness.app.rich_editor.math_edit.is_none());
    let _ = std::fs::remove_dir_all(&root);
}

#[path = "tests_m1b.rs"]
mod m1b;

#[path = "tests_m1c.rs"]
mod m1c;

#[path = "tests_m2a.rs"]
mod m2a;

#[path = "tests_m2b.rs"]
mod m2b;

#[path = "tests_m3.rs"]
mod m3;

#[path = "tests_m1a.rs"]
mod m1a;
#[path = "tests_regressions.rs"]
mod regressions;

#[path = "tests_phase20_m1.rs"]
mod phase20_m1;
#[path = "tests_editing_session.rs"]
mod tests_editing_session;
#[path = "tests_trailing_space.rs"]
mod tests_trailing_space;

#[path = "tests_phase20_m2.rs"]
mod phase20_m2;

#[path = "tests_phase20_m3.rs"]
mod phase20_m3;

#[path = "tests_phase20_m4.rs"]
mod phase20_m4;

#[path = "tests_phase22.rs"]
mod phase22;

#[path = "tests_phase22_html.rs"]
mod phase22_html;
#[path = "tests_phase22_html_edit.rs"]
mod phase22_html_edit;

#[path = "tests_audit36.rs"]
mod audit36;
#[path = "tests_phase22_links.rs"]
mod phase22_links;
#[path = "tests_phase29.rs"]
mod phase29;
#[path = "tests_q201.rs"]
mod q201;

#[path = "tests_q201_find.rs"]
mod q201_find;
