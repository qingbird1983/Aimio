use super::layout::{self, Line, PlacedKind};
use super::source::{self, Style, TokenKind};
use super::*;
use crate::preview::document_theme::ReadingStyle;
use crate::preview::fonts::document_fonts;
use aimio_md::NodeKind;
use cpui::{Align, FontSystem};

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
    source::collect(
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
    let (lines, _) = layout::layout_tokens(
        tokens,
        &system,
        600.,
        style,
        &colors,
        &mut cache,
        Align::Start,
    );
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
    source::tokenize("中文ab_c, x", &mut kinds);
    let words: Vec<&str> = kinds
        .iter()
        .filter_map(|kind| match kind {
            TokenKind::Word(w) => Some(w.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(words, vec!["中", "文", "ab_c", ",", "x"]);
}

#[test]
fn table_cells_align_shift_lines_within_available_width() {
    let doc = Document::parse("前文 $x^2$\n").expect("parses");
    let node = doc
        .blocks()
        .iter()
        .find(|node| matches!(node.kind(), NodeKind::Paragraph))
        .expect("paragraph");
    let colors = ReadingStyle::with_defaults(false);
    let style = TextStyle {
        size: colors.typo.table.size,
        line_height: colors.typo.table.line_height,
        weight: None,
    };
    let system = FontSystem::new(&document_fonts()).expect("fonts");
    let mut cache = MathCache::default();
    let layout = |align: Align, cache: &mut MathCache| {
        let mut tokens = Vec::new();
        source::collect(
            &doc,
            node.children(),
            Style::default(),
            &None,
            &FootnoteIndex::default(),
            &colors,
            &mut tokens,
        );
        layout::layout_tokens(tokens, &system, 300., style, &colors, cache, align).0
    };
    let start = layout(Align::Start, &mut cache);
    let center = layout(Align::Center, &mut cache);
    let end = layout(Align::End, &mut cache);
    let first_x = |lines: &[Line]| lines[0].placed.first().map_or(0.0, |p| p.x);
    assert!(first_x(&start) < first_x(&center));
    assert!(first_x(&center) < first_x(&end));
}

fn selection_doc(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-inline-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("doc.md");
    std::fs::write(&file, "# 公式段落\n\n前文 $a^2$ 后文\n").unwrap();
    (root, file)
}

fn drag_and_copy(reduce_motion: bool) -> String {
    use cpui::Shortcut;
    use cpui_test::{Harness, Role, Setup};
    let (root, file) = selection_doc(if reduce_motion { "rm" } else { "normal" });
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        crate::boot::offscreen("preview", Some(file), None, false),
    );
    harness.app.base_reading.enabled = false;
    harness.frame();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while harness.app.source_doc.is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "document parse pending"
        );
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    harness.settle();
    if reduce_motion {
        harness.app.config.reduce_motion = true;
        harness.frame();
    }
    let target = harness
        .all(Role::Image)
        .into_iter()
        .find(|element| element.name().is_some_and(|name| name.contains("$a^2$")))
        .expect("inline math paragraph canvas");
    let rect = target.rect();
    let y = rect.y + rect.h / 2.0;
    harness.drag_at((rect.x + 2.0, y), (rect.x + rect.w - 2.0, y));
    let output = harness.shortcut(Shortcut::command('c'));
    let copied = output.clipboard.unwrap_or_default();
    // 点选清空选区后不再复制。
    harness.click_at((rect.x + 2.0, y));
    let cleared = harness.shortcut(Shortcut::command('c'));
    assert!(cleared.clipboard.is_none(), "click clears selection");
    // Ctrl+A 全选复制段落源 Markdown。
    harness.shortcut(Shortcut::command('a'));
    let all = harness.shortcut(Shortcut::command('c'));
    assert!(
        all.clipboard
            .as_deref()
            .is_some_and(|text| text.contains("前文 $a^2$ 后文")),
        "select-all copies source markdown: {:?}",
        all.clipboard
    );
    let _ = std::fs::remove_dir_all(&root);
    copied
}

#[test]
fn inline_math_paragraph_selection_copies_source_with_reduce_motion() {
    let normal = drag_and_copy(false);
    assert!(
        normal.contains("$a^2$"),
        "selection copy keeps formula source: {normal:?}"
    );
    let reduced = drag_and_copy(true);
    assert!(
        reduced.contains("$a^2$"),
        "reduce_motion keeps selection copy working: {reduced:?}"
    );
}

/// 审计 16·5：段落混排布局进 MathCache 的段落缓存——`source_chars` 的 O(n²)
/// 扫描与逐 token measure 只发生在首帧；同段落第二帧命中同一 Rc。
#[test]
fn paragraph_layout_is_cached_per_text_and_spec() {
    let body = "很长的正文".repeat(3000);
    let markdown = format!("{body} $x^2$ 结尾\n");
    let doc = Document::parse(&markdown).expect("parses");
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
    let system = FontSystem::new(&document_fonts()).expect("fonts");
    let mut cache = MathCache::default();

    let render = |cache: &mut MathCache| {
        let paragraph_key: crate::preview::math::ParagraphKey = (
            doc.slice(node).to_owned(),
            style.size.to_bits(),
            style.weight.unwrap_or(0) as u32,
            style.line_height.to_bits(),
            600f32.to_bits(),
            colors.is_dark,
        );
        match cache.paragraph_lookup(&paragraph_key) {
            Some(hit) => Some(hit),
            None => {
                let mut tokens = Vec::new();
                let footnotes = FootnoteIndex::default();
                source::collect(
                    &doc,
                    node.children(),
                    Style::default(),
                    &None,
                    &footnotes,
                    &colors,
                    &mut tokens,
                );
                let (lines, hits) = layout::layout_tokens(
                    tokens,
                    &system,
                    600.,
                    style,
                    &colors,
                    cache,
                    Align::Start,
                );
                let rendered = std::rc::Rc::new(layout::ParagraphRender { lines, hits });
                cache.paragraph_store(paragraph_key, std::rc::Rc::clone(&rendered));
                Some(rendered)
            }
        }
    };

    let start = std::time::Instant::now();
    let first = render(&mut cache).expect("first render");
    let cold = start.elapsed();
    let start = std::time::Instant::now();
    let second = render(&mut cache).expect("second render");
    let warm = start.elapsed();
    assert!(
        std::rc::Rc::ptr_eq(&first, &second),
        "the second frame must reuse the cached layout"
    );
    assert!(warm < cold, "warm frame must skip collect+layout");
    assert_eq!(cache.paragraph_count(), 1, "one entry per paragraph key");
}
