//! Phase-22 编辑页全局可编辑回归：含图 `<table>` HTML 块的块级 raw 源码卡不锁只读，
//! 展开后可点击编辑并写回，不误杀其它含图片的 HTML 源码。

use aimio_markdown::document::PlacePath;
use aimio_markdown::scene::{ActionKind, HitPayload};
use cpui::Shortcut;
use cpui_test::Harness;

use crate::app::App;

use super::{editor_rect, open_document, unlock};

/// 所有者反馈的含图 HTML 表格（Kestray 条款）：块级 raw 必须可编辑。
const TABLE_RAW: &str = r#"<table>
  <tr>
    <td width="76" align="center" valign="middle">
      <a href="https://kestray.wl.do"><img src="https://kestray.wl.do/media/kestray-64.png" width="52" height="52" alt="Kestray" /></a>
    </td>
    <td>
      <strong>✨ 如果觉得产品不错，也可以支持下我的其他产品：<a href="https://kestray.wl.do">Kestray</a></strong>
    </td>
  </tr>
</table>"#;

fn block_row_point(harness: &Harness<App>, index: usize) -> (f32, f32) {
    let origin = editor_rect(harness);
    let state = &harness.app.rich_editor;
    let laid = state.laid.as_ref().expect("laid");
    (
        origin.x + state.col_w - 8.0,
        origin.y + laid.tops[index] + laid.blocks[index].height * 0.5,
    )
}

fn block_toggle_center(harness: &Harness<App>, block: u64) -> (f32, f32) {
    let origin = editor_rect(harness);
    harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::Action {
                kind: ActionKind::MediaSourceToggle,
                scope,
                payload,
            } if *scope == block && payload.is_empty() => Some((
                origin.x + hit.rect.x + hit.rect.width * 0.5,
                origin.y + hit.rect.y + hit.rect.height * 0.5,
            )),
            _ => None,
        })
        .expect("block source toggle")
}

#[test]
fn html_table_with_images_expands_editable_raw_and_writes_back() {
    let markdown = format!("{TABLE_RAW}\n\nTail\n");
    let (mut harness, root) = open_document("phase22-html-table-edit", &markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    assert!(
        aimio_markdown::semantic::html_block_has_image(TABLE_RAW),
        "sample is an HTML block containing images"
    );

    // 块行悬停 → 右侧块级源码钮 → 展开完整 raw（可编辑，不再因含图被锁只读）。
    let (px, py) = block_row_point(&harness, 0);
    harness.move_to((px, py));
    harness.settle();
    let toggle = block_toggle_center(&harness, block_id);
    harness.click_at(toggle);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, Some(block_id));
    let (origin, raw_line) = {
        let state = &harness.app.rich_editor;
        let laid = state.laid.as_ref().unwrap();
        let top = laid.tops[0];
        let block = &laid.blocks[0];
        assert!(
            block.text.contains(TABLE_RAW),
            "table block raw is editable caret text: {:?}",
            block.text
        );
        let editor = state.editor.as_ref().unwrap();
        assert_eq!(editor.selection.caret.block, block_id);
        assert_eq!(editor.selection.caret.path, PlacePath::Text);
        assert!(
            aimio_editor::source_context(editor).is_some(),
            "table raw has a source editing context"
        );
        let line = block
            .lines
            .iter()
            .find(|line| block.text[line.range.clone()].contains("<td width="))
            .expect("raw table line");
        (
            editor_rect(&harness),
            (line.left, top + line.top, line.line_h),
        )
    };

    // 点击源码卡内的 raw 行落光标并输入 → 写回 HtmlBlock raw（一步撤销）。
    harness.click_at((
        origin.x + raw_line.0 + 8.0,
        origin.y + raw_line.1 + raw_line.2 * 0.5,
    ));
    harness.settle();
    assert_eq!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .selection
            .caret
            .block,
        block_id
    );
    harness.type_text("!");
    harness.settle();
    assert_ne!(harness.app.editor, markdown);
    assert!(harness.app.editor.starts_with("<table>"));
    assert!(harness.app.editor.ends_with("\n\nTail\n"));
    assert!(
        harness.app.editor.contains("Kestray"),
        "edited raw keeps table content: {:?}",
        harness.app.editor
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);
    let _ = std::fs::remove_dir_all(&root);
}
