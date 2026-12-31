//! 编辑页回归：IME 预编辑在基座排版中占位、阅读↔编辑切换保持视口内容锚点。

use std::time::Duration;

use aimio_i18n::tr;
use aimio_markdown::document::{DocPos, DocSelection, PlacePath};
use cpui_test::Role;

use super::{editor_rect, open_document, paragraph_screen_point, unlock};

#[test]
fn ime_preedit_is_typeset_and_shifts_following_text() {
    let (mut harness, root) = open_document("ime-preedit", "# T\n\nAlpha omega.\n");
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "omega");
    harness.click_at((x, y));
    harness.settle();
    let before = harness
        .app
        .rich_editor
        .laid
        .as_ref()
        .expect("base layout")
        .blocks
        .iter()
        .find(|block| block.text.contains("omega"))
        .expect("paragraph")
        .clone();

    harness.compose("zhong");
    assert_eq!(harness.app.rich_editor.last_preedit, "zhong");
    assert!(
        !harness.app.text.text().contains("zhong"),
        "preedit must not enter the document: {:?}",
        harness.app.text.text()
    );
    let laid = harness.app.rich_editor.laid.as_ref().expect("base layout");
    let block = laid
        .blocks
        .iter()
        .find(|block| block.text.contains("omega"))
        .expect("paragraph");
    assert!(
        block.text.contains("zhong") && block.text.ends_with("lpha omega."),
        "preedit must be typeset before the following text and push it: {:?}",
        block.text
    );
    assert_eq!(
        block.text.len(),
        before.text.len() + "zhong".len(),
        "following text stays in order after the preedit"
    );

    harness.type_text("中");
    harness.settle();
    assert!(
        harness.app.text.text().contains("A中lpha omega."),
        "committed text replaces the preedit: {:?}",
        harness.app.text.text()
    );
    let laid = harness.app.rich_editor.laid.as_ref().expect("base layout");
    assert!(
        laid.blocks
            .iter()
            .any(|block| block.text.contains("A中lpha omega.") && !block.text.contains("zhong")),
        "commit lays out the real document again"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn toolbar_click_keeps_scroll_offset_when_document_scrolled() {
    let mut markdown = String::new();
    for i in 0..80 {
        markdown.push_str(&format!("Paragraph {i} filler text.\n\n"));
    }
    markdown.push_str("Target beta\n\nTail\n");
    let (mut harness, root) = open_document("m1c-scroll-keep", &markdown);
    unlock(&mut harness);
    let far = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .last()
        .unwrap()
        .id;
    harness.app.viewport.pending_anchor = Some((far, 0.0));
    harness.settle();
    let before = harness.app.viewport.offset;
    assert!(before > 100.0, "document scrolled down: {before}");
    let id = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("editor")
        .doc
        .blocks
        .iter()
        .find(|block| block.text.text.contains("Target"))
        .expect("target block")
        .id;
    let start = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 0,
    };
    let end = DocPos {
        offset: 6,
        ..start.clone()
    };
    harness.click_at((650.0, 420.0));
    harness.settle();
    harness
        .app
        .rich_editor
        .editor
        .as_mut()
        .expect("editor")
        .set_selection(DocSelection::new(start, end));
    harness.settle();
    let before = harness.app.viewport.offset;
    assert!(before > 100.0, "still scrolled after selection: {before}");
    harness.click(Role::Button, tr("settings-editor-selection-bold"));
    harness.settle();
    let after = harness.app.viewport.offset;
    assert!(
        (after - before).abs() < 2.0,
        "toolbar command keeps scroll offset: before={before} after={after}"
    );

    // 右键菜单命令（复制）同样不回跳文首。
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid").clone();
    let (bi, line) = laid
        .blocks
        .iter()
        .enumerate()
        .find_map(|(index, block)| {
            block
                .text
                .contains("Target")
                .then(|| (index, block.lines.first().cloned()))
        })
        .expect("target line");
    let line = line.expect("line");
    let rect = editor_rect(&harness);
    let point = (
        rect.x + line.left + 6.0,
        rect.y + laid.tops[bi] + line.top + line.line_h * 0.5,
    );
    harness.secondary_click_at(point);
    harness.settle();
    harness.get(Role::MenuItem, tr("menu-copy"));
    harness.click(Role::MenuItem, tr("menu-copy"));
    harness.settle();
    let after_menu = harness.app.viewport.offset;
    assert!(
        (after_menu - before).abs() < 2.0,
        "context menu command keeps scroll offset: before={before} after={after_menu}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn preview_and_editing_share_base_geometry_end_to_end() {
    let markdown = "# 标题\n\n正文 **粗体** 与 `code` 的折行段落，末尾带空格。 \n\n- 列表一\n- 列表二\n\n| A | B |\n| --- | ---: |\n| 1 | 2 |\n\n<div align=\"center\">居中</div>\n\n[ref]: https://e.com \"Title\"\n";
    let (mut harness, root) = open_document("phase23-geometry", markdown);
    let reading = harness
        .app
        .base_reading
        .last_layout()
        .expect("reading layout")
        .clone();
    unlock(&mut harness);
    let editing = harness
        .app
        .rich_editor
        .laid
        .as_ref()
        .expect("editing layout")
        .clone();
    assert_eq!(
        reading.blocks.len(),
        editing.blocks.len(),
        "same block table"
    );
    assert_eq!(reading.sources, editing.sources, "same visible sources");
    assert_eq!(reading.tops.len(), editing.tops.len());
    for (index, (r, e)) in reading.blocks.iter().zip(editing.blocks.iter()).enumerate() {
        assert_eq!(r.id, e.id, "block id at {index}");
        assert!(
            (r.height - e.height).abs() < 0.01,
            "block {index} height read={} edit={}",
            r.height,
            e.height
        );
        assert!(
            (reading.tops[index] - editing.tops[index]).abs() < 0.01,
            "block {index} top read={} edit={}",
            reading.tops[index],
            editing.tops[index]
        );
    }
    assert!(
        (reading.total_height - editing.total_height).abs() < 0.01,
        "total read={} edit={}",
        reading.total_height,
        editing.total_height
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn editing_lock_keeps_single_live_document_and_disk_boundary() {
    let markdown = "# 标题\n\n第一段正文。\n\n第二段正文。\n";
    let (mut harness, root) = open_document("phase23-live", markdown);
    unlock(&mut harness);
    let ids_before: Vec<_> = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("editor")
        .doc
        .blocks
        .iter()
        .map(|block| block.id)
        .collect();
    let (x, y) = paragraph_screen_point(&harness, "第一段正文");
    harness.click_at((x, y));
    harness.settle();
    harness.key(cpui::Key::End);
    harness.settle();
    harness.type_text("新增文字");
    harness.settle();
    assert!(harness.app.text.text().contains("第一段正文。新增文字"));

    // 锁回阅读页：同一活文档模型保留块 id 与编辑结果；磁盘仍只有保存前的原文。
    harness.app.toggle_lock();
    harness.settle();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !harness.app.units_ready {
        assert!(std::time::Instant::now() < deadline, "reparse timeout");
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    let live = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("live document retained across lock");
    let ids_after: Vec<_> = live.doc.blocks.iter().map(|block| block.id).collect();
    assert_eq!(ids_after, ids_before, "lock keeps live block identities");
    assert!(
        live.source().contains("新增文字"),
        "lock keeps in-memory edit: {:?}",
        live.source()
    );
    assert_eq!(
        std::fs::read_to_string(root.join("doc.md")).unwrap(),
        markdown,
        "editing never writes the source file before save"
    );
    assert_eq!(harness.app.source, harness.app.text.text());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn toggling_edit_mode_keeps_scroll_position() {
    let mut markdown = String::new();
    for index in 0..80 {
        markdown.push_str(&format!(
            "Paragraph number {index} with enough words to form one complete line.\n\n"
        ));
    }
    let (mut harness, root) = open_document("scroll-sync", &markdown);
    harness.ctx.input.scroll_notches = true;
    for _ in 0..14 {
        harness.scroll_at((700., 400.), 0., 300.);
        harness.advance(Duration::from_millis(16));
    }
    harness.settle();
    let before = harness.app.viewport.offset;
    assert!(before > 300., "test setup must scroll first, got {before}");
    let reading_anchor = harness
        .app
        .viewport
        .anchor
        .expect("reading viewport anchor");

    harness.click(Role::Button, tr("richtext-lock-locked"));
    harness.settle();
    assert!(harness.app.is_editing_page());
    let editing = harness.app.viewport.offset;
    assert!(
        editing > 300.,
        "unlocking must not jump back to the top: editing={editing}"
    );
    let edit_anchor = harness
        .app
        .viewport
        .anchor
        .expect("editing viewport anchor");
    assert_eq!(
        edit_anchor.0, reading_anchor.0,
        "same top block after unlock"
    );
    assert!(
        (edit_anchor.1 - reading_anchor.1).abs() < 1.0,
        "same block offset after unlock: reading={reading_anchor:?} editing={edit_anchor:?}"
    );

    for _ in 0..3 {
        harness.scroll_at((700., 400.), 0., -300.);
        harness.advance(Duration::from_millis(16));
    }
    harness.settle();
    let scrolled = harness.app.viewport.offset;
    assert!(
        scrolled < editing - 100.,
        "test setup: edit page must scroll, got {scrolled} (was {editing})"
    );
    let edit_anchor = harness
        .app
        .viewport
        .anchor
        .expect("editing viewport anchor");
    harness.click(Role::Button, tr("richtext-lock-editing"));
    harness.settle();
    assert!(harness.app.page_locked);
    let back = harness.app.viewport.offset;
    assert!(
        back > 300. && harness.app.viewport.anchor.is_some(),
        "locking must not jump back to the top: back={back}"
    );
    let back_anchor = harness
        .app
        .viewport
        .anchor
        .expect("reading viewport anchor");
    assert_eq!(back_anchor.0, edit_anchor.0, "same top block after lock");
    assert!(
        (back_anchor.1 - edit_anchor.1).abs() < 1.0,
        "same block offset after lock: editing={edit_anchor:?} reading={back_anchor:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
