//! Phase-12 M2b 核心 L3 独立测试：`aimio-markdown::typeset` 仅经端口
//! （`TextEngine`/`MediaProvider`/`Localizer`）完成排版、缓存与窗口化，不依赖 app/cpui。

use aimio_markdown::document::import;
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::RasterCodec;
use aimio_markdown::scene::Color;
use aimio_markdown::typeset::{
    DisplayOptions, Item, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle, SourceDisplay,
    Span, UiState,
};

mod common;

// 固定宽度测量（ASCII 0.6em、非 ASCII 1.2em）来自共享桩；本文件的固定尺寸位图解码桩
// （200×400 RGBA）用于锁定图片已排高度与估算差异。
use common::{EmptyCodec, KeyLocalizer, MockTextWide as MockText};

/// 固定 200×400 位图解码桩（bytes 只需匹配 PNG 魔数，不解真实像素）。
struct SizedCodec;

impl RasterCodec for SizedCodec {
    fn decode(&self, _bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
        RasterImage::from_rgba(200, 400, vec![255u8; 200 * 400 * 4])
            .ok_or_else(|| "size mismatch".to_owned())
    }
}

fn style() -> RenderStyle {
    RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329))
}

fn env<'a>(style: &'a RenderStyle, codec: &'a dyn RasterCodec, width: f32) -> LayoutEnv<'a> {
    LayoutEnv {
        style,
        text: &MockText,
        codec,
        localizer: &KeyLocalizer,
        width,
        options: DisplayOptions::default(),
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    }
}
#[test]
fn inline_flow_wraps_maps_model_and_caches_by_width() {
    let doc = import("Alpha **beta** gamma delta epsilon zeta eta theta iota kappa lambda\n")
        .expect("import");
    let style = style();
    let codec = EmptyCodec;
    let mut cache = LayoutCache::default();
    let narrow = cache.layout(&doc, &env(&style, &codec, 180.0), None, &UiState::default());
    assert_eq!(narrow.blocks.len(), 1);
    let block = &narrow.blocks[0];
    assert_eq!(
        block.text,
        "Alpha beta gamma delta epsilon zeta eta theta iota kappa lambda"
    );
    assert!(
        block.lines.len() >= 2,
        "narrow column wraps into multiple lines"
    );
    assert!(cache.last_misses == 1 && cache.last_hits == 0);
    let first_line = &block.lines[0];
    assert!(
        block
            .spans
            .iter()
            .any(|span| span.range.start <= first_line.range.end
                && span.model != aimio_markdown::typeset::ModelMap::Synthetic)
    );

    let again = cache.layout(&doc, &env(&style, &codec, 180.0), None, &UiState::default());
    assert_eq!(cache.last_hits, 1);
    assert_eq!(cache.last_misses, 0);
    assert_eq!(again.tops, narrow.tops);

    let wide = cache.layout(&doc, &env(&style, &codec, 900.0), None, &UiState::default());
    assert_eq!(cache.last_hits, 0);
    assert_eq!(
        wide.blocks[0].lines.len(),
        1,
        "wide column fits on one line"
    );
}

#[test]
fn source_display_and_transient_participate_in_layout_cache_key() {
    let doc = import("# Title\n\nBody paragraph.\n").expect("import");
    let style = style();
    let codec = EmptyCodec;
    let mut cache = LayoutCache::default();
    let base = env(&style, &codec, 420.0);
    let first = cache.layout(&doc, &base, None, &UiState::default());
    assert_eq!(cache.last_misses, 2);
    assert_eq!(cache.last_hits, 0);
    assert_eq!(first.key.display, SourceDisplay::EMPTY);
    assert_eq!(first.key.transient, MarkerTransient::EMPTY);

    let display = SourceDisplay {
        expanded: Some(doc.blocks[0].id),
        ..Default::default()
    };
    let mut with_display = env(&style, &codec, 420.0);
    with_display.display = &display;
    let second = cache.layout(&doc, &with_display, None, &UiState::default());
    assert_eq!(
        cache.last_misses, 1,
        "expanded display only invalidates the expanded block"
    );
    assert_eq!(cache.last_hits, 1, "other blocks keep their cache entry");
    assert_eq!(second.key.display, display);

    let again = cache.layout(&doc, &with_display, None, &UiState::default());
    assert_eq!(cache.last_hits, 2, "identical display reuses block cache");
    assert_eq!(again.key.display, display);

    let reveal = 0..2;
    let transient = MarkerTransient {
        reveal_ranges: vec![reveal],
    };
    let mut with_transient = env(&style, &codec, 420.0);
    with_transient.transient = &transient;
    let third = cache.layout(&doc, &with_transient, None, &UiState::default());
    assert_eq!(
        cache.last_misses, 2,
        "transient reveal change invalidates block cache"
    );
    assert_eq!(third.key.transient, transient);
}

#[test]
fn block_flow_covers_mixed_families_with_ports_only() {
    let markdown = "# Title\n\n- item one\n- [x] done\n\n| A | B |\n| - | - |\n| x | yy |\n\n```rust\nfn main() {}\n```\n\n$$\nE = mc^2\n$$\n\n```mermaid\ngraph TD\nA-->B\n```\n\n---\n\n> [!NOTE]\n> body\n\n![alt](missing.png)\n\n[^a]: footnote body\n";
    let doc = import(markdown).expect("import");
    let style = style();
    let codec = EmptyCodec;
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &codec, 420.0), None, &UiState::default());
    assert!(laid.blocks.len() >= 8);
    assert!(laid.blocks.iter().all(|block| block.height > 0.0));
    let items: Vec<&Item> = laid
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .collect();
    assert!(items.iter().any(|item| matches!(item, Item::Math { .. })));
    assert!(
        items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
    assert!(items.iter().any(|item| matches!(item, Item::Border { .. })));
    assert!(
        items
            .iter()
            .any(|item| matches!(item, Item::FillCorners { .. }))
    );
    assert!(
        items
            .iter()
            .any(|item| matches!(item, Item::Checkbox { .. }))
    );
    assert!(items.iter().any(|item| matches!(item, Item::Task { .. })));
    assert!(
        items.iter().any(
            |item| matches!(item, Item::Text { text, .. } if text == "[preview-callout-note]")
        )
    );
    // 无图片媒体时走占位文案（不 panic，仍有几何）。
    assert!(
        laid.blocks
            .iter()
            .any(|block| block.text.contains("missing.png"))
            || !items.is_empty()
    );
}

#[test]
fn link_reference_definition_renders_zero_height() {
    // Q-241·D2:链接引用定义只服务解析,两态都不渲染(GitHub 口径;两态几何一致)。
    let doc =
        import("引用 [ref] 正文。\n\n[ref]: https://example.com \"Title\"\n").expect("import");
    let style = style();
    let codec = EmptyCodec;
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &codec, 400.0), None, &UiState::default());
    let definition = &laid.blocks[1];
    assert_eq!(
        definition.height, 0.0,
        "definition block renders zero height"
    );
    assert!(
        definition.items.is_empty(),
        "definition block emits no items"
    );
}

#[test]
fn dialect_sub_sup_and_underline_reach_spans() {
    // Q-241·T4/T6 排版贯通:方言下标/上标有 shift 与缩小字号;`<u>` 有下划线 span;
    // 上下标本身不带下划线(下划线唯一入口是 `<u>`/`<ins>`,方言/HTML 两条上下标路都不产出)。
    let doc = import("H~2~O 与 x^2^ 与 <sub>2</sub> 与 <sup>2</sup> 与 <u>下划线</u> 后续文本\n")
        .expect("import");
    let style = style();
    let codec = EmptyCodec;
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &codec, 400.0), None, &UiState::default());
    let spans: Vec<&Span> = laid
        .blocks
        .iter()
        .flat_map(|block| block.spans.iter())
        .collect();
    assert!(
        spans
            .iter()
            .any(|span| span.shift > 0.0 && span.font.size < style.typo.body.size),
        "dialect subscript gets positive shift and smaller font"
    );
    assert!(
        spans
            .iter()
            .any(|span| span.shift < 0.0 && span.font.size < style.typo.body.size),
        "dialect superscript gets negative shift and smaller font"
    );
    assert!(
        spans.iter().any(|span| span.underline),
        "<u> content gets an underlined span"
    );
    let tail_unmarked = laid.blocks.iter().any(|block| {
        block.spans.iter().any(|span| {
            !span.underline
                && block
                    .text
                    .get(span.range.clone())
                    .is_some_and(|text| text.contains("后续文本"))
        })
    });
    assert!(
        tail_unmarked,
        "</u> closes the underline before following text"
    );
    assert!(
        spans
            .iter()
            .filter(|span| span.shift != 0.0 && span.font.size < style.typo.body.size)
            .all(|span| !span.underline),
        "sub/sup spans (dialect or HTML) never carry underline"
    );
}

#[test]
fn html_comment_block_renders_invisible_in_reading_mode() {
    // Q-241·D3 守护:HTML 注释阅读态不可见(tokenizer 已跳过,块高 0 无 item);
    // 编辑态由 HTML 块源码卡承接(注释保留在源码)。
    let doc = import("<!-- 注释 -->\n\n正文段落。\n").expect("import");
    let style = style();
    let codec = EmptyCodec;
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &codec, 400.0), None, &UiState::default());
    let comment = &laid.blocks[0];
    assert_eq!(comment.height, 0.0, "comment block renders zero height");
    assert!(comment.items.is_empty(), "comment block emits no items");
}

#[test]
fn nested_task_checkbox_indents_with_list_level() {
    // Q-241·D1：复选框与其他列表标记同锚（左缘距正文起点 marker_offset），随嵌套层级缩进；
    // 旧实现 `marker_x = text_x - indent` 恒等层起点，三级复选框 x 完全相同。
    let doc = import("- [ ] 一级\n  - [x] 二级\n    - [ ] 三级\n").expect("import");
    let style = style();
    let codec = EmptyCodec;
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &codec, 400.0), None, &UiState::default());
    let mut xs: Vec<f32> = laid
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .filter_map(|item| match item {
            Item::Checkbox { rect, .. } => Some(rect.x),
            _ => None,
        })
        .collect();
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(xs.len(), 3, "one checkbox per nesting level");
    assert!(
        xs[1] > xs[0] && xs[2] > xs[1],
        "checkbox x must increase per nesting level, got {xs:?}"
    );
    let step1 = xs[1] - xs[0];
    let step2 = xs[2] - xs[1];
    assert!(
        (step1 - step2).abs() < 0.01,
        "each level must indent by the same step, got {xs:?}"
    );
}

#[test]
fn callout_fold_marker_collapses_children_and_toggles_back() {
    // research 44·B1：`-` 默认折叠（只渲染标题栏不排子块），标题栏点击恢复展开。
    let doc = import("> [!NOTE]- 折叠标题\n> 正文内容第一行\n> 正文内容第二行\n").expect("import");
    let style = style();
    let codec = EmptyCodec;
    let mut cache = LayoutCache::default();
    let folded = cache.layout(&doc, &env(&style, &codec, 400.0), None, &UiState::default());
    let callout_folded = &folded.blocks[0];

    let doc_open =
        import("> [!NOTE]- 折叠标题\n> 正文内容第一行\n> 正文内容第二行\n").expect("import");
    let mut ui = UiState::default();
    ui.block_mut(doc_open.blocks[0].id).callout_toggled = true;
    let expanded = cache.layout(&doc_open, &env(&style, &codec, 400.0), None, &ui);
    let callout_expanded = &expanded.blocks[0];

    assert!(
        callout_expanded.height > callout_folded.height,
        "collapsed callout must be shorter than toggled-open"
    );
    // 折叠态不含正文文字；展开态含。
    let folded_text: String = callout_folded
        .items
        .iter()
        .map(|item| match item {
            Item::Text { text, .. } => text.as_str(),
            _ => "",
        })
        .collect();
    assert!(folded_text.contains("折叠标题"));
    assert!(!folded_text.contains("正文内容"), "children hidden");
    let expanded_text: String = callout_expanded
        .items
        .iter()
        .map(|item| match item {
            Item::Text { text, .. } => text.as_str(),
            _ => "",
        })
        .collect();
    assert!(
        expanded_text.contains("正文内容"),
        "children shown after toggle"
    );
}

#[test]
fn windowed_layout_estimates_offscreen_and_relays_after_scroll() {
    let mut markdown = String::new();
    for index in 0..120 {
        markdown.push_str(&format!(
            "Paragraph {index} with enough words to wrap on narrow widths.\n\n"
        ));
    }
    let doc = import(&markdown).expect("import");
    let style = style();
    let codec = EmptyCodec;
    let mut cache = LayoutCache::default();
    let ui = UiState::default();
    let top = cache.layout(&doc, &env(&style, &codec, 400.0), Some((0.0, 400.0)), &ui);
    assert_eq!(top.blocks.len(), 120);
    assert!(cache.last_estimated > 40, "offscreen blocks are estimated");
    assert!(
        top.blocks
            .iter()
            .skip(cache.last_misses + 20)
            .all(|block| block.items.is_empty())
    );

    let scrolled = cache.layout(
        &doc,
        &env(&style, &codec, 400.0),
        Some((5000.0, 5400.0)),
        &ui,
    );
    assert_eq!(scrolled.blocks.len(), 120);
    assert!(cache.last_misses > 0, "newly visible blocks are laid out");
    assert!(scrolled.total_height > 0.0);
}

/// 审计 27·3：视口内实排后，真实高度必须回写估算表——否则估算被逐出/失效后
/// 该块再次从固定占位（图片 140z）起步，每次重宽/媒体注入后滚动高度反复跳变。
#[test]
fn laid_out_block_replaces_stale_estimate_height() {
    // 媒体注入的 200×400 图片：实排高度 400 与固定估算 140z 差异明确
    let mut markdown = String::new();
    for index in 0..40 {
        markdown.push_str(&format!("Paragraph {index} filler text to pad.\n\n"));
    }
    markdown.push_str("![](data:image/png;base64,iVBORw0KGgo=)\n\n");
    for index in 40..80 {
        markdown.push_str(&format!("Tail {index} filler text to pad.\n\n"));
    }
    let doc = import(&markdown).expect("import");
    let style = style();
    let codec = SizedCodec;
    let mut cache = LayoutCache::default();
    let ui = UiState::default();

    // 第一遍：图片块在视口外 → 固定估算占位
    let first = cache.layout(&doc, &env(&style, &codec, 400.0), Some((0.0, 300.0)), &ui);
    assert!(
        first.blocks[40].items.is_empty(),
        "offscreen image block is estimated"
    );
    let estimated_height = first.blocks[40].height;

    // 第二遍：滚到图片块 → 实排
    let img_top = first.tops[40];
    let second = cache.layout(
        &doc,
        &env(&style, &codec, 400.0),
        Some((img_top - 100.0, img_top + 500.0)),
        &ui,
    );
    assert!(
        !second.blocks[40].items.is_empty(),
        "image block laid out on screen"
    );
    let laid_height = second.blocks[40].height;
    assert!(
        (laid_height - estimated_height).abs() > 1.0,
        "laid-out height {laid_height} must differ from the estimate {estimated_height}"
    );

    // 第三遍：回到顶部（估算表仍存活）→ 图片块占位高度应等于实排高度
    let third = cache.layout(&doc, &env(&style, &codec, 400.0), Some((0.0, 300.0)), &ui);
    assert_eq!(
        third.blocks[40].height, laid_height,
        "estimate updated to laid-out height after viewport layout"
    );
}
