//! Phase-29 M2 标记显隐：源区间 reveal / 固定 pin 与预览/编辑同口径几何。

use std::ops::Range;

use aimio_markdown::document::{BlockId, DocPos, PlacePath, RichDoc, import};
use aimio_markdown::query;
use aimio_markdown::scene::Color;
use aimio_markdown::typeset::{
    DisplayOptions, LaidDoc, LayoutCache, LayoutEnv, MarkVisibility, MarkerTransient, RenderStyle,
    SourceDisplay, UiState,
};

mod common;

use common::{KeyLocalizer, MockText};

fn lay(
    cache: &mut LayoutCache,
    doc: &RichDoc,
    mark_visibility: MarkVisibility,
    display: &SourceDisplay,
    transient: &MarkerTransient,
) -> LaidDoc {
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let text = MockText;
    let codec = common::EmptyCodec;
    let localizer = KeyLocalizer;
    let env = LayoutEnv {
        style: &style,
        text: &text,
        codec: &codec,
        localizer: &localizer,
        width: 800.0,
        options: DisplayOptions {
            editing: true,
            mark_visibility,
            ..Default::default()
        },
        display,
        transient,
        base_path: None,
        scale_factor: 1.0,
    };
    cache.layout(doc, &env, None, &UiState::default())
}

fn slices(source: &str, ranges: &[Range<usize>]) -> Vec<String> {
    ranges
        .iter()
        .map(|range| source[range.clone()].to_owned())
        .collect()
}

fn block_start(doc: &RichDoc, needle: &str) -> (DocPos, usize) {
    for (start, _) in doc.editable_leaves() {
        let Some(text) = doc.text_at(&start) else {
            continue;
        };
        if let Some(at) = text.text.find(needle) {
            return (start, at);
        }
    }
    panic!("position for {needle:?}");
}

fn offset_in(doc: &RichDoc, needle: &str, inner: &str, extra: usize) -> DocPos {
    let (start, at) = block_start(doc, needle);
    let text = &doc.text_at(&start).expect("text").text;
    let inner_at = text[at..].find(inner).expect("inner text");
    DocPos {
        offset: start.offset + at + inner_at + extra,
        ..start
    }
}

#[test]
fn marker_reveal_ranges_cover_inline_and_block_prefixes() {
    let markdown = "# Title\n\nAlpha **bold** [link](https://example.com) `code` omega\n\n- item\n\n- [ ] task\n\n> quote\n\n```rust\nlet x = 1;\n```\n";
    let doc = import(markdown).unwrap();
    let source = doc.export().to_owned();
    let reveal = |caret: DocPos| slices(&source, &query::marker_reveal_ranges(&doc, &caret));

    // 标题 # 前缀只在内容首位置出现；正文中部不显示标记。
    let heading = block_start(&doc, "Title").0;
    assert_eq!(reveal(heading.clone()), vec!["# "]);
    let heading_mid = DocPos {
        offset: 2,
        ..heading
    };
    assert!(reveal(heading_mid).is_empty());

    // 行内：粗体、链接、行内代码各自按元素正文源范围揭示；普通文本无标记。
    assert_eq!(
        reveal(offset_in(&doc, "Alpha bold", "bold", 1)),
        vec!["bold"]
    );
    assert_eq!(
        reveal(offset_in(&doc, "Alpha bold", "link", 1)),
        vec!["link"]
    );
    assert_eq!(
        reveal(offset_in(&doc, "Alpha bold", "code", 1)),
        vec!["code"]
    );
    let plain = offset_in(&doc, "Alpha bold", "Alpha", 1);
    assert!(reveal(plain).is_empty());

    // 块级前缀：列表标记、任务标记、引用 >、代码围栏首行。
    assert_eq!(reveal(block_start(&doc, "item").0), vec!["- "]);
    assert_eq!(reveal(block_start(&doc, "task").0), vec!["- [ ] "]);
    assert_eq!(reveal(block_start(&doc, "quote").0), vec!["> "]);
    assert_eq!(reveal(block_start(&doc, "let x = 1;").0), vec!["```rust"]);

    assert_eq!(
        doc.export(),
        markdown,
        "reveal computation never edits the model"
    );
}

#[test]
fn marker_pins_show_in_hidden_preview_and_match_smart_reveal_geometry() {
    let markdown = "# Title\n\nAlpha **bold** omega\n";
    let doc = import(markdown).unwrap();
    let source = doc.export().to_owned();
    let mut cache = LayoutCache::default();

    let hidden = lay(
        &mut cache,
        &doc,
        MarkVisibility::Hidden,
        &SourceDisplay::EMPTY,
        MarkerTransient::empty(),
    );
    assert_eq!(hidden.blocks[0].text, "Title");
    assert_eq!(hidden.blocks[1].text, "Alpha bold omega");

    // 固定粗体元素源区间：Hidden（预览口径）与编辑页 Smart reveal 结果一致。
    let bold_caret = offset_in(&doc, "Alpha bold", "bold", 1);
    let bold_ranges = query::marker_reveal_ranges(&doc, &bold_caret);
    assert_eq!(slices(&source, &bold_ranges), vec!["bold"]);
    let pinned = SourceDisplay {
        marker_pins: bold_ranges.clone(),
        ..Default::default()
    };
    let hidden_pinned = lay(
        &mut cache,
        &doc,
        MarkVisibility::Hidden,
        &pinned,
        MarkerTransient::empty(),
    );
    let transient = MarkerTransient {
        reveal_ranges: bold_ranges,
    };
    let editing_revealed = lay(
        &mut cache,
        &doc,
        MarkVisibility::Smart,
        &SourceDisplay::EMPTY,
        &transient,
    );
    assert_eq!(hidden_pinned.blocks[1].text, "Alpha **bold** omega");
    assert_eq!(editing_revealed.blocks[1].text, "Alpha **bold** omega");
    assert_eq!(hidden_pinned.blocks[0].text, "Title");
    assert_eq!(editing_revealed.blocks[0].text, "Title");
    assert_eq!(
        hidden_pinned.blocks[1].height.to_bits(),
        editing_revealed.blocks[1].height.to_bits(),
        "fixed pin and transient reveal share the same marker layout geometry"
    );
    assert_eq!(
        hidden_pinned.tops, editing_revealed.tops,
        "preview/edit block tops stay identical under the same visible markers"
    );

    // 固定标题前缀：预览同样显示 `# `。
    let heading = block_start(&doc, "Title").0;
    let heading_pin = SourceDisplay {
        marker_pins: query::marker_reveal_ranges(&doc, &heading),
        ..Default::default()
    };
    let pinned_heading = lay(
        &mut cache,
        &doc,
        MarkVisibility::Hidden,
        &heading_pin,
        MarkerTransient::empty(),
    );
    assert_eq!(pinned_heading.blocks[0].text, "# Title");
    assert_eq!(pinned_heading.blocks[1].text, "Alpha bold omega");

    assert_eq!(doc.export(), markdown);
}

#[test]
fn sub_and_sup_markers_reveal_by_source_range() {
    let markdown = "H~2~O and x^2^\n";
    let doc = import(markdown).unwrap();
    let source = doc.export().to_owned();
    let mut cache = LayoutCache::default();
    let hidden = lay(
        &mut cache,
        &doc,
        MarkVisibility::Hidden,
        &SourceDisplay::EMPTY,
        MarkerTransient::empty(),
    );
    assert_eq!(hidden.blocks[0].text, "H2O and x2");

    let (base, at) = block_start(&doc, "H2O and x2");
    let sub_pos = DocPos {
        offset: base.offset + at + 1,
        ..base.clone()
    };
    let sup_pos = DocPos {
        offset: base.offset + at + 9,
        ..base
    };
    let sub_pin = SourceDisplay {
        marker_pins: query::marker_reveal_ranges(&doc, &sub_pos),
        ..Default::default()
    };
    let sub_laid = lay(
        &mut cache,
        &doc,
        MarkVisibility::Hidden,
        &sub_pin,
        MarkerTransient::empty(),
    );
    assert_eq!(sub_laid.blocks[0].text, "H~2~O and x2");
    let sup_pin = SourceDisplay {
        marker_pins: query::marker_reveal_ranges(&doc, &sup_pos),
        ..Default::default()
    };
    let sup_laid = lay(
        &mut cache,
        &doc,
        MarkVisibility::Hidden,
        &sup_pin,
        MarkerTransient::empty(),
    );
    assert_eq!(sup_laid.blocks[0].text, "H2O and x^2^");
    let shown = lay(
        &mut cache,
        &doc,
        MarkVisibility::Shown,
        &SourceDisplay::EMPTY,
        MarkerTransient::empty(),
    );
    assert_eq!(shown.blocks[0].text, "H~2~O and x^2^");
    assert_eq!(doc.export(), source);
}

#[test]
fn marker_pin_outside_element_range_does_not_show_markers() {
    let doc = import("Alpha **bold** omega\n").unwrap();
    let id: BlockId = doc.blocks[0].id;
    let ranges = query::marker_reveal_ranges(
        &doc,
        &DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 2,
        },
    );
    assert!(ranges.is_empty(), "plain text caret reveals nothing");
    let mut cache = LayoutCache::default();
    let display = SourceDisplay {
        marker_pins: std::iter::once(0..2).collect(),
        ..Default::default()
    };
    let laid = lay(
        &mut cache,
        &doc,
        MarkVisibility::Hidden,
        &display,
        MarkerTransient::empty(),
    );
    assert_eq!(laid.blocks[0].text, "Alpha bold omega");
}
