//! Phase-22 编辑态媒体块：折叠源码卡展开 / 复制 / Esc 收起、图表放大、图片源码编辑、
//! 多徽标逐项链接按钮与链接浮层面板（写回只改目标徽标）。

use aimio_i18n::tr;
use aimio_markdown::document::{BlockKind, PlacePath};
use aimio_markdown::scene::{ActionKind, HitPayload};
use aimio_markdown::typeset::Item;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use crate::app::App;

use super::{editor_rect, open_document, unlock};

pub(super) fn media_points(harness: &Harness<App>) -> Vec<(f32, f32)> {
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    let origin = editor_rect(harness);
    let mut points = Vec::new();
    for (bi, block) in laid.blocks.iter().enumerate() {
        let top = laid.tops.get(bi).copied().unwrap_or(0.0);
        for item in &block.items {
            let rect = match item {
                Item::Math { rect, .. } => Some(*rect),
                Item::Mermaid { x, y, vector, .. } => Some(aimio_markdown::scene::Rect::new(
                    *x,
                    *y,
                    vector.width,
                    vector.height,
                )),
                Item::Image { rect, .. } | Item::A11yImage { rect, .. } => Some(*rect),
                _ => None,
            };
            if let Some(rect) = rect {
                points.push((
                    origin.x + rect.x + rect.width * 0.5,
                    origin.y + top + rect.y + rect.height * 0.5,
                ));
            }
        }
    }
    points
}

fn action_point(harness: &Harness<App>, kind: ActionKind) -> Option<(f32, f32)> {
    let origin = editor_rect(harness);
    harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::Action { kind: k, .. } if *k == kind => Some((
                origin.x + hit.rect.x + hit.rect.width * 0.5,
                origin.y + hit.rect.y + hit.rect.height * 0.5,
            )),
            _ => None,
        })
}

#[test]
fn block_formula_click_only_selects_and_double_click_edits_unified_source_card() {
    let markdown = "$$\nE = mc^2\n$$\n\nTail\n";
    let (mut harness, root) = open_document("phase22-math", markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    let origin = editor_rect(&harness);
    // 折叠态块文本为空，悬停不出现公式源码/复制按钮。
    assert_eq!(
        harness.app.rich_editor.laid.as_ref().unwrap().blocks[0].text,
        ""
    );
    harness.move_to(media[0]);
    harness.settle();
    assert!(action_point(&harness, ActionKind::MediaSourceToggle).is_none());
    assert!(action_point(&harness, ActionKind::MediaSourceCopy).is_none());
    let editor = editor_rect(&harness);
    harness.move_to((editor.x + 4.0, editor.y + editor.h - 8.0));
    harness.settle();

    // 单击公式渲染体：不放大、不弹层、不展开源码卡。
    harness.click_at(media[0]);
    harness.settle();
    assert!(!harness.app.lightbox.is_open());
    assert!(harness.app.rich_editor.math_edit.is_none());
    assert_eq!(harness.app.display.expanded, None);

    // 再次单击（同点双击）→ 展开统一块级源码卡（不再有公式专用浮层）。
    harness.click_at(media[0]);
    harness.settle();
    assert_eq!(harness.app.display.expanded, Some(block_id));
    let laid = harness.app.rich_editor.laid.as_ref().unwrap();
    let block = &laid.blocks[0];
    let map = block.source_card.as_ref().expect("unified source card map");
    assert!(
        block.text[map.text_range.clone()].contains("E = mc^2"),
        "source card shows the block formula source: {:?}",
        block.text
    );

    // 卡内修改 TeX 行：直写 TextDoc，其余块不变，预览仍渲染公式，一步撤销。
    let card_point = {
        let line = block
            .lines
            .iter()
            .find(|line| line.source_card && block.text[line.range.clone()].contains("E = mc^2"))
            .expect("formula source card line");
        (
            origin.x + line.left + 4.0,
            origin.y + laid.tops[0] + line.top + line.line_h * 0.5,
        )
    };
    harness.click_at(card_point);
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.ctx.input.shift = true;
    harness.key(Key::Home);
    harness.ctx.input.shift = false;
    harness.settle();
    harness.type_text("a^2+b^2");
    harness.settle();
    assert_eq!(harness.app.text.text(), "$$\na^2+b^2\n$$\n\nTail\n");
    let laid = harness.app.rich_editor.laid.as_ref().unwrap();
    assert!(
        laid.blocks[0]
            .items
            .iter()
            .any(|item| matches!(item, Item::Math { .. }))
    );
    assert_eq!(harness.app.display.expanded, Some(block_id));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn scrolled_media_hover_and_action_click_keeps_scroll() {
    let mut markdown = String::new();
    for i in 0..40 {
        markdown.push_str(&format!("Paragraph {i} filler line.\n\n"));
    }
    markdown.push_str("$$\nE = mc^2\n$$\n\n");
    for i in 0..40 {
        markdown.push_str(&format!("Tail {i} filler line.\n\n"));
    }
    let (mut harness, root) = open_document("phase22-scrolled", &markdown);
    unlock(&mut harness);
    let math = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::MathBlock { .. }))
        .unwrap()
        .id;
    harness.app.viewport.pending_anchor = Some((math, 0.0));
    harness.settle();
    let before = harness.app.viewport.offset;
    assert!(before > 300.0, "scrolled down: {before}");
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    harness.settle();
    assert!(
        action_point(&harness, ActionKind::MediaSourceToggle).is_none(),
        "block formula has no source-card button"
    );
    harness.click_at(media[0]);
    for _ in 0..8 {
        harness.frame();
    }
    assert!(
        harness.app.rich_editor.math_edit.is_none() && harness.app.display.expanded.is_none(),
        "single click on block formula has no popup/expansion"
    );
    let after = harness.app.viewport.offset;
    assert!(
        (after - before).abs() < 2.0,
        "formula click keeps scroll: before={before} after={after}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn keyboard_entering_block_formula_does_not_popup_and_escape_closes_source_card() {
    let (mut harness, root) =
        open_document("phase22-keyboard", "Tail\n\n$$\nE = mc^2\n$$\n\nEnd\n");
    unlock(&mut harness);
    let math_id = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find(|block| {
            matches!(
                block.kind,
                aimio_markdown::document::BlockKind::MathBlock { .. }
            )
        })
        .unwrap()
        .id;
    let end_id = harness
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
    let (x, y) = super::paragraph_screen_point(&harness, "Tail");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Down);
    harness.settle();
    // 键盘进入块公式：不自动弹浮层、不自动展开源码卡，光标停在块起点。
    assert!(harness.app.rich_editor.math_edit.is_none());
    assert_eq!(harness.app.display.expanded, None);
    let editor = harness.app.rich_editor.editor.as_ref().unwrap();
    assert_eq!(editor.doc_selection().caret.block, math_id);
    assert_eq!(editor.doc_selection().caret.path, PlacePath::Text);
    assert_eq!(editor.doc_selection().caret.offset, 0);
    let laid = harness.app.rich_editor.laid.as_ref().unwrap();
    let block = laid
        .blocks
        .iter()
        .find(|block| block.id == math_id)
        .unwrap();
    assert!(block.text.is_empty(), "no folded source card");

    // 双击公式块展开统一源码卡；Esc 收起并把焦点移出到下一可编辑块。
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.click_at(media[0]);
    harness.click_at(media[0]);
    harness.settle();
    assert_eq!(harness.app.display.expanded, Some(math_id));
    harness.key(Key::Escape);
    harness.settle();
    assert_eq!(harness.app.display.expanded, None);
    let caret = &harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .caret;
    assert_eq!(caret.block, end_id);
    assert_eq!(caret.offset, 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mermaid_hover_buttons_open_viewer_and_unified_source_card() {
    let (mut harness, root) =
        open_document("phase22-mermaid", "```mermaid\ngraph TD\nA-->B\n```\n");
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    assert_eq!(
        harness.app.base_reading.cache.last_misses, 0,
        "media hover must not re-layout"
    );
    harness.settle();
    let zoom = action_point(&harness, ActionKind::CodeZoom).expect("zoom button");
    assert!(action_point(&harness, ActionKind::MediaSourceToggle).is_some());
    harness.click_at(zoom);
    harness.settle();
    assert!(harness.app.lightbox.is_open());
    harness.key(Key::Escape);
    harness.settle();
    assert!(!harness.app.lightbox.is_open());

    // 重新悬停媒体（指针仍在原位）→ 点源码按钮展开（同卡下方显示源码）。
    harness.move_to(media[0]);
    harness.settle();
    let toggle = action_point(&harness, ActionKind::MediaSourceToggle).expect("source toggle");
    harness.click_at(toggle);
    harness.settle();
    assert!(harness.app.display.expanded == Some(block_id));
    let block = &harness.app.rich_editor.laid.as_ref().unwrap().blocks[0];
    let map = block
        .source_card
        .as_ref()
        .expect("unified block source card");
    assert!(
        block.text[map.text_range.clone()].contains("graph TD")
            && block.text[map.text_range.clone()].contains("A-->B"),
        "source card shows the mermaid block source: {:?}",
        block.text
    );
    assert!(
        block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::CodeLanguage && chrome.text == "Mermaid"),
        "code card header stays above the separate source card"
    );
    // 图表在上、统一源码卡在下：源码首行 y 低于图表底。
    let diagram_bottom = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Mermaid { y, vector, .. } => Some(*y + vector.height),
            _ => None,
        })
        .expect("mermaid diagram");
    let source_top = block
        .lines
        .iter()
        .filter(|line| line.source_card)
        .map(|line| line.top)
        .fold(f32::INFINITY, f32::min);
    assert!(
        source_top > diagram_bottom,
        "unified source card sits below the diagram card"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mermaid_edit_card_folds_and_keeps_header_buttons() {
    let (mut harness, root) = open_document(
        "q226-mermaid-edit",
        "```mermaid\ngraph TD\nA-->B\n```\n\nTail\n",
    );
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    harness.settle();
    for label in [
        tr("preview-code-wrap"),
        tr("preview-code-copy"),
        tr("preview-code-zoom"),
    ] {
        assert!(
            harness.find(Role::Button, label).is_some(),
            "mermaid header button {label} visible on hover"
        );
    }
    assert!(action_point(&harness, ActionKind::MediaSourceToggle).is_some());
    let fold_label = tr("preview-code-fold");
    harness.click(Role::Button, fold_label);
    harness.settle();
    assert!(harness.app.rich_editor.code_collapsed.contains(&block_id));
    assert!(
        media_points(&harness).is_empty(),
        "collapsed hides mermaid diagram"
    );
    assert!(
        harness
            .app
            .rich_editor
            .laid
            .as_ref()
            .unwrap()
            .blocks
            .iter()
            .flat_map(|block| block.chrome.iter())
            .any(|chrome| { chrome.kind == ActionKind::CodeLanguage && chrome.text == "Mermaid" }),
        "collapsed mermaid keeps its language name in the card header"
    );
    harness.click(Role::Button, tr("preview-code-unfold"));
    harness.settle();
    assert!(!harness.app.rich_editor.code_collapsed.contains(&block_id));
    assert_eq!(media_points(&harness).len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

fn source_border_color(harness: &Harness<App>) -> aimio_markdown::scene::Color {
    harness.app.rich_editor.laid.as_ref().expect("laid").blocks[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { color, .. } => Some(*color),
            _ => None,
        })
        .expect("source card border")
}

#[test]
fn image_block_source_card_is_editable() {
    let (mut harness, root) = open_document("phase22-image", "![Alt](pic.png)\n\nTail\n");
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    harness.settle();
    let toggle = action_point(&harness, ActionKind::MediaSourceToggle).expect("source toggle");
    harness.click_at(toggle);
    harness.settle();
    assert!(harness.app.display.expanded == Some(block_id));
    let active_border = source_border_color(&harness);
    // Phase-29：点击展开源码块外部先关闭当前源码块。
    let (tx, ty) = super::paragraph_screen_point(&harness, "Tail");
    harness.click_at((tx, ty));
    harness.settle();
    assert_eq!(harness.app.display.expanded, None);
    // 重新展开源码卡并点击源码文字：激活编辑并恢复蓝色焦点环。
    harness.move_to(media[0]);
    harness.settle();
    let toggle = action_point(&harness, ActionKind::MediaSourceToggle).expect("source toggle");
    harness.click_at(toggle);
    harness.settle();
    let (x, y) = super::paragraph_screen_point(&harness, "![Alt](pic.png)");
    harness.click_at((x, y));
    harness.settle();
    assert_eq!(
        source_border_color(&harness),
        active_border,
        "clicking source card activates the blue focus ring"
    );
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness.app.text.text().starts_with("![Alt](pic.png)!"),
        "image source edits markdown: {:?}",
        harness.app.text.text()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn scrolled_media_zoom_keeps_scroll() {
    let mut markdown = String::new();
    for i in 0..40 {
        markdown.push_str(&format!("Paragraph {i} filler line.\n\n"));
    }
    markdown.push_str("```mermaid\ngraph TD\nA-->B\n```\n\n");
    for i in 0..40 {
        markdown.push_str(&format!("Tail {i} filler line.\n\n"));
    }
    let (mut harness, root) = open_document("phase22-scrolled-zoom", &markdown);
    unlock(&mut harness);
    let diagram = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
        .unwrap()
        .id;
    harness.app.viewport.pending_anchor = Some((diagram, 0.0));
    harness.settle();
    // cpui 0.5：程序性滚动请求在下一帧布局后生效，画布几何（last_origin）再隔一帧更新。
    harness.settle();
    let before = harness.app.viewport.offset;
    assert!(before > 300.0, "scrolled down: {before}");
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    let zoom = action_point(&harness, ActionKind::CodeZoom).expect("one-frame zoom button");
    harness.settle();
    harness.click_at(zoom);
    harness.settle();
    assert!(harness.app.lightbox.is_open());
    let after = harness.app.viewport.offset;
    assert!(
        (after - before).abs() < 2.0,
        "zoom keeps scroll: before={before} after={after}"
    );
    harness.key(Key::Escape);
    harness.settle();
    assert!(!harness.app.lightbox.is_open());
    let _ = std::fs::remove_dir_all(&root);
}
