//! Phase-22 编辑页全局可编辑回归：含图 `<table>` HTML 块的块级 raw 源码卡不锁只读，
//! 展开后可点击编辑并写回，不误杀其它含图片的 HTML 源码。

use aimio_markdown::document::PlacePath;
use aimio_markdown::scene::{ActionKind, HitPayload};
use aimio_markdown::typeset::Item;
use cpui::{Key, Shortcut};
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
        assert_eq!(editor.doc_selection().caret.block, block_id);
        assert_eq!(editor.doc_selection().caret.path, PlacePath::Text);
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
            .doc_selection()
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

/// 所有者反馈的完整 Kestray 条款表格（头像 + 文本链接 + 徽标多层嵌套）。
const KESTRAY_TABLE: &str = r#"<table>
  <tr>
    <td width="76" align="center" valign="middle">
      <a href="https://kestray.wl.do"><img src="https://kestray.wl.do/media/kestray-64.png" width="52" height="52" alt="Kestray" /></a>
    </td>
    <td>
      <strong>✨ 如果觉得产品不错，也可以支持下我的其他产品：<a href="https://kestray.wl.do">Kestray</a></strong><br>
      按下快捷键，马上搜到电脑里的任何线索——文件、按意思找的内容、录音里说过的话，还有视频里的那一句字幕。<strong>一句话、一段录音、一帧字幕，毫秒直达。</strong><br><br>
      <a href="https://kestray.wl.do"><img src="https://img.shields.io/badge/%E7%AB%8B%E5%8D%B3%E4%BD%93%E9%AA%8C_Kestray-kestray.wl.do-F25F11" alt="立即体验 Kestray" /></a>
    </td>
  </tr>
</table>"#;

fn hit_center_for(harness: &Harness<App>, kind: ActionKind, payload: Option<&str>) -> (f32, f32) {
    let origin = editor_rect(harness);
    harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::Action {
                kind: k,
                payload: p,
                ..
            } if *k == kind && payload.is_none_or(|want| want == p) => Some((
                origin.x + hit.rect.x + hit.rect.width * 0.5,
                origin.y + hit.rect.y + hit.rect.height * 0.5,
            )),
            _ => None,
        })
        .expect("action hit")
}

#[test]
fn kestray_table_text_edits_in_place_and_images_and_outside_buttons_work() {
    let markdown = format!("{KESTRAY_TABLE}\n\nTail\n");
    let (mut harness, root) = open_document("phase22-kestray-live", &markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let origin = editor_rect(&harness);

    // 表外操作列：复制图标与块级源码图标在表格右边外同列上下堆叠，复制无文字。
    {
        let state = &harness.app.rich_editor;
        let laid = state.laid.as_ref().unwrap();
        let block = &laid.blocks[0];
        let copy = block
            .chrome
            .iter()
            .find(|chrome| chrome.kind == ActionKind::TableCopy)
            .expect("table copy chrome");
        let source = block
            .chrome
            .iter()
            .find(|chrome| chrome.kind == ActionKind::MediaSourceToggle)
            .expect("table source chrome");
        assert!(copy.text.is_empty() && source.text.is_empty());
        assert!(
            copy.rect.x >= state.col_w - 0.01,
            "copy icon sits outside the right side of the table/content column: {:?} col_w={}",
            copy.rect,
            state.col_w
        );
        assert!((source.rect.x - copy.rect.x).abs() < 0.01);
        assert!((source.rect.y - (copy.rect.y + copy.rect.height + 4.0)).abs() < 0.01);
    }

    // 1) 表格内文字可原地编辑：点渲染链接文字落光标到 raw 对应偏移，键入写回，撤销还原。
    let link_point = {
        let state = &harness.app.rich_editor;
        let laid = state.laid.as_ref().unwrap();
        let block = &laid.blocks[0];
        let item = block
            .items
            .iter()
            .find_map(|item| match item {
                Item::Link { label, rect, .. } if label == "Kestray" => Some(*rect),
                _ => None,
            })
            .expect("rendered table cell link");
        (
            origin.x + item.x + 2.0,
            origin.y + laid.tops[0] + item.y + item.height * 0.5,
        )
    };
    harness.click_at(link_point);
    harness.settle();
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        assert_eq!(editor.doc_selection().caret.block, block_id);
        assert_eq!(editor.doc_selection().caret.path, PlacePath::Text);
        let raw = &editor.doc.blocks[0];
        let aimio_markdown::document::BlockKind::HtmlBlock { raw } = &raw.kind else {
            panic!("html block");
        };
        let target = raw.find("Kestray</a>").unwrap();
        assert!(
            editor.doc_selection().caret.offset >= target
                && editor.doc_selection().caret.offset <= target + "Kestray".len(),
            "caret offset={} target={target}",
            editor.doc_selection().caret.offset
        );
    }
    harness.type_text("新");
    harness.settle();
    assert_eq!(harness.app.editor.matches('新').count(), 1);
    assert!(harness.app.editor.starts_with("<table>"));
    assert!(harness.app.editor.ends_with("\n\nTail\n"));
    assert!(harness.app.editor.contains("新"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // 1b) 链接之后（`<br>` 分隔、跨行折行）的文字同样可原地编辑。
    let press_point = {
        let origin = editor_rect(&harness);
        let state = &harness.app.rich_editor;
        let laid = state.laid.as_ref().unwrap();
        let block = &laid.blocks[0];
        let (x, baseline_y, size) = block
            .items
            .iter()
            .find_map(|item| match item {
                Item::Text {
                    text,
                    x,
                    baseline_y,
                    font,
                    ..
                } if text.contains("按下快捷键") => Some((*x, *baseline_y, font.size)),
                _ => None,
            })
            .expect("rendered text after link");
        (
            origin.x + x + 2.0,
            origin.y + laid.tops[0] + baseline_y - size * 0.3,
        )
    };
    harness.click_at(press_point);
    harness.settle();
    let press_raw = KESTRAY_TABLE.find("按下快捷键").unwrap();
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        assert_eq!(editor.doc_selection().caret.block, block_id);
        assert_eq!(editor.doc_selection().caret.path, PlacePath::Text);
        assert!(
            editor.doc_selection().caret.offset >= press_raw
                && editor.doc_selection().caret.offset <= press_raw + "按下快捷键".len(),
            "caret offset={} press_raw={press_raw}",
            editor.doc_selection().caret.offset
        );
    }
    harness.type_text("试");
    harness.settle();
    assert!(harness.app.editor.contains("试"));
    assert!(harness.app.editor.starts_with("<table>"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // 2) 表外复制图标：移出内容列到按钮上仍能悬停并复制 TSV。
    let copy_center = {
        let origin = editor_rect(&harness);
        let state = &harness.app.rich_editor;
        let laid = state.laid.as_ref().unwrap();
        let copy = laid.blocks[0]
            .chrome
            .iter()
            .find(|chrome| chrome.kind == ActionKind::TableCopy)
            .unwrap();
        (
            origin.x + copy.rect.x + copy.rect.width * 0.5,
            origin.y + laid.tops[0] + copy.rect.y + copy.rect.height * 0.5,
        )
    };
    harness.move_to(copy_center);
    harness.settle();
    assert_eq!(harness.app.rich_editor.hover, Some(block_id));
    // 列外图标必须真实绘制：画布扩宽到页边留白，按钮中心 16×16 内有深色图标像素（不被列宽裁剪）。
    {
        let snap = harness.snapshot();
        let (w, h) = (snap.width as usize, snap.height as usize);
        let mut dark = 0usize;
        let (cx, cy) = (copy_center.0.round() as i32, copy_center.1.round() as i32);
        for dy in -8..=8 {
            let py = cy + dy;
            if py < 0 || py as usize >= h {
                continue;
            }
            for dx in -8..=8 {
                let px = cx + dx;
                if px < 0 || px as usize >= w {
                    continue;
                }
                let p = snap.pixels[py as usize * w + px as usize];
                let sum = (p & 0xff) + ((p >> 8) & 0xff) + ((p >> 16) & 0xff);
                if sum < 0x180 {
                    dark += 1;
                }
            }
        }
        assert!(
            dark > 8,
            "copy icon draws dark ink outside the content column: {dark}"
        );
    }
    let out = harness.click_at(copy_center);
    harness.settle();
    let copied = out.clipboard.unwrap_or_default();
    assert!(
        copied.contains("Kestray") && copied.contains("按下快捷键"),
        "table copy clipboard: {copied:?}"
    );

    // 3) 表外源码按钮（复制图标正下方）：展开/收起块级 raw。
    let source_center = {
        let origin = editor_rect(&harness);
        let state = &harness.app.rich_editor;
        let laid = state.laid.as_ref().unwrap();
        let source = laid.blocks[0]
            .chrome
            .iter()
            .find(|chrome| chrome.kind == ActionKind::MediaSourceToggle)
            .unwrap();
        (
            origin.x + source.rect.x + source.rect.width * 0.5,
            origin.y + laid.tops[0] + source.rect.y + source.rect.height * 0.5,
        )
    };
    harness.move_to(source_center);
    harness.settle();
    assert_eq!(harness.app.rich_editor.hover, Some(block_id));
    harness.click_at(source_center);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, Some(block_id));
    assert_eq!(
        harness
            .app
            .rich_editor
            .source_media
            .get(&block_id)
            .copied()
            .flatten(),
        None,
        "block-level raw card target"
    );
    assert!(
        harness.app.rich_editor.laid.as_ref().unwrap().blocks[0]
            .text
            .contains(KESTRAY_TABLE),
        "expanded block raw card"
    );
    harness.key(Key::Escape);
    harness.settle();

    // 4) 表格内徽标/头像图片带源码按钮：悬停展开各自 raw `<img>` 标签源码卡并落光标到标签偏移。
    let media = {
        let state = &harness.app.rich_editor;
        let laid = state.laid.as_ref().unwrap();
        let block = &laid.blocks[0];
        let mut items = Vec::new();
        for (index, slot) in block.media.iter().enumerate() {
            if let Some(source) = &slot.source {
                items.push((
                    index,
                    source.clone(),
                    (
                        origin.x + slot.rect.x + slot.rect.width * 0.5,
                        origin.y + laid.tops[0] + slot.rect.y + slot.rect.height * 0.5,
                    ),
                ));
            }
        }
        items
    };
    assert_eq!(
        media.len(),
        2,
        "avatar and badge both expose sources: {media:?}"
    );
    let avatar = media
        .iter()
        .find(|(_, source, _)| source.contains("kestray-64.png"))
        .expect("avatar source");
    let badge = media
        .iter()
        .find(|(_, source, _)| source.contains("img.shields.io"))
        .expect("badge source");
    for (index, tag, _) in [avatar, badge] {
        assert!(
            tag.starts_with("<img "),
            "source is the raw img tag: {tag:?}"
        );
        let center = {
            let origin = editor_rect(&harness);
            let state = &harness.app.rich_editor;
            let laid = state.laid.as_ref().unwrap();
            let slot = &laid.blocks[0].media[*index];
            (
                origin.x + slot.rect.x + slot.rect.width * 0.5,
                origin.y + laid.tops[0] + slot.rect.y + slot.rect.height * 0.5,
            )
        };
        harness.move_to(center);
        harness.settle();
        let toggle = hit_center_for(
            &harness,
            ActionKind::MediaSourceToggle,
            Some(&index.to_string()),
        );
        harness.move_to(toggle);
        harness.settle();
        harness.click_at(toggle);
        harness.settle();
        {
            let state = &harness.app.rich_editor;
            assert_eq!(state.source_open, Some(block_id));
            assert_eq!(
                state.source_media.get(&block_id).copied().flatten(),
                Some(*index as u32)
            );
            let laid = state.laid.as_ref().unwrap();
            let block = &laid.blocks[0];
            assert!(
                block.text.contains(tag.as_str()),
                "image source card shows raw img tag: {:?}",
                block.text
            );
            assert!(
                block.chrome.iter().any(|chrome| {
                    chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == *tag
                }),
                "image source card copies only the img tag"
            );
            let editor = state.editor.as_ref().unwrap();
            assert_eq!(editor.doc_selection().caret.block, block_id);
            let raw = &editor.doc.blocks[0];
            let aimio_markdown::document::BlockKind::HtmlBlock { raw } = &raw.kind else {
                panic!("html block");
            };
            assert_eq!(
                editor.doc_selection().caret.offset,
                raw.find(tag.as_str()).expect("tag offset in raw")
            );
        }
    }

    // 5) 全宽：左右页边对称 38（内侧 24 放表外图标 + 外侧 12 滚动条极限 + 2 保险），不为滚动条单独让位。
    harness.app.config.body_width = aimio_config::BodyWidth::Full;
    harness.settle();
    {
        let margin = aimio_markdown::render::reading::PAGE_MARGIN_X;
        assert!((margin - 38.0).abs() < 0.01);
        let state = &harness.app.rich_editor;
        assert!(
            (state.col_x - margin).abs() < 0.01,
            "full-width left page margin is 38: {}",
            state.col_x
        );
        let laid = state.laid.as_ref().unwrap();
        let copy = laid.blocks[0]
            .chrome
            .iter()
            .find(|chrome| chrome.kind == ActionKind::TableCopy)
            .unwrap();
        assert!(
            copy.rect.x + copy.rect.width <= state.col_w + 24.0 + 0.01,
            "outside icon stays inside right 24 margin: copy={:?} col_w={}",
            copy.rect,
            state.col_w
        );
        // 左右页边对称：列 + 两侧 38 页边 = 整个 pane 宽（不为滚动条单独让位）。
        let window_w = harness.snapshot().width as f32;
        let rail = if harness.app.sidebar_visible(window_w) {
            harness.app.sidebar_width
        } else {
            0.0
        };
        let pane_w = window_w - rail;
        assert!(
            (2.0 * state.col_x + state.col_w - pane_w).abs() < 0.5,
            "full-width column is centered symmetrically: col_x={} col_w={} pane={pane_w}",
            state.col_x,
            state.col_w
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}
