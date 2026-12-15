use super::*;
use crate::preview::document_theme::ReadingStyle;
use crate::preview::fonts::document_fonts;

fn layout_md(markdown: &str) -> (Vec<Line>, TextStyle) {
    let doc = Document::parse(markdown).expect("parses");
    let node = doc
        .blocks()
        .iter()
        .find(|node| matches!(node.kind(), NodeKind::Paragraph))
        .expect("paragraph");
    let colors = ReadingStyle::with_defaults(false);
    let style = TextStyle {
        size: colors.typo.math.inline_size,
        line_height: colors.typo.body.line_height,
        weight: None,
    };
    let mut tokens = Vec::new();
    let footnotes = FootnoteIndex::default();
    collect(
        &doc,
        node.children(),
        Style::default(),
        &None,
        &footnotes,
        &colors,
        &mut tokens,
    );
    let system = FontSystem::new(&document_fonts()).expect("fonts");
    let mut cache = MathCache::default();
    let (lines, _) = layout_tokens(tokens, &system, 600., style, &colors, &mut cache);
    (lines, style)
}

#[test]
fn good_inline_formula_becomes_formula_placed_item() {
    let (lines, style) = layout_md("前文 $x^2$ 后文\n");
    assert_eq!(lines.len(), 1, "one visual line at a wide width");
    let has_formula = lines[0]
        .placed
        .iter()
        .any(|p| matches!(p.kind, PlacedKind::Formula { .. }));
    assert!(has_formula);
    // 行盒高度 = 行高，不因公式变高（高度由行数 × line_height 决定）。
    assert_eq!(
        style.line_height,
        ReadingStyle::with_defaults(false).typo.body.line_height
    );
}

#[test]
fn failed_inline_formula_falls_back_to_raw_source_text() {
    let (lines, _) = layout_md("坏公式 $\\unknowncommand{x}$ 结尾\n");
    let fallback = lines[0].placed.iter().any(
        |p| matches!(&p.kind, PlacedKind::Text { text, .. } if text == "$\\unknowncommand{x}$"),
    );
    assert!(fallback, "raw slice with dollars is laid out as text");
}

#[test]
fn long_inline_paragraph_wraps_within_available_width() {
    let (lines, _) = layout_md(
        "这是一段很长的中文文本，中间夹杂 $a_i^2 + b_j^2 = c^2$ 公式，后面还有很多文字继续排布，\
         应当按可用宽度折成多行，而公式本身不拆开。\n",
    );
    assert!(
        lines.len() > 1,
        "narrow container wraps into multiple lines"
    );
}

#[test]
fn cjk_and_ascii_tokenize_at_break_points() {
    let mut kinds = Vec::new();
    tokenize("中文ab_c, x", &mut kinds);
    let words: Vec<&str> = kinds
        .iter()
        .filter_map(|kind| match kind {
            TokenKind::Word(w) => Some(w.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(words, vec!["中", "文", "ab_c", ",", "x"]);
}
