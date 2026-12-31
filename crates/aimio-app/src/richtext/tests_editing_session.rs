//! Q-200 编辑会话闭环回归：新建文档自动落编辑态；编辑内容立即同步到阅读模型（不丢）；
//! 编辑↔阅读来回切换保留内存内容；保存才写盘。

use std::time::{Duration, Instant};

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::{open_document, paragraph_screen_point, unlock};
use crate::app::App;

fn doc_text(harness: &Harness<App>) -> String {
    harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich editor")
        .doc
        .blocks
        .iter()
        .map(|block| block.text.text.clone())
        .collect()
}

fn reading_text(harness: &Harness<App>) -> String {
    harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("read rig live editor")
        .doc
        .blocks
        .iter()
        .map(|block| block.text.text.clone())
        .collect()
}

#[test]
fn new_document_opens_in_editing_mode_and_types_immediately() {
    let (mut harness, root) = open_document("new-doc", "Alpha\n");
    unlock(&mut harness);
    let new_dir = root.join("workspace");
    std::fs::create_dir_all(&new_dir).unwrap();
    harness.app.create_document(new_dir.clone());
    harness.settle();
    assert!(!harness.app.page_locked, "new document opens unlocked");
    assert!(
        harness.app.is_editing_page(),
        "new document lands on the editing page"
    );
    let path = harness.app.document_path.clone().expect("draft path");
    assert!(
        path.starts_with(&new_dir),
        "draft path is in the chosen directory"
    );
    assert!(
        !path.exists(),
        "new draft is in memory only, no file on disk"
    );
    assert!(
        harness
            .find(Role::MultilineTextInput, tr("richtext-editor-label"))
            .is_some(),
        "editing canvas is rendered"
    );
    // 自动聚焦的编辑画布可直接键入，不先点锁按钮/画布。
    harness.type_text("新");
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "新",
        "typing works right after new"
    );
    assert!(harness.app.dirty);
    assert!(!path.exists(), "typing keeps draft in memory");
    // 显式保存才真正创建文件。
    harness.shortcut(Shortcut::command('s'));
    harness.settle();
    assert!(!harness.app.dirty);
    assert!(path.exists(), "save creates the new document file");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "新");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn edit_syncs_to_reading_immediately_and_save_writes_disk() {
    let (mut harness, root) = open_document("edit-read", "Alpha\n");
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "Alpha");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    for ch in "改".chars() {
        harness.type_text(&ch.to_string());
    }
    harness.settle();
    let path = harness.app.document_path.clone().expect("document path");
    assert_eq!(harness.app.text.text(), "Alpha改\n", "editor projection");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "Alpha\n",
        "disk unchanged before save"
    );
    assert!(harness.app.dirty);

    // 立即锁回阅读：不等防抖，阅读模型就是编辑后的内容。
    harness.click(Role::Button, tr("richtext-lock-editing"));
    harness.settle();
    assert!(harness.app.page_locked && !harness.app.is_editing_page());
    assert!(
        reading_text(&harness).contains("Alpha改"),
        "reading model shows edit immediately: {:?}",
        reading_text(&harness)
    );
    // 后台解析落地后仍是编辑后的内容（不会被旧内容覆盖）。
    let deadline = Instant::now() + Duration::from_secs(5);
    while (!harness.app.units_ready) && Instant::now() < deadline {
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
    assert!(harness.app.units_ready, "background parse landed");
    assert!(
        reading_text(&harness).contains("Alpha改"),
        "reading model keeps edit after parse: {:?}",
        reading_text(&harness)
    );

    // 回到编辑页：编辑内容仍在内存里，可继续接着写。
    harness.click(Role::Button, tr("richtext-lock-locked"));
    harness.settle();
    assert!(harness.app.is_editing_page());
    assert!(
        doc_text(&harness).contains("Alpha改"),
        "editing content survives roundtrip: {:?}",
        doc_text(&harness)
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "Alpha\n",
        "reading roundtrip must not write disk"
    );

    // 显式保存才写盘。
    harness.shortcut(Shortcut::command('s'));
    harness.settle();
    assert!(!harness.app.dirty, "save clears dirty");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "Alpha改\n",
        "save writes the edited content"
    );
    let _ = std::fs::remove_dir_all(&root);
}
