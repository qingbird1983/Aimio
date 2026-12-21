//! 编辑页与预览自研排版同口径的对齐断言：表格列宽/行高、块间距、行内样式与基线、
//! callout/引用几何、代码卡、脚注与 frontmatter。

use super::display::{DisplayBlock, DisplayKind};
use super::layout::{BlockLayout, StyleSpan};
use super::tests::{open_document, unlock};
use crate::preview::document_theme::CalloutKind;

fn find(blocks: &[DisplayBlock], pred: impl Fn(&DisplayBlock) -> bool) -> (usize, &DisplayBlock) {
    blocks
        .iter()
        .enumerate()
        .find(|(_, block)| pred(block))
        .expect("block")
}

fn span<'a>(layout: &'a BlockLayout, text: &str, needle: &str) -> &'a StyleSpan {
    layout
        .spans
        .iter()
        .find(|span| text[span.range.clone()].contains(needle))
        .unwrap_or_else(|| panic!("span for {needle}"))
}

#[test]
fn table_weights_row_heights_and_block_spacing_match_preview() {
    let markdown = "第一段\n\n## 标题\n\n| 左 | 右 |\n| --- | --- |\n| a | much longer content |\n\n```rust\nfn a() {}\n```\n";
    let (mut harness, root) = open_document("align-table", markdown);
    unlock(&mut harness);
    let style = harness.app.reading_style(false);
    let typo = style.typo;
    let z = typo.body.size / 16.0;
    let state = &harness.app.rich_editor;
    let (para_index, para) = find(&state.blocks, |b| b.kind == DisplayKind::Paragraph);
    let (head_index, heading) = find(&state.blocks, |b| matches!(b.kind, DisplayKind::Heading(2)));
    let table_id = state
        .blocks
        .iter()
        .find_map(|b| b.table.as_ref().map(|_| b.id))
        .expect("table");
    let table = state.tables.get(&table_id).expect("table geometry");
    let spec = &typo.table;
    assert!(table.widths[1] > table.widths[0] * 1.5, "weighted columns");
    assert!(
        (table.total - (table.widths.iter().sum::<f32>() + spec.border)).abs() < 0.01,
        "total = widths + divider"
    );
    let para_layout = &state.cache.get(&para.key).unwrap().layout;
    assert!(
        (table.total - para_layout.inner_w).abs() < 0.5,
        "≤max_auto_columns fills the text column"
    );
    assert!(
        table
            .row_heights
            .iter()
            .all(|&h| (h - spec.min_row_height).abs() < 0.01)
    );
    let (_, cell) = find(&state.blocks, |b| {
        b.table
            .as_ref()
            .is_some_and(|meta| meta.row == 0 && meta.col == 0)
    });
    let cell_layout = &state.cache.get(&cell.key).unwrap().layout;
    assert!((cell_layout.cell_pad_y - spec.pad_y).abs() < 0.01);
    let expected_pad = spec.pad_y
        + ((spec.min_row_height - (cell_layout.content_h + spec.pad_y * 2.0)) * 0.5).max(0.0);
    assert!(
        (cell_layout.top_pad - expected_pad).abs() < 0.01,
        "vertical centering"
    );

    // 块外间距：相邻顶层块 max(prev_after, cur_before)，块内/其余 block_gap。
    let heading_spec = typo.heading_at(2, false);
    let head_layout = &state.cache.get(&heading.key).unwrap().layout;
    let head_gap = state.ys[head_index] - (state.ys[para_index] + para_layout.height);
    assert!(
        (head_gap - typo.block_gap.max(heading_spec.top)).abs() < 0.01,
        "paragraph→heading gap {head_gap}"
    );
    let (cell_index, _) = find(&state.blocks, |b| b.table.is_some());
    let table_gap = state.ys[cell_index] - (state.ys[head_index] + head_layout.height);
    assert!(
        (table_gap - heading_spec.bottom.max(22.0 * z)).abs() < 0.01,
        "heading→table gap {table_gap}"
    );
    let (code_index, code) = find(&state.blocks, |b| b.kind == DisplayKind::Code);
    let code_layout = &state.cache.get(&code.key).unwrap().layout;
    let table_bottom = state.ys[cell_index] + table.row_heights.iter().sum::<f32>() + spec.border;
    let code_gap = state.ys[code_index] - table_bottom;
    assert!(
        (code_gap - 22.0 * z).abs() < 0.01,
        "table→code gap {code_gap}"
    );
    let code_spec = &typo.code;
    assert!(code_layout.card);
    assert!(
        (code_layout.card_h
            - (code_spec.header_height
                + code_spec.body_pad_top
                + code_spec.line_height
                + code_spec.code_bottom))
            .abs()
            < 0.01
    );
    assert!(
        !code_layout.code_numbers,
        "single-line code hides line numbers"
    );
    assert!((code_layout.text_x - code_spec.code_left).abs() < 0.01);
    assert!(
        (code_layout.inner_w - (para_layout.inner_w - code_spec.code_left - code_spec.code_right))
            .abs()
            < 0.01
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn inline_styles_and_line_box_follow_preview() {
    let markdown = "## 标题\n\n**粗体** 和 `代码` 与 ~~删除~~ 和 ==高亮== 和 [链接](https://e.com)\n\n| 表头 |\n| --- |\n| 值 |\n";
    let (mut harness, root) = open_document("align-inline", markdown);
    unlock(&mut harness);
    let style = harness.app.reading_style(false);
    let typo = style.typo;
    let colors = style.colors;
    let state = &harness.app.rich_editor;
    let (_, heading) = find(&state.blocks, |b| matches!(b.kind, DisplayKind::Heading(2)));
    let head_layout = &state.cache.get(&heading.key).unwrap().layout;
    let head_span = &head_layout.spans[0];
    assert_eq!(head_span.font.weight, typo.heading_weight);
    let head_spec = typo.heading_at(2, false);
    assert_eq!(head_layout.line_h, head_spec.line_height);
    assert!(
        head_layout.baseline > head_layout.line_h * 0.5
            && head_layout.baseline < head_layout.line_h
    );
    assert!(
        (head_layout.glyph_top - (head_layout.line_h - head_layout.glyph_h) * 0.5).abs() < 0.01
    );

    let (_, para) = find(&state.blocks, |b| {
        b.kind == DisplayKind::Paragraph && b.text.contains("粗体")
    });
    let layout = &state.cache.get(&para.key).unwrap().layout;
    let text = &para.text;
    let bold = span(layout, text, "粗体");
    assert_eq!(bold.font.weight, typo.bold_weight);
    let code = span(layout, text, "代码");
    assert!((code.font.size - typo.body.size * typo.inline_code_ratio).abs() < 0.01);
    assert_eq!(
        code.bg,
        Some(crate::md_base::core_color(colors.inline_fill))
    );
    assert_eq!(code.color, crate::md_base::core_color(colors.inline_text));
    assert!((code.pad_x - 4.0).abs() < 0.01 && (code.bg_radius - 4.0).abs() < 0.01);
    let strike = span(layout, text, "删除");
    assert!(strike.strike && strike.color == crate::md_base::core_color(colors.text));
    assert_eq!(
        span(layout, text, "高亮").bg,
        Some(crate::md_base::core_color(colors.highlight_bg))
    );
    let link = span(layout, text, "链接");
    assert_eq!(link.color, crate::md_base::core_color(colors.link));
    assert_eq!(span(layout, text, "粗体").bg, None);

    let (_, cell) = find(&state.blocks, |b| {
        b.table.as_ref().is_some_and(|meta| meta.header)
    });
    let cell_layout = &state.cache.get(&cell.key).unwrap().layout;
    assert_eq!(cell_layout.spans[0].font.weight, typo.table_header_weight);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn inline_html_kbd_sub_sup_render_like_preview() {
    let markdown = "H<sub>2</sub>O x<sup>2</sup> 按键 <kbd>Ctrl</kbd> 结束\n";
    let (mut harness, root) = open_document("align-html", markdown);
    unlock(&mut harness);
    let style = harness.app.reading_style(false);
    let typo = style.typo;
    let colors = style.colors;
    let state = &harness.app.rich_editor;
    let (_, para) = find(&state.blocks, |b| b.text.contains("Ctrl"));
    let layout = &state.cache.get(&para.key).unwrap().layout;
    let text = &para.text;
    let hidden: Vec<_> = layout.spans.iter().filter(|span| span.hidden).collect();
    assert_eq!(hidden.len(), 6, "six kbd/sub/sup tag objects hidden");
    assert!(
        hidden.iter().all(|span| span.object.is_some()),
        "tag objects stay in model for roundtrip"
    );
    let sub = span(layout, text, "2");
    assert!((sub.font.size - typo.body.size * 0.72).abs() < 0.01);
    assert!((sub.shift - 0.18 * typo.body.size).abs() < 0.01);
    let sup_span = layout
        .spans
        .iter()
        .find(|s| !s.hidden && &text[s.range.clone()] == "2" && s.shift < 0.0)
        .expect("superscript span");
    assert!((sup_span.shift + 0.35 * typo.body.size).abs() < 0.01);
    let kbd = span(layout, text, "Ctrl");
    assert!((kbd.font.size - typo.body.size * 0.84).abs() < 0.01);
    assert_eq!(kbd.font.weight, 500);
    assert_eq!(kbd.color, crate::md_base::core_color(colors.inline_text));
    assert_eq!(
        kbd.bg,
        Some(crate::md_base::core_color(colors.code_header_fill))
    );
    assert_eq!(
        kbd.border,
        Some((crate::md_base::core_color(colors.code_border), 1.0))
    );
    // 标签零宽：整行宽度等于可见文本宽度之和（不含 6 个隐藏标签）。
    let fonts = cpui::FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts");
    let measure = |font: aimio_markdown::scene::FontSpec, s: &str| {
        fonts.measure(crate::md_base::cpui_font(&font), s)
    };
    let line = &layout.lines[0];
    let with_tags =
        super::layout_inline::measure_range(&measure, &layout.spans, text, line.range.clone());
    let sum: f32 = layout
        .spans
        .iter()
        .filter(|s| !s.hidden)
        .map(|s| {
            super::layout_inline::measure_range(&measure, &layout.spans, text, s.range.clone())
        })
        .sum();
    assert!(
        (with_tags - sum).abs() < 0.5,
        "hidden tags contribute zero width ({with_tags} vs {sum})"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn callout_card_and_quote_bar_geometry() {
    let markdown = "> 引用文本\n\n> [!TIP]\n> 提示内容\n";
    let (mut harness, root) = open_document("align-callout", markdown);
    unlock(&mut harness);
    let style = harness.app.reading_style(false);
    let typo = style.typo;
    let z = typo.body.size / 16.0;
    let state = &harness.app.rich_editor;
    let (quote_index, quote) = find(&state.blocks, |b| b.quote_depth > 0 && b.callout.is_none());
    let quote_layout = &state.cache.get(&quote.key).unwrap().layout;
    assert_eq!(state.quote_bars.len(), 1);
    assert!(state.quote_bars[0].h >= quote_layout.height);
    assert!(state.ys[quote_index] >= typo.page.top);

    let (head_index, head) = find(&state.blocks, |b| b.kind == DisplayKind::CalloutHead);
    let (_, body) = find(&state.blocks, |b| {
        b.kind == DisplayKind::Paragraph && b.text == "提示内容"
    });
    assert_eq!(state.callouts.len(), 1);
    let card = &state.callouts[0];
    assert_eq!(card.kind, CalloutKind::Tip);
    let head_layout = &state.cache.get(&head.key).unwrap().layout;
    let body_layout = &state.cache.get(&body.key).unwrap().layout;
    let expected_h = 16.0 * z + head_layout.height + typo.block_gap + body_layout.height + 16.0 * z;
    assert!(
        (card.h - expected_h).abs() < 0.01,
        "card h {} vs {expected_h}",
        card.h
    );
    assert!((card.y - (state.ys[head_index] - 16.0 * z)).abs() < 0.01);
    let tone = crate::preview::document_theme::callout_tone(CalloutKind::Tip, false);
    assert_eq!(
        head_layout.spans[0].color,
        crate::md_base::core_color(tone.ink)
    );
    assert_eq!(head_layout.spans[0].font.weight, typo.bold_weight);
    assert_eq!(head.extra_left, 48.0);
    assert_eq!(body.extra_left, 48.0);
    assert!((body_layout.text_x - 48.0 * z).abs() < 0.01);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn footnote_superscript_backlinks_frontmatter_and_divider() {
    let markdown = "---\ntitle: 测试\n---\n\n正文[^a]与[^a]。\n\n[^a]: 脚注。\n\n---\n\n尾\n";
    let (mut harness, root) = open_document("align-footnote", markdown);
    unlock(&mut harness);
    let style = harness.app.reading_style(false);
    let typo = style.typo;
    let colors = style.colors;
    let state = &harness.app.rich_editor;
    let (fm_index, fm) = find(&state.blocks, |b| b.kind == DisplayKind::Frontmatter);
    let fm_layout = &state.cache.get(&fm.key).unwrap().layout;
    assert_eq!(fm.text, "title: 测试");
    assert!(fm.top_first && fm.first_doc);
    assert!((fm_layout.text_x - 40.0).abs() < 0.01);
    assert_eq!(state.ys[fm_index], typo.page.top);

    let (_, para) = find(&state.blocks, |b| b.text.contains("正文"));
    let para_layout = &state.cache.get(&para.key).unwrap().layout;
    let refs: Vec<&StyleSpan> = para_layout
        .spans
        .iter()
        .filter(|span| span.object_text.is_some())
        .collect();
    assert_eq!(refs.len(), 2);
    for sup in refs {
        assert_eq!(sup.object_text.as_deref(), Some("1"));
        assert!((sup.font.size - typo.body.size * 0.72).abs() < 0.01);
        assert!((sup.shift + 0.35 * typo.body.size).abs() < 0.01);
        assert_eq!(sup.color, crate::md_base::core_color(colors.link));
    }

    let (_, head) = find(&state.blocks, |b| b.kind == DisplayKind::FootnoteHead);
    let head_layout = &state.cache.get(&head.key).unwrap().layout;
    assert_eq!(head.text, "1↩↩");
    assert_eq!(
        head_layout.spans[0].color,
        crate::md_base::core_color(colors.link)
    );
    assert!((head_layout.font_size - 12.0).abs() < 0.01);
    let (_, def_body) = find(&state.blocks, |b| b.text == "脚注。");
    assert_eq!(def_body.extra_left, 36.0);
    let def_layout = &state.cache.get(&def_body.key).unwrap().layout;
    assert!((def_layout.text_x - 36.0).abs() < 0.01);

    let (_, divider) = find(&state.blocks, |b| b.kind == DisplayKind::ThematicBreak);
    let divider_layout = &state.cache.get(&divider.key).unwrap().layout;
    assert!((divider_layout.height - 25.0).abs() < 0.01);
    assert!((divider_layout.top_pad - 12.5).abs() < 0.01);
    let _ = std::fs::remove_dir_all(&root);
}
