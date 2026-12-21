//! Phase-12 M4b 核心编辑排版回归：展示投影、叶级几何/绘制项（代码卡/表格/callout/脚注/列表/
//! 源码框/图片状态）与 `Scene` 覆盖层/裁剪顺序。全部零 UI，只用端口 mock。

use std::collections::HashSet;
use std::rc::Rc;

use aimio_markdown::document::import;
use aimio_markdown::edit::image::ImageLayoutKind;
use aimio_markdown::edit::scene::{BlockOverlays, SearchMark};
use aimio_markdown::edit::{
    self, DisplayKind, EditEnv, EditLayout, ImageVisual, MarkVisibility, Marker, SourceKind,
    resolve_visual,
};
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaHandle, MediaProvider,
    TextEngine,
};
use aimio_markdown::scene::{Color, DrawOp, FontMetrics, FontSpec, IconName as CoreIcon};
use aimio_markdown::typeset::{Item, RenderStyle};

struct MockText;

impl TextEngine for MockText {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        let unit = font.size * 0.6;
        text.chars()
            .map(|ch| if ch.is_ascii() { unit } else { unit * 2.0 })
            .sum()
    }

    fn metrics(&self, font: &FontSpec) -> FontMetrics {
        FontMetrics {
            ascent: font.size * 0.8,
            descent: font.size * 0.2,
            line_gap: 0.0,
            x_height: font.size * 0.5,
            cap_height: font.size * 0.7,
            cell: font.size * 0.6,
        }
    }
}

struct MockMedia;

impl MediaProvider for MockMedia {
    fn load_image(&self, _request: &ImageRequest<'_>) -> Option<ImageAsset> {
        Some(ImageAsset {
            handle: MediaHandle::new(Rc::new(1u32)),
            width: 200.0,
            height: 100.0,
        })
    }

    fn image_error(&self, _request: &ImageRequest<'_>) -> Option<String> {
        None
    }

    fn layout_math(
        &self,
        _source: &str,
        _display: bool,
        _size: f32,
        _color: Color,
    ) -> Option<MathAsset> {
        Some(MathAsset {
            handle: MediaHandle::new(Rc::new(7u32)),
            width: 40.0,
            ascent: 12.0,
            descent: 4.0,
        })
    }

    fn layout_mermaid(
        &self,
        _source: &str,
        _width: f32,
        _background: Color,
        _dark: bool,
    ) -> Result<DiagramAsset, String> {
        Ok(DiagramAsset {
            handle: MediaHandle::new(Rc::new(9u32)),
            width: 80.0,
            height: 40.0,
        })
    }
}

struct Keys;

impl Localizer for Keys {
    fn text(&self, key: &str) -> String {
        match key {
            "richtext-image-remote" => "remote-image".to_owned(),
            "richtext-image-failed" => "failed-image".to_owned(),
            "preview-image-loading" => "loading".to_owned(),
            "preview-callout-tip" => "Tip".to_owned(),
            _ => format!("[{key}]"),
        }
    }
}

fn style() -> RenderStyle {
    RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329))
}

fn build(markdown: &str, width: f32) -> (EditLayout, RenderStyle) {
    let doc = import(markdown).expect("import");
    let style = style();
    let blocks = edit::collect_display(&doc, &HashSet::new(), &Keys);
    let mut layout = EditLayout::default();
    layout.replace_blocks(blocks);
    let env = EditEnv {
        style: &style,
        engine: &MockText,
        media: &MockMedia,
        localizer: &Keys,
        col_x: 40.0,
        width,
        scale_factor: 1.0,
        base_path: None,
        mark_visibility: MarkVisibility::Hidden,
    };
    let mut hscroll = std::collections::HashMap::new();
    layout.ensure(
        &env,
        doc.source.len(),
        (0.0, 2000.0),
        None,
        None,
        0,
        &mut hscroll,
    );
    (layout, style)
}

fn pre_texts(layout: &edit::BlockLayout) -> Vec<&str> {
    layout
        .pre_items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn texts(layout: &edit::BlockLayout) -> Vec<&str> {
    layout
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn lists_callouts_footnotes_and_divider_geometry() {
    let markdown = "1. 有序项\n\n- 项目\n  - 子项\n\n- [x] 完成\n- [ ] 待办\n\n> 引用\n\n> [!TIP] 提示\n> callout 正文\n\n正文[^a]与[^a]。\n\n[^a]: 脚注。\n\n---\n";
    let (layout, style) = build(markdown, 480.0);
    let blocks = &layout.blocks;
    assert!(
        blocks.iter().any(
            |block| matches!(&block.marker, Some(Marker::Number { label, .. }) if label == "1.")
        ),
        "ordered list label rendered as 1."
    );
    let bullets: Vec<usize> = blocks
        .iter()
        .filter_map(|block| match &block.marker {
            Some(Marker::Bullet { depth }) => Some(*depth),
            _ => None,
        })
        .collect();
    assert!(
        bullets.contains(&1) && bullets.contains(&2),
        "nested bullet depths: {bullets:?}"
    );
    let tasks: Vec<bool> = blocks
        .iter()
        .filter_map(|block| match &block.marker {
            Some(Marker::Task { checked, .. }) => Some(*checked),
            _ => None,
        })
        .collect();
    assert_eq!(tasks, vec![true, false]);
    let done = blocks
        .iter()
        .find(|block| block.marker.is_some() && block.task_done)
        .expect("checked task");
    assert!(done.text.contains("完成"));
    let done_layout = &layout.cache.get(&done.key).expect("done layout").layout;
    assert!(
        done_layout
            .pre_items
            .iter()
            .any(|item| matches!(item, Item::Checkbox { checked: true, .. })),
        "task checkbox item"
    );
    assert!(
        done_layout
            .items
            .iter()
            .any(|item| matches!(item, Item::Fill { .. })),
        "checked task text carries strike line item"
    );

    // 普通引用竖线贯穿引用块。
    let quote = blocks
        .iter()
        .find(|block| block.quote_depth > 0 && block.callout.is_none())
        .expect("quote block");
    assert_eq!(quote.quotes.len(), 1);
    let quote_layout = &layout.cache.get(&quote.key).expect("quote layout").layout;
    let bar = layout
        .quote_bars
        .iter()
        .find(|bar| bar.depth == 0)
        .expect("quote bar");
    assert!(bar.h >= quote_layout.height - 0.01);

    // callout 卡片：标题头 + 子块 + 上下 16z 内边距，类型图标进入场景。
    let head = blocks
        .iter()
        .find(|block| block.kind == DisplayKind::CalloutHead)
        .expect("callout head");
    assert_eq!(head.text, "提示");
    assert!(head.callout.is_some());
    let card = layout.callouts.first().expect("callout card");
    assert_eq!(card.kind, aimio_markdown::document::CalloutKind::Tip);
    let head_layout = &layout.cache.get(&head.key).expect("head layout").layout;
    let body = blocks
        .iter()
        .find(|block| block.kind == DisplayKind::Paragraph && block.text == "callout 正文")
        .expect("callout body");
    let body_layout = &layout.cache.get(&body.key).expect("body layout").layout;
    let z = 16.0 / 16.0;
    let expected =
        16.0 * z + head_layout.height + style.typo.block_gap + body_layout.height + 16.0 * z;
    assert!(
        (card.h - expected).abs() < 0.01,
        "callout h {} vs {expected}",
        card.h
    );

    // 脚注：正文上标编号样式 span + 定义头回链文本 + link 色。
    let para = blocks
        .iter()
        .find(|block| block.kind == DisplayKind::Paragraph && block.text.starts_with("正文"))
        .expect("footnote paragraph");
    let para_layout = &layout.cache.get(&para.key).expect("para layout").layout;
    let refs: Vec<_> = para_layout
        .spans
        .iter()
        .filter(|span| span.object_text.as_deref() == Some("1"))
        .collect();
    assert_eq!(
        refs.len(),
        2,
        "both footnote references render superscript numbers"
    );
    for sup in refs {
        assert!((sup.shift + 0.35 * 16.0).abs() < 0.01);
        assert!((sup.font.size - 16.0 * 0.72).abs() < 0.01);
    }
    let foot = blocks
        .iter()
        .find(|block| block.kind == DisplayKind::FootnoteHead)
        .expect("footnote head");
    assert_eq!(foot.text, "1↩↩");
    let foot_layout = &layout.cache.get(&foot.key).expect("footnote layout").layout;
    assert!((foot_layout.font_size - 12.0).abs() < 0.01);
    assert!(foot_layout.content_h > 0.0);

    // 分隔线：固定 25z 高，内容居中（top_pad 12.5z），绘制项为一条 divider 细线。
    let divider = blocks
        .iter()
        .find(|block| block.kind == DisplayKind::ThematicBreak)
        .expect("divider");
    let divider_layout = &layout
        .cache
        .get(&divider.key)
        .expect("divider layout")
        .layout;
    assert!((divider_layout.height - 25.0).abs() < 0.01);
    assert!((divider_layout.top_pad - 12.5).abs() < 0.01);
    assert!(
        divider_layout.pre_items.iter().any(
            |item| matches!(item, Item::Fill { rect, .. } if (rect.height - 1.0).abs() < 0.01)
        )
    );
}

#[test]
fn code_card_buttons_numbers_and_copied_feedback() {
    let markdown = "```rust\nfn main() {}\nprintln!(\"x\");\n```\n";
    let doc = import(markdown).expect("import");
    let style = style();
    let blocks = edit::collect_display(&doc, &HashSet::new(), &Keys);
    let code_id = blocks[0].own_id;
    let mut layout = EditLayout::default();
    layout.replace_blocks(blocks);
    let env = EditEnv {
        style: &style,
        engine: &MockText,
        media: &MockMedia,
        localizer: &Keys,
        col_x: 0.0,
        width: 420.0,
        scale_factor: 1.0,
        base_path: None,
        mark_visibility: MarkVisibility::Hidden,
    };
    let mut hscroll = std::collections::HashMap::new();
    layout.ensure(
        &env,
        doc.source.len(),
        (0.0, 1000.0),
        None,
        None,
        100,
        &mut hscroll,
    );
    let block_key = layout.blocks[0].key;
    assert_eq!(layout.blocks[0].kind, DisplayKind::Code);
    let layout_code = &layout.cache.get(&block_key).expect("code layout").layout;
    assert!(layout_code.card);
    assert!(
        layout_code.code_numbers,
        "two source lines show gutter numbers"
    );
    let pill = layout_code.chrome_pill.expect("language pill");
    let copy = layout_code.chrome_copy.expect("copy button always present");
    assert!(pill.x < copy.x, "pill left, copy right in header");
    let pre = &layout_code.pre_items;
    assert!(
        pre_texts(layout_code)
            .iter()
            .any(|text| (*text).eq_ignore_ascii_case("rust"))
    );
    assert!(pre_texts(layout_code).contains(&"1"));
    assert!(pre_texts(layout_code).contains(&"2"));
    assert!(pre.iter().any(|item| matches!(
        item,
        Item::Icon {
            name: CoreIcon::Copy,
            ..
        }
    )));
    let second_line = layout_code
        .lines
        .iter()
        .find(|line| line.source_line == 1)
        .expect("second source line");
    assert!(second_line.top > 0.0, "line top advances by line height");

    // 复制反馈期：缓存失效重排，复制图标切 Check + 成功底色。
    layout.ensure(
        &env,
        doc.source.len(),
        (0.0, 1000.0),
        None,
        Some((code_id, 1500)),
        200,
        &mut hscroll,
    );
    let cached = layout.cache.get(&block_key).expect("cached");
    assert!(cached.copied);
    let pre = &cached.layout.pre_items;
    assert!(pre.iter().any(|item| matches!(
        item,
        Item::Icon {
            name: CoreIcon::Check,
            ..
        }
    )));
    assert!(pre.iter().any(|item| matches!(
        item,
        Item::Fill { color, .. } if *color == style.colors.code_copied_fill
    )));
    // 过期后回到 Copy。
    layout.ensure(
        &env,
        doc.source.len(),
        (0.0, 1000.0),
        None,
        Some((code_id, 1500)),
        2000,
        &mut hscroll,
    );
    let cached = layout.cache.get(&block_key).expect("cached");
    assert!(!cached.copied);
    assert!(cached.layout.pre_items.iter().any(|item| matches!(
        item,
        Item::Icon {
            name: CoreIcon::Copy,
            ..
        }
    )));
}

#[test]
fn table_columns_equal_rows_and_scroll_clamp() {
    let markdown = "| 左 | 中 | 右 |\n| :-- | :-: | --: |\n| a | bb | c |\n| longer | x | y |\n";
    let (layout, style) = build(markdown, 420.0);
    let id = layout
        .blocks
        .iter()
        .find_map(|block| block.table.as_ref().map(|_| block.own_id))
        .expect("table id");
    let table = layout.tables.get(&id).expect("table geometry").clone();
    let spec = style.typo.table;
    assert_eq!(table.cols, 3);
    assert_eq!(table.row_tops.len(), 3);
    assert_eq!(table.row_heights.len(), 3);
    assert!(table.widths[0] > table.widths[1] && table.widths[1] > table.widths[2]);
    assert!((table.total - (table.widths.iter().sum::<f32>() + spec.border * 2.0)).abs() < 0.01);
    assert!(
        table
            .row_heights
            .iter()
            .all(|&h| h >= spec.min_row_height - 0.01)
    );
    // 同行单元格共享行顶。
    let row = 1usize;
    let tops: Vec<f32> = layout
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| block.table.as_ref().is_some_and(|meta| meta.row == row))
        .map(|(index, _)| layout.ys[index])
        .collect();
    assert_eq!(tops.len(), 3);
    assert!(tops.iter().all(|&top| (top - tops[0]).abs() < 0.01));
    // 中心/右对齐行左缘偏移；左对齐保持 0。
    for block in &layout.blocks {
        let Some(meta) = &block.table else {
            continue;
        };
        if meta.row != 1 {
            continue;
        }
        let cached = layout.cache.get(&block.key).expect("cell layout");
        let line_x = cached.layout.lines[0].x;
        match meta.col {
            0 => assert_eq!(line_x, 0.0),
            1 => assert!(line_x > 0.0, "center aligned cell shifts right"),
            2 => assert!(line_x > 0.0, "right aligned cell shifts right"),
            _ => {}
        }
    }
    // 宽表（列数 > max_auto_columns）→ 可横向滚动，偏移 clamp 进 [0, max]。
    let cols = 12usize;
    let head: Vec<String> = (0..cols).map(|index| format!("c{index}")).collect();
    let sep: Vec<&str> = vec!["---"; cols];
    let row: Vec<&str> = vec!["x"; cols];
    let wide_markdown = format!(
        "| {} |\n| {} |\n| {} |\n",
        head.join(" | "),
        sep.join(" | "),
        row.join(" | ")
    );
    let (mut wide, wide_style) = build(&wide_markdown, 300.0);
    let wide_id = wide
        .blocks
        .iter()
        .find_map(|block| block.table.as_ref().map(|_| block.own_id))
        .expect("wide table");
    assert!(wide.tables.get(&wide_id).expect("wide table").scrollable);
    let max_off = wide.tables.get(&wide_id).expect("wide table").max_offset();
    assert!(max_off > 0.0);
    let mut hscroll = std::collections::HashMap::new();
    hscroll.insert(wide_id, max_off + 999.0);
    let doc = import(&wide_markdown).expect("import");
    let env = EditEnv {
        style: &wide_style,
        engine: &MockText,
        media: &MockMedia,
        localizer: &Keys,
        col_x: 0.0,
        width: 300.0,
        scale_factor: 1.0,
        base_path: None,
        mark_visibility: MarkVisibility::Hidden,
    };
    wide.ensure(
        &env,
        doc.source.len(),
        (0.0, 1000.0),
        None,
        None,
        0,
        &mut hscroll,
    );
    assert!((wide.tables.get(&wide_id).unwrap().offset_x - max_off).abs() < 0.01);
}

#[test]
fn source_boxes_images_and_scene_layers() {
    let markdown = "$$\nE = mc^2\n$$\n\n<div><b>Hello</b> world</div>\n\n![图](remote.png)\n\n选择文字\n\n```mermaid\ngraph TD; A-->B\n```\n";
    let doc = import(markdown).expect("import");
    let style = style();
    let blocks = edit::collect_display(&doc, &HashSet::new(), &Keys);
    // 图片块的视觉状态由 app 媒体适配器写入；这里直接注入 Remote 与本地 Ready 两种状态。
    let image_index = blocks
        .iter()
        .position(|block| block.kind == DisplayKind::Source(SourceKind::Image))
        .expect("image source block");
    let image_key = blocks[image_index].key;
    let mut layout = EditLayout::default();
    let mut hscroll = std::collections::HashMap::new();
    layout.replace_blocks(blocks.clone());
    layout.images.insert(image_key, ImageVisual::Remote);
    let env = EditEnv {
        style: &style,
        engine: &MockText,
        media: &MockMedia,
        localizer: &Keys,
        col_x: 20.0,
        width: 420.0,
        scale_factor: 1.0,
        base_path: None,
        mark_visibility: MarkVisibility::Hidden,
    };
    layout.ensure(
        &env,
        doc.source.len(),
        (0.0, 3000.0),
        None,
        None,
        0,
        &mut hscroll,
    );
    // Math/HTML 源码框：卡片描边 + 下方预览项。
    let math = blocks
        .iter()
        .find(|block| block.kind == DisplayKind::Source(SourceKind::Math))
        .expect("math source");
    let math_layout = &layout.cache.get(&math.key).expect("math layout").layout;
    assert!(math_layout.card && math_layout.card_h > 0.0);
    assert!(
        math_layout
            .items
            .iter()
            .any(|item| matches!(item, Item::Math { .. }))
    );
    let html = blocks
        .iter()
        .find(|block| block.kind == DisplayKind::Source(SourceKind::Html))
        .expect("html source");
    let html_layout = &layout.cache.get(&html.key).expect("html layout").layout;
    assert!(texts(html_layout).iter().any(|text| text.contains("Hello")));
    // 远程图片不加载：显示占位，alt 题注；本地路径经媒体端口解析为 Ready。
    let image_layout = &layout.cache.get(&image_key).expect("image layout").layout;
    let img = image_layout.image.as_ref().expect("image preview geometry");
    assert_eq!(img.kind, ImageLayoutKind::Placeholder);
    assert!(texts(image_layout).contains(&"remote-image"));
    assert!(texts(image_layout).contains(&"图"));
    let resolved = resolve_visual(&MockMedia, None, "local.png", 256);
    assert!(matches!(resolved, ImageVisual::Ready { .. }));
    layout.images.insert(image_key, resolved);
    layout.ensure(
        &env,
        doc.source.len(),
        (0.0, 3000.0),
        None,
        None,
        0,
        &mut hscroll,
    );
    let image_layout = &layout.cache.get(&image_key).expect("image layout").layout;
    assert_eq!(
        image_layout.image.as_ref().expect("image").kind,
        ImageLayoutKind::Bitmap
    );
    assert!(
        image_layout
            .items
            .iter()
            .any(|item| matches!(item, Item::Image { .. })),
        "ready image emits Image item"
    );
    // Mermaid 代码卡：Mermaid pill + 下方图表预览项。
    let mermaid = blocks
        .iter()
        .find(|block| block.kind == DisplayKind::Code)
        .expect("mermaid code");
    let mermaid_layout = &layout
        .cache
        .get(&mermaid.key)
        .expect("mermaid layout")
        .layout;
    assert_eq!(pre_texts(mermaid_layout), vec!["Mermaid"]);
    assert!(
        mermaid_layout
            .items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );

    // 场景：选区/查找高亮位于正文文本之前；图片场景资产可被适配器还原。
    let paragraph = blocks
        .iter()
        .position(|block| block.kind == DisplayKind::Paragraph && block.text.contains("选择"))
        .expect("paragraph");
    let selection_color = Color::hex(0x2255ff);
    let mark_color = Color::hex(0xfab818);
    let overlays = |index: usize, _block: &edit::DisplayBlock| BlockOverlays {
        selection: (index == paragraph).then_some(0..6),
        marks: if index == paragraph {
            vec![SearchMark {
                range: 0..6,
                color: mark_color,
            }]
        } else {
            Vec::new()
        },
    };
    let scene = edit::scene::build(&layout, &env, (0.0, 3000.0), selection_color, &overlays);
    let mark_pos = scene
        .ops
        .iter()
        .position(|op| matches!(op, DrawOp::Rect(rect) if rect.fill == Some(mark_color)))
        .expect("find mark rect");
    let selection_pos = scene
        .ops
        .iter()
        .position(|op| matches!(op, DrawOp::Rect(rect) if rect.fill == Some(selection_color)))
        .expect("selection rect");
    let text_pos = scene
        .ops
        .iter()
        .position(|op| matches!(op, DrawOp::Text(text) if text.text.contains("选择文字")))
        .expect("paragraph text");
    assert!(
        mark_pos < text_pos && selection_pos < text_pos,
        "highlights paint under text"
    );
    let image_op = scene.ops.iter().find_map(|op| match op {
        DrawOp::Image(image) => Some(image),
        _ => None,
    });
    let image_op = image_op.expect("ready image op");
    assert!(scene.asset(image_op.asset).is_some());
    let diagram = scene
        .ops
        .iter()
        .find(|op| matches!(op, DrawOp::Diagram(_)))
        .expect("mermaid diagram op");
    assert!(matches!(diagram, DrawOp::Diagram(_)));
}
