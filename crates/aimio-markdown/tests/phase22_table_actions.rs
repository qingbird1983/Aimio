//! Phase-22 表外操作列与 HTML 表格原地编辑：
//! 所有表格复制图标移到表格右上边外（纯图标）；HTML 表格源码按钮在复制图标正下方同列堆叠；
//! 表外按钮可悬停命中；HTML 表格文字（含嵌套标签/链接/实体）映射整块 raw 可直接落光标。

use aimio_markdown::document::{BlockKind, DocPos, PlacePath, import};
use aimio_markdown::query;
use aimio_markdown::scene::{ActionKind, HitPayload, IconName, Point};
use aimio_markdown::typeset::{Item, ModelMap, UiState};

mod common;

use common::MockText;

const KESTRAY: &str = r#"<table>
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

fn table_border(block: &aimio_markdown::typeset::LaidBlock) -> aimio_markdown::scene::Rect {
    block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("table border")
}

fn chrome(
    block: &aimio_markdown::typeset::LaidBlock,
    kind: ActionKind,
) -> &aimio_markdown::typeset::BlockChrome {
    block
        .chrome
        .iter()
        .find(|chrome| chrome.kind == kind)
        .unwrap_or_else(|| panic!("chrome {kind:?} missing"))
}

#[test]
fn html_table_copy_and_source_icons_stack_outside_right_and_hover_beyond_column() {
    let doc = import(&format!("{KESTRAY}\n\nTail\n")).unwrap();
    let id = doc.blocks[0].id;
    let laid = common::lay(&doc, 700.0, true, &UiState::default());
    let block = &laid.blocks[0];
    let border = table_border(block);
    let copy = chrome(block, ActionKind::TableCopy);
    assert!(
        copy.text.is_empty(),
        "table copy button is icon-only: {:?}",
        copy.text
    );
    assert_eq!(copy.icon, IconName::Copy);
    assert!((copy.rect.width - 24.0).abs() < 0.01 && (copy.rect.height - 24.0).abs() < 0.01);
    assert!(
        copy.rect.x >= border.x + border.width && copy.rect.x >= 700.0,
        "copy icon sits outside the table right edge: copy={:?} border={border:?}",
        copy.rect
    );
    // 贴表右缘：24 宽按钮正好占满列右 24px 页边（图标盒内缩 4 自带视觉间距）。
    assert!((copy.rect.x - (border.x + border.width)).abs() < 0.01);
    assert!(
        copy.rect.x + copy.rect.width <= 700.0 + 24.0 + 0.01,
        "copy button fits the right 24px page margin: {:?}",
        copy.rect
    );
    assert!(copy.rect.y >= 0.0 && copy.rect.y <= border.y + 4.0);
    assert!(
        copy.icon_rect.x >= copy.rect.x
            && copy.icon_rect.x + copy.icon_rect.width <= copy.rect.x + copy.rect.width
    );

    // HTML 表格块级源码按钮与复制图标同列、正下方堆叠，同样纯图标。
    let source = chrome(block, ActionKind::MediaSourceToggle);
    assert!(source.text.is_empty());
    assert!((source.rect.x - copy.rect.x).abs() < 0.01);
    assert!(
        (source.rect.y - (copy.rect.y + copy.rect.height + 4.0)).abs() < 0.01,
        "source button stacks below copy: copy={:?} source={:?}",
        copy.rect,
        source.rect
    );

    // 悬停态场景：表外复制/源码动作与无障碍名都在，复制载荷为 TSV。
    let hovered = UiState {
        block_hover: Some(id),
        ..Default::default()
    };
    let laid_hover = common::lay(&doc, 700.0, true, &hovered);
    let scene = common::scene_of(&laid_hover, &hovered);
    let copy_hit = scene
        .hits
        .iter()
        .find(|hit| matches!(&hit.payload, HitPayload::Action { kind: ActionKind::TableCopy, scope, .. } if *scope == id))
        .expect("table copy hit");
    assert_eq!(copy_hit.rect, copy.rect);
    let payload = match &copy_hit.payload {
        HitPayload::Action { payload, .. } => payload.clone(),
        _ => unreachable!(),
    };
    assert!(
        payload.contains("Kestray") && payload.contains('\t'),
        "TSV payload: {payload:?}"
    );
    assert!(
        scene
            .a11y
            .iter()
            .any(|node| node.name == "[preview-table-copy]")
    );
    assert!(
        scene
            .a11y
            .iter()
            .any(|node| node.name == "[richtext-media-source-open]")
    );

    // 编辑页悬停查询接受内容列右侧（含表外按钮列）与表外按钮范围。
    let top = laid.tops[0];
    let copy_center = Point::new(
        copy.rect.x + copy.rect.width * 0.5,
        top + copy.rect.y + copy.rect.height * 0.5,
    );
    assert_eq!(
        query::interactive_block_at_editing(&laid, &doc, copy_center, 700.0),
        Some(id)
    );
    let source_center = Point::new(
        source.rect.x + source.rect.width * 0.5,
        top + source.rect.y + source.rect.height * 0.5,
    );
    assert_eq!(
        query::interactive_block_at_editing(&laid, &doc, source_center, 700.0),
        Some(id)
    );

    // 阅读态：无块级源码按钮，但复制图标仍在表外右侧，且悬停/命中可用（HTML 表格阅读态可复制）。
    let reading = common::lay(&doc, 700.0, false, &UiState::default());
    let read_block = &reading.blocks[0];
    let read_copy = chrome(read_block, ActionKind::TableCopy);
    assert!(read_copy.text.is_empty() && read_copy.rect.x >= 700.0);
    assert!(
        read_block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceToggle),
        "reading HTML table shares the block source toggle"
    );
    let read_center = Point::new(
        read_copy.rect.x + read_copy.rect.width * 0.5,
        reading.tops[0] + read_copy.rect.y + read_copy.rect.height * 0.5,
    );
    assert_eq!(
        query::interactive_block_at(&reading, &doc, read_center, 700.0),
        Some(id),
        "reading hover accepts the copy icon outside the content column"
    );
}

#[test]
fn gfm_table_copy_icon_moves_outside_right_and_reading_hover_works() {
    let markdown = "| 场景 | 值 |\n| --- | --- |\n| a | 1 |\n";
    let doc = import(markdown).unwrap();
    let id = doc.blocks[0].id;
    let laid = common::lay(&doc, 700.0, false, &UiState::default());
    let block = &laid.blocks[0];
    let border = table_border(block);
    let copy = chrome(block, ActionKind::TableCopy);
    assert!(copy.text.is_empty());
    assert_eq!(copy.icon, IconName::Copy);
    assert!(
        (copy.rect.x - (border.x + border.width)).abs() < 0.01 && copy.rect.x >= 700.0,
        "GFM table copy icon sits outside the table right edge: copy={:?} border={border:?}",
        copy.rect
    );
    assert!(
        block
            .chrome
            .iter()
            .all(|chrome| chrome.kind != ActionKind::MediaSourceToggle)
    );

    let center = Point::new(
        copy.rect.x + copy.rect.width * 0.5,
        laid.tops[0] + copy.rect.y + copy.rect.height * 0.5,
    );
    assert_eq!(
        query::interactive_block_at(&laid, &doc, center, 700.0),
        Some(id)
    );

    let hovered = UiState {
        block_hover: Some(id),
        ..Default::default()
    };
    let scene = common::scene_of(&common::lay(&doc, 700.0, false, &hovered), &hovered);
    assert!(scene.hits.iter().any(|hit| matches!(
        &hit.payload,
        HitPayload::Action { kind: ActionKind::TableCopy, scope, payload }
            if *scope == id && payload.contains("场景\t值")
    )));

    let mut copied = UiState::default();
    copied.block_mut(id).copied = true;
    let copied_layout = common::lay(&doc, 700.0, false, &copied);
    let copied_chrome = chrome(&copied_layout.blocks[0], ActionKind::TableCopy);
    assert_eq!(copied_chrome.icon, IconName::Check);
    let scene = common::scene_of(&copied_layout, &copied);
    assert!(
        scene
            .a11y
            .iter()
            .any(|node| node.name == "[preview-table-copied]"),
        "copied feedback keeps a11y label"
    );
}

#[test]
fn html_table_cell_text_maps_to_raw_through_nested_links_and_entities() {
    let raw = r#"<table><tr><td><strong>支持 &amp; <a href="https://e.com/x">Kestray</a></strong> 尾巴</td></tr></table>"#;
    let doc = import(&format!("{raw}\n\nTail\n")).unwrap();
    let id = doc.blocks[0].id;
    assert!(matches!(&doc.blocks[0].kind, BlockKind::HtmlBlock { .. }));
    let laid = common::lay(&doc, 700.0, true, &UiState::default());
    let block = &laid.blocks[0];
    assert!(block.lines.iter().any(|line| line.html_table));
    let k_target = raw.find("Kestray</a>").expect("link text raw offset");
    assert!(
        block.spans.iter().any(|span| matches!(
            &span.model,
            ModelMap::Consecutive(pos)
                if pos.block == id && pos.path == PlacePath::Text && pos.offset == k_target
        ) && &block.text[span.range.clone()] == "Kestray"),
        "link text span maps to raw offset {k_target}"
    );

    // 嵌套链接文字：raw 偏移 → 展示光标 → 点击命中回同一 raw 区域。
    let link_pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: k_target,
    };
    let caret = query::caret_rect(&laid, &MockText, &link_pos).expect("link text caret rect");
    let hit = query::caret::hit_editable_pos(
        &laid,
        &doc,
        &MockText,
        Point::new(caret.x + 2.0, caret.y + caret.height * 0.5),
    )
    .expect("table link text is directly editable");
    assert_eq!(hit.block, id);
    assert_eq!(hit.path, PlacePath::Text);
    assert!(hit.offset >= k_target && hit.offset <= k_target + "Kestray".len());

    // 实体后的文字仍精确定位到 raw 字节（`&amp;` 解码不漂移后续偏移）。
    let tail_target = raw.find('尾').expect("tail raw offset");
    let tail_pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: tail_target,
    };
    let tail_caret = query::caret_rect(&laid, &MockText, &tail_pos).expect("tail caret rect");
    let tail_hit = query::caret::hit_editable_pos(
        &laid,
        &doc,
        &MockText,
        Point::new(tail_caret.x + 2.0, tail_caret.y + tail_caret.height * 0.5),
    )
    .expect("tail text editable");
    assert_eq!(tail_hit.block, id);
    assert_eq!(tail_hit.path, PlacePath::Text);
    assert!(
        tail_hit.offset >= tail_target && tail_hit.offset <= tail_target + '尾'.len_utf8(),
        "tail hit offset={} target={tail_target}",
        tail_hit.offset
    );

    // 渲染 HTML 段落（非表格）仍保持不可落光标，表格文字可编辑不回潮成全页可编辑。
    let pdoc = import("<p>普通 <strong>HTML</strong> 文字</p>\n").unwrap();
    let plaid = common::lay(&pdoc, 700.0, true, &UiState::default());
    let pblock = &plaid.blocks[0];
    let pitem = pblock
        .items
        .iter()
        .find_map(|item| match item {
            Item::Text {
                text,
                x,
                baseline_y,
                font,
                ..
            } if text.contains("HTML") => Some(Point::new(
                *x + 2.0,
                plaid.tops[0] + *baseline_y - font.size * 0.3,
            )),
            _ => None,
        })
        .expect("rendered paragraph text");
    assert!(
        query::caret::hit_editable_pos(&plaid, &pdoc, &MockText, pitem).is_none(),
        "non-table rendered HTML text stays non-editable"
    );
}

#[test]
fn html_table_br_separated_text_keeps_raw_mapping_across_wrapped_lines() {
    let doc = import(&format!("{KESTRAY}\n\nTail\n")).unwrap();
    let id = doc.blocks[0].id;
    let laid = common::lay(&doc, 700.0, true, &UiState::default());
    let block = &laid.blocks[0];
    let press = KESTRAY.find("按下快捷键").expect("raw press offset");
    // `<br>` 分隔的正文跨行折行后，整段 span 仍映射 raw（合成 `<br>` 空格不得让后续文字退化 Synthetic）。
    let span = block
        .spans
        .iter()
        .find(|span| block.text[span.range.clone()].contains("按下快捷键"))
        .expect("press text span");
    assert_eq!(
        span.model,
        ModelMap::Consecutive(DocPos {
            block: id,
            path: PlacePath::Text,
            offset: press,
        }),
        "br-separated wrapped span maps to raw offset {press}"
    );
    assert!(
        block
            .lines
            .iter()
            .filter(|line| line.html_table)
            .any(|line| line.range.start <= span.range.start && span.range.start < line.range.end)
            && block
                .lines
                .iter()
                .filter(|line| line.html_table)
                .any(|line| line.range.start < span.range.end && span.range.end <= line.range.end),
        "span crosses wrapped html_table lines"
    );

    // 点击渲染的链接后正文（分两行）可落光标到 raw 的「按下」附近。
    let point = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Text {
                text,
                x,
                baseline_y,
                font,
                ..
            } if text.contains("按下快捷键") => Some(Point::new(
                *x + 2.0,
                laid.tops[0] + *baseline_y - font.size * 0.3,
            )),
            _ => None,
        })
        .expect("rendered press text");
    let hit = query::caret::hit_editable_pos(&laid, &doc, &MockText, point)
        .expect("text after link/br is directly editable");
    assert_eq!(hit.block, id);
    assert_eq!(hit.path, PlacePath::Text);
    assert!(
        hit.offset >= press && hit.offset <= press + "按下快捷键".len(),
        "hit offset={} press={press}",
        hit.offset
    );

    // 表外操作列溢出量供绘制画布扩展（列宽 700，复制/源码图标在列右缘外）。
    let copy = chrome(block, ActionKind::TableCopy);
    let overhang = laid.chrome_overhang(700.0);
    assert!(
        (overhang - (copy.rect.x + copy.rect.width - 700.0)).abs() < 0.01 && overhang > 0.0,
        "overhang={overhang} copy={:?}",
        copy.rect
    );
}
