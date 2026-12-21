//! Phase-11 W4 Harness 补测：frontmatter 摘要 ↔ 展开源码框编辑/折叠、空 raw 拒绝、非法 YAML 保留。

use aimio_richtext::EditKind;
use cpui::{Key, Shortcut};
use cpui_test::Harness;

use super::display::{DisplayKind, SourceKind};
use super::tests::{editor_rect, open_document, paragraph_point, unlock};
use crate::app::App;

fn window_point(harness: &Harness<App>, x: f32, y: f32) -> (f32, f32) {
    let rect = editor_rect(harness);
    (rect.x + x, rect.y + y - harness.app.rich_editor.view_offset)
}

#[test]
fn frontmatter_expands_edits_and_collapses() {
    let markdown = "---\ntitle: T\n---\n\nTail\n";
    let (mut harness, root) = open_document("w4-frontmatter", markdown);
    unlock(&mut harness);
    let (first_id, open_point) = {
        let state = &harness.app.rich_editor;
        assert_eq!(state.blocks[0].kind, DisplayKind::Frontmatter);
        let block = &state.blocks[0];
        let layout = &state.cache.get(&block.key).expect("layout").layout;
        (
            block.id,
            window_point(
                &harness,
                state.col_x + layout.text_x + 6.0,
                state.ys[0] + layout.line_h * 0.5,
            ),
        )
    };
    harness.click_at(open_point);
    harness.settle();
    {
        let state = &harness.app.rich_editor;
        let block = &state.blocks[0];
        assert_eq!(
            block.kind,
            DisplayKind::Source(SourceKind::Frontmatter),
            "clicking summary expands to source box"
        );
        assert!(block.editable);
        assert!(block.text.starts_with("---\ntitle: T"));
        let layout = &state.cache.get(&block.key).expect("layout").layout;
        assert!(layout.card && layout.chrome_fold.is_some());
    }
    // 展开源码框可编辑：首行起点输入字符，写回 raw（导出保持 raw 原文）。
    let text_point = {
        let state = &harness.app.rich_editor;
        let block = &state.blocks[0];
        let layout = &state.cache.get(&block.key).expect("layout").layout;
        let (_, line) = super::layout::line_for_offset(&layout.lines, 0);
        window_point(
            &harness,
            state.col_x + layout.card_x + 4.0,
            state.ys[0] + layout.top_pad + line.top + layout.line_h * 0.5,
        )
    };
    harness.click_at(text_point);
    harness.settle();
    harness.type_text("#");
    harness.settle();
    assert!(
        harness.app.editor.starts_with("#---\ntitle: T\n---\n"),
        "typed char lands at frontmatter start: {:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.ends_with("Tail\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // 空 raw 被模型拒绝（保持原值）；非法 YAML 原样保留不重新解析。
    let editor = harness.app.rich_editor.editor.as_mut().unwrap();
    assert!(
        editor
            .edit_source_block(first_id, "", 0, EditKind::Deleting)
            .is_err()
    );
    assert_eq!(harness.app.editor, markdown);
    let bad = "---\n: : bad\n---";
    assert!(
        editor
            .edit_source_block(first_id, bad, bad.len(), EditKind::Paste)
            .is_ok()
    );
    harness.app.sync_rich_to_app();
    harness.settle();
    assert!(harness.app.editor.starts_with(bad));
    assert_eq!(harness.app.rich_editor.blocks[0].text, bad);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // 点击展开卡片折叠按钮 → 回到摘要行。
    let fold_point = {
        let state = &harness.app.rich_editor;
        let block = &state.blocks[0];
        assert_eq!(block.kind, DisplayKind::Source(SourceKind::Frontmatter));
        let layout = &state.cache.get(&block.key).expect("layout").layout;
        let fold = layout.chrome_fold.expect("fold button");
        window_point(
            &harness,
            state.col_x + layout.card_x + fold.x + fold.width * 0.5,
            state.ys[0] + fold.y + fold.height * 0.5,
        )
    };
    harness.click_at(fold_point);
    harness.settle();
    assert_eq!(
        harness.app.rich_editor.blocks[0].kind,
        DisplayKind::Frontmatter,
        "fold button collapses back to summary"
    );
    assert_eq!(harness.app.editor, markdown);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn math_source_box_paste_uses_source_insert() {
    let markdown = "$$\nx^2\n$$\n";
    let (mut harness, root) = open_document("w4-math-paste", markdown);
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "x^2");
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.ctx.input.text.push_str("- y");
    harness.shortcut(Shortcut::command('v'));
    harness.settle();
    assert!(
        harness.app.editor.contains("- y"),
        "math source accepts pasted text: {:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.starts_with("$$\n"));
    let _ = std::fs::remove_dir_all(&root);
}
