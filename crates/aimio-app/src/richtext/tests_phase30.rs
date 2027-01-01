//! Phase-30 M4 编辑页交互：Ctrl+单击 WikiLink（打开新窗口/缺失提示）与 TOC 条目跳转。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aimio_markdown::document::BlockKind;
use aimio_markdown::typeset::Item;
use cpui_test::{Harness, Role, Setup};

use crate::app::App;

fn wait_until(harness: &mut Harness<App>, mut ready: impl FnMut(&Harness<App>) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ready(harness) {
        assert!(Instant::now() < deadline, "editor did not settle in time");
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
}

fn open_editing(tag: &str, markdown: &str, extra: &[(&str, &str)]) -> (PathBuf, Harness<App>) {
    let root =
        std::env::temp_dir().join(format!("aimio-richtext-p30-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let doc = root.join("doc.md");
    std::fs::write(&doc, markdown).unwrap();
    for (name, content) in extra {
        std::fs::write(root.join(name), content).unwrap();
    }
    let mut harness = Harness::with(
        Setup::new().size(1300, 820).motion(false),
        crate::boot::offscreen("wysiwyg", Some(doc), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    wait_until(&mut harness, |h| {
        !h.app.page_locked && h.app.units_ready && h.app.rich_editor.laid.is_some()
    });
    (root, harness)
}

fn link_point(app: &App, label: &str) -> (f32, f32) {
    let origin = app.rich_editor.last_origin.expect("editor canvas origin");
    let laid = app.rich_editor.laid.as_ref().expect("laid");
    for (bi, block) in laid.blocks.iter().enumerate() {
        for item in &block.items {
            if let Item::Link {
                rect,
                label: item_label,
                ..
            } = item
                && item_label == label
            {
                return (
                    origin.0 + rect.x + rect.width * 0.5,
                    origin.1 + laid.tops[bi] + rect.y + rect.height * 0.5,
                );
            }
        }
    }
    panic!("link {label} not found in laid items");
}

fn ctrl_click_at(harness: &mut Harness<App>, point: (f32, f32)) {
    harness.hold_command(true);
    harness.move_to(point);
    harness.settle();
    harness.click_at(point);
    harness.settle();
    harness.hold_command(false);
    harness.settle();
}

#[test]
fn ctrl_click_wikilink_opens_new_window_with_anchor_and_missing_toasts() {
    let (root, mut harness) = open_editing(
        "wikilink",
        "正文 [[target#节|去目标]] 与 [[缺失|缺失链接]]\n",
        &[("target.md", "# 目标\n\n## 节\n\n内容。\n")],
    );

    assert_eq!(
        harness.app.wiki_links.status.get("[[缺失]]"),
        Some(&aimio_markdown::typeset::WikiLinkStatus::Missing)
    );
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    let missing_span = laid
        .blocks
        .iter()
        .flat_map(|block| block.spans.iter())
        .find(|span| span.link.as_deref() == Some("[[缺失]]"))
        .expect("missing wikilink span");
    assert_eq!(
        missing_span.color,
        aimio_markdown::render::colors::colors(false).wiki_missing
    );

    let main_path = harness.app.document_path.clone();
    let main_text = harness.app.text.text().to_owned();

    let target_point = link_point(&harness.app, "去目标");
    ctrl_click_at(&mut harness, target_point);
    assert_eq!(harness.app.document_path, main_path);
    assert_eq!(harness.app.text.text(), main_text);
    let child = harness
        .app
        .doc_windows
        .sessions
        .values()
        .next()
        .expect("wikilink opens a document window");
    assert!(
        child
            .document_path
            .as_ref()
            .is_some_and(|path| path.ends_with("target.md")),
        "child targets target.md: {:?}",
        child.document_path
    );
    assert_eq!(child.pending_anchor.as_deref(), Some("节"));

    let missing_point = link_point(&harness.app, "缺失链接");
    ctrl_click_at(&mut harness, missing_point);
    assert_eq!(harness.app.document_path, main_path);
    assert_eq!(harness.app.doc_windows.sessions.len(), 1);
    assert!(!root.join("缺失.md").exists());
    let toast = harness
        .all(Role::Status)
        .into_iter()
        .filter_map(|element| element.name().map(str::to_owned))
        .any(|name| name.contains("未找到"));
    assert!(toast, "missing wikilink toast should be visible");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ctrl_click_toc_entry_moves_editor_caret_to_heading() {
    let (_root, mut harness) = open_editing("toc", "[TOC]\n\n## 目标标题\n\n正文。\n", &[]);
    let heading_id = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find_map(|block| match &block.kind {
            BlockKind::Heading { .. } if block.text.text == "目标标题" => Some(block.id),
            _ => None,
        })
        .expect("heading block");
    let point = link_point(&harness.app, "目标标题");
    ctrl_click_at(&mut harness, point);
    let caret = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .caret
        .block;
    assert_eq!(caret, heading_id, "toc ctrl+click jumps to heading block");
}
