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

fn media_points(harness: &Harness<App>) -> Vec<(f32, f32)> {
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
fn math_edits_in_inline_style_popup_without_source_card() {
    let (mut harness, root) = open_document("phase22-math", "$$\nE = mc^2\n$$\n\nTail\n");
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    let origin = editor_rect(&harness);
    let math_rect = harness.app.rich_editor.laid.as_ref().unwrap().blocks[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Math { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("math rect");
    let formula_bottom = origin.y + math_rect.y + math_rect.height;
    let formula_cx = origin.x + math_rect.x + math_rect.width * 0.5;
    // 无源码卡：块文本为空，悬停不出现源码/复制按钮。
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

    // 点击公式本体打开与行内公式同一浮层（TeX 输入 + 实时预览）。
    harness.click_at(media[0]);
    harness.settle();
    assert!(!harness.app.lightbox.is_open());
    assert!(harness.app.rich_editor.source_open != Some(block_id));
    let math_edit = harness
        .app
        .rich_editor
        .math_edit
        .as_ref()
        .expect("math popup");
    assert_eq!(math_edit.tex, "E = mc^2");
    let input = harness
        .get(Role::MultilineTextInput, tr("richtext-block-math-label"))
        .rect();
    assert!(
        (input.x + input.w * 0.5 - formula_cx).abs() <= 2.0,
        "popup centered on block formula: input={input:?} formula_cx={formula_cx}"
    );
    assert!(
        input.y > formula_bottom + 6.0 && input.y < formula_bottom + 40.0,
        "popup sits below block formula: input={input:?} formula_bottom={formula_bottom}"
    );

    // 修改 TeX 提交：原地更新块公式，其余块不变，预览仍渲染公式。
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("a^2+b^2");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(harness.app.rich_editor.math_edit.is_none());
    assert_eq!(harness.app.editor, "$$\na^2+b^2\n$$\n\nTail\n");
    let laid = harness.app.rich_editor.laid.as_ref().unwrap();
    assert!(
        laid.blocks[0]
            .items
            .iter()
            .any(|item| matches!(item, Item::Math { .. }))
    );
    assert!(laid.blocks[0].text.is_empty(), "still no source card");

    // Esc 取消不改文档；光标不落在公式块（无行文本可导航），可继续键盘操作。
    harness.click_at(media[0]);
    harness.settle();
    assert!(harness.app.rich_editor.math_edit.is_some());
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("ignored");
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.math_edit.is_none());
    assert_eq!(harness.app.editor, "$$\na^2+b^2\n$$\n\nTail\n");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn block_formula_popup_stays_anchored_when_scrolled() {
    let mut markdown = String::new();
    for i in 0..30 {
        markdown.push_str(&format!("Filler paragraph {i}.\n\n"));
    }
    markdown.push_str("$$\nE = mc^2\n$$\n\nTail\n");
    let (mut harness, root) = open_document("phase22-math-scrolled-popup", &markdown);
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
        .find(|block| matches!(block.kind, BlockKind::MathBlock { .. }))
        .unwrap()
        .id;
    harness.app.viewport.pending_anchor = Some((math_id, 0.0));
    harness.settle();
    assert!(
        harness.app.viewport.offset > 200.0,
        "document scrolled down: {}",
        harness.app.viewport.offset
    );
    let laid = harness.app.rich_editor.laid.as_ref().unwrap().clone();
    let (bi, block) = laid
        .blocks
        .iter()
        .enumerate()
        .find(|(_, block)| block.id == math_id)
        .expect("math laid block");
    let math_rect = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Math { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("math rect");
    let origin = editor_rect(&harness);
    let formula_cx = origin.x + math_rect.x + math_rect.width * 0.5;
    let formula_bottom = origin.y + laid.tops[bi] + math_rect.y + math_rect.height;
    harness.click_at((formula_cx, formula_bottom - math_rect.height * 0.5));
    harness.settle();
    assert!(harness.app.rich_editor.math_edit.is_some());
    let input = harness
        .get(Role::MultilineTextInput, tr("richtext-block-math-label"))
        .rect();
    assert!(
        (input.x + input.w * 0.5 - formula_cx).abs() <= 2.0,
        "scrolled popup centered on formula: input={input:?} formula_cx={formula_cx}"
    );
    assert!(
        input.y > formula_bottom + 6.0 && input.y < formula_bottom + 40.0,
        "scrolled popup sits below formula: input={input:?} formula_bottom={formula_bottom}"
    );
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
    assert!(harness.app.rich_editor.math_edit.is_some(), "formula popup");
    let after = harness.app.viewport.offset;
    assert!(
        (after - before).abs() < 2.0,
        "formula click keeps scroll: before={before} after={after}"
    );
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.math_edit.is_none());
    let after_cancel = harness.app.viewport.offset;
    assert!(
        (after_cancel - before).abs() < 2.0,
        "popup cancel keeps scroll: before={before} after={after_cancel}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn keyboard_entering_folded_media_opens_formula_popup_and_escape_leaves_block() {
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
    let (x, y) = super::paragraph_screen_point(&harness, "Tail");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Down);
    harness.settle();
    // 键盘进入块公式：打开同一公式浮层，不展开源码卡、不落可见源码文本。
    assert!(harness.app.rich_editor.source_open != Some(math_id));
    let edit = harness
        .app
        .rich_editor
        .math_edit
        .as_ref()
        .expect("formula popup");
    assert_eq!(edit.tex, "E = mc^2");
    let editor = harness.app.rich_editor.editor.as_ref().unwrap();
    assert_eq!(editor.selection.caret.block, math_id);
    assert_eq!(editor.selection.caret.path, PlacePath::Text);
    assert_eq!(editor.selection.caret.offset, 0);
    let laid = harness.app.rich_editor.laid.as_ref().unwrap();
    let block = laid
        .blocks
        .iter()
        .find(|block| block.id == math_id)
        .unwrap();
    assert!(block.text.is_empty(), "no source card");

    // Esc 取消浮层并把光标移出公式块到下一块起点（公式块无行文本可导航）。
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.math_edit.is_none());
    let tail_end = harness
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
    let caret = &harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .caret;
    assert_eq!(caret.block, tail_end);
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
    assert!(harness.app.rich_editor.source_open == Some(block_id));
    let block = &harness.app.rich_editor.laid.as_ref().unwrap().blocks[0];
    assert_eq!(block.text, "graph TD\nA-->B");
    assert!(
        !block
            .items
            .iter()
            .any(|item| matches!(item, Item::Text { text, .. } if text == "Mermaid"))
    );
    let borders = block
        .items
        .iter()
        .filter(|item| matches!(item, Item::Border { .. }))
        .count();
    assert_eq!(
        borders, 1,
        "expanded Mermaid source shares the single card frame"
    );
    assert!(
        block.items.iter().any(
            |item| matches!(item, Item::Fill { rect, .. } if (rect.height - 1.0).abs() < 0.01)
        )
    );
    let card = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(*rect),
            _ => None,
        })
        .unwrap();
    assert!((card.height - block.height).abs() < 0.01);
    // 图表在上、源码在下：源码首行 y 低于图表底。
    let diagram_bottom = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Mermaid { y, vector, .. } => Some(*y + vector.height),
            _ => None,
        })
        .expect("mermaid diagram");
    let source_top = block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { baseline_y, .. } => Some(*baseline_y),
            _ => None,
        })
        .fold(f32::INFINITY, f32::min);
    assert!(source_top > diagram_bottom, "source sits below the diagram");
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
    assert!(harness.app.rich_editor.source_open == Some(block_id));
    let active_border = source_border_color(&harness);
    // 光标移出源码框：焦点环回到常态边框色（源码卡保持展开）。
    let (tx, ty) = super::paragraph_screen_point(&harness, "Tail");
    harness.click_at((tx, ty));
    harness.settle();
    assert!(harness.app.rich_editor.source_open == Some(block_id));
    assert_ne!(
        source_border_color(&harness),
        active_border,
        "clicking outside drops the blue focus ring"
    );
    // 点击源码框：激活编辑并恢复蓝色焦点环。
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
        harness.app.editor.starts_with("![Alt](pic.png)!"),
        "image source edits markdown: {:?}",
        harness.app.editor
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

#[test]
fn long_math_tex_wraps_inside_popup_input() {
    let long = format!("{}a+b", "x_{1}+".repeat(30));
    let markdown = format!("$$\n{long}\n$$\n\nTail\n");
    let (mut harness, root) = open_document("phase22-math-wrap", &markdown);
    unlock(&mut harness);
    let media = media_points(&harness);
    harness.click_at(media[0]);
    harness.settle();
    let input = harness
        .get(Role::MultilineTextInput, tr("richtext-block-math-label"))
        .rect();
    assert!(input.h > 50.0, "long formula wraps inside input: {input:?}");
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.rich_editor.math_edit.is_none(),
        "Enter still submits multiline input"
    );
    assert!(harness.app.editor.contains(&long), "long formula committed");
    let _ = std::fs::remove_dir_all(&root);
}
