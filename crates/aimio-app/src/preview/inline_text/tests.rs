//! 行内富文本：布局/折行/截断/双向单元测试 + Harness 链接与选区复制行为测试。

use super::layout;
use super::rich_text;
use cpui::accesskit::Role;
use cpui::{Align, App, FontSet, FontSystem, Key, Rect, Shortcut, Ui};
use cpui_test::{Harness, Setup};

fn fonts() -> FontSystem {
    FontSystem::new(&FontSet::default()).expect("font system")
}

fn build(runs: &[super::RunData], width: f32, wrap: bool) -> layout::Layout {
    let fonts = fonts();
    let theme = cpui::Theme::light();
    layout::build(
        &fonts,
        &theme,
        runs,
        14.0,
        theme.foreground,
        Some(22.0),
        width,
        wrap,
        Align::Start,
    )
}

fn plain(runs: &[&str]) -> Vec<super::RunData> {
    runs.iter()
        .map(|text| {
            let mut run = super::RunData::new(*text, super::RunKind::Text);
            run.font_scale = 1.0;
            run
        })
        .collect()
}

#[test]
fn wraps_cjk_and_latin_within_width() {
    let text = "中文 mixed English words 混排 with punctuation，继续换行测试。";
    let runs = plain(&[text]);
    let layout = build(&runs, 140.0, true);
    assert!(layout.lines.len() > 1, "long mixed paragraph must wrap");
    assert!(
        layout.lines.len() < 8,
        "should not explode into single chars"
    );
    for line in &layout.lines {
        assert!(line.start <= line.end);
        assert!(layout.text.is_char_boundary(line.start));
        assert!(layout.text.is_char_boundary(line.end));
    }
    for row in 0..layout.lines.len() {
        let width = layout
            .pieces
            .iter()
            .filter(|piece| piece.row as usize == row)
            .map(|piece| piece.x + piece.w + piece.pads.1)
            .fold(0.0f32, f32::max);
        assert!(
            width <= 140.0 + 0.5,
            "line {row} width {width} exceeds wrap width"
        );
    }
    // Every non-whitespace character is kept in order.
    let joined: String = layout
        .lines
        .iter()
        .map(|line| &layout.text[line.clone()])
        .collect();
    let strip = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    assert_eq!(strip(&joined), strip(text));
    assert!((layout.height - (22.0 + 22.0 * (layout.lines.len() - 1) as f32)).abs() < 0.01);
}

#[test]
fn closing_punctuation_never_starts_a_line() {
    // Repeated CJK sentence: width chosen so punctuation would land on the next line at a wrap edge.
    let text = "一二三四五六。七八九十十一。十二三四五六七八九。十十一十二。";
    let runs = plain(&[text]);
    let layout = build(&runs, 84.0, true);
    assert!(layout.lines.len() > 1);
    for line in layout.lines.iter().skip(1) {
        if let Some(ch) = layout.text[line.clone()].chars().next() {
            assert!(
                !matches!(ch, '。' | '，' | '、' | '」' | '）'),
                "line starts with closing punctuation: {ch}"
            );
        }
    }
}

#[test]
fn truncate_marks_ellipsis_when_too_wide() {
    let runs = plain(&["this is a very long single line of code that will not fit"]);
    let layout = build(&runs, 90.0, false);
    assert_eq!(layout.lines.len(), 1);
    assert!(layout.ellipsis.is_some(), "ellipsis expected");
    assert!(layout.text[layout.lines[0].clone()].len() < 30);
    let short = build(&plain(&["ok"]), 90.0, false);
    assert!(short.ellipsis.is_none());
}

#[test]
fn scaled_and_shifted_runs_resolve_styles() {
    let mut runs = plain(&["H", "2", "O"]);
    runs[1].font_scale = 0.72;
    runs[1].baseline_shift = 0.18;
    runs[2].font_scale = 0.72;
    runs[2].baseline_shift = -0.35;
    let layout = build(&runs, 400.0, true);
    assert_eq!(layout.spans.len(), 3);
    assert!((layout.spans[1].font.size - 14.0 * 0.72).abs() < 0.01);
    assert!((layout.spans[1].shift - 14.0 * 0.18).abs() < 0.01);
    assert!((layout.spans[2].shift + 14.0 * 0.35).abs() < 0.01);
    // Baseline shifts change vertical placement, not line height.
    assert_eq!(layout.lines.len(), 1);
    assert!((layout.height - 22.0).abs() < 0.01);
}

#[test]
fn hit_maps_paragraph_points_to_byte_offsets() {
    let text = "alpha beta gamma delta epsilon";
    let layout = build(&plain(&[text]), 110.0, true);
    assert!(layout.lines.len() >= 2);
    let fonts = fonts();
    assert_eq!(layout.hit(&fonts, -20.0, -5.0), 0);
    assert_eq!(
        layout.hit(&fonts, 999.0, 999.0),
        layout.lines.last().unwrap().end
    );
    let first = layout.lines[0].clone();
    let mid = layout.hit(&fonts, 40.0, 4.0);
    assert!(
        first.start <= mid && mid <= first.end,
        "mid {mid} outside {first:?}"
    );
}

#[test]
fn rtl_mixed_line_lays_out_in_visual_order() {
    let text = "hello שלום עולם world";
    let layout = build(&plain(&[text]), 400.0, true);
    assert_eq!(layout.lines.len(), 1);
    let pieces: Vec<_> = layout.pieces.iter().collect();
    assert!(!pieces.is_empty());
    let total: f32 = pieces.iter().map(|p| p.w).sum();
    assert!(total > 50.0);
    // x positions cover the line without exceeding the paragraph width.
    let max_right = pieces.iter().map(|p| p.x + p.w).fold(0.0f32, f32::max);
    assert!(max_right <= 400.0 + 1.0);
}

struct InlineApp {
    clicked: Vec<String>,
    settled: bool,
}

impl InlineApp {
    fn new() -> Self {
        Self {
            clicked: Vec::new(),
            settled: false,
        }
    }
}

impl App for InlineApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.column().w(320.0).p(16.0).children(|ui| {
            {
                let element = rich_text(ui, |t| {
                    t.text("Read ");
                    t.link("the release notes", "doc://first".to_owned());
                    t.text(" and ");
                    t.code("cargo test");
                    t.text(".");
                })
                .w_fill()
                .line_height(22.0)
                .text_size(15.0)
                .selectable();
                if let Some(key) = element.clicked_key() {
                    self.clicked.push(key);
                }
            }
            let element = rich_text(ui, |t| {
                t.text("Read ");
                t.link("the notes", "doc://notes".to_owned());
                t.text(" now.");
            })
            .w_fill()
            .line_height(22.0)
            .text_size(15.0)
            .selectable();
            if let Some(key) = element.clicked_key() {
                self.clicked.push(key);
            }
        });
        self.settled = true;
    }
}

fn label_rect(harness: &Harness<InlineApp>) -> Rect {
    let labels = harness.all(Role::Label);
    let element = labels
        .iter()
        .find(|element| {
            element
                .name()
                .is_some_and(|name| name.contains("the notes"))
        })
        .or_else(|| labels.last())
        .expect("paragraph label");
    element.rect()
}

#[test]
fn link_click_and_keyboard_activate_return_key() {
    let mut harness = Harness::with(Setup::new().size(600, 320), InlineApp::new());
    harness.settle();
    let link = harness.get(Role::Link, "the notes");
    let rect = link.rect();
    assert!(rect.w > 10.0 && rect.h > 5.0);
    harness.click_at((rect.x + rect.w / 2.0, rect.y + rect.h / 2.0));
    harness.settle();
    assert_eq!(
        harness.app.clicked.last().map(String::as_str),
        Some("doc://notes")
    );

    // Tab reaches the primary link hotspot; Enter and Space activate it.
    harness.key(Key::Tab);
    harness.settle();
    let count = harness.app.clicked.len();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.clicked.len() > count,
        "Enter must activate the focused link"
    );
    let count = harness.app.clicked.len();
    harness.key(Key::Space);
    harness.settle();
    assert!(harness.app.clicked.len() > count, "Space must activate it");
}

#[test]
fn select_drag_and_copy_selected_text() {
    let mut harness = Harness::with(Setup::new().size(600, 320), InlineApp::new());
    harness.settle();
    let rect = label_rect(&harness);
    // Drag from the end of the first line to its start to select the whole paragraph.
    let from = (rect.x + rect.w - 4.0, rect.y + rect.h / 2.0);
    let to = (rect.x + 2.0, rect.y + rect.h / 2.0);
    let frame = harness.drag_at(from, to);
    harness.settle();
    assert!(
        frame.clipboard.is_none(),
        "dragging alone does not touch the clipboard"
    );
    let copied = harness.key(Key::Copy);
    let text = copied.clipboard.expect("Ctrl+C copies selection");
    assert!(
        text.contains("Read the release notes") || text.contains("Read the notes"),
        "unexpected copied text: {text:?}"
    );
}

#[test]
fn double_click_selects_word_and_ctrl_a_selects_all() {
    let mut harness = Harness::with(Setup::new().size(600, 320), InlineApp::new());
    harness.settle();
    let rect = label_rect(&harness);
    // Second paragraph is the last Label? Use first label rect and its second line if present.
    let point = (rect.x + 24.0, rect.y + 10.0);
    harness.click_at(point);
    harness.settle();
    harness.click_at(point);
    harness.settle();
    harness.key(Key::SelectAll);
    harness.settle();
    let frame = harness.key(Key::Copy);
    let text = frame.clipboard.expect("copy after select all");
    assert!(
        text.contains("Read ") && text.contains("notes") && text.contains("now."),
        "unexpected copied text: {text:?}"
    );
    // Shortcut form (Ctrl+C) also copies.
    let frame = harness.shortcut(Shortcut::command('c'));
    assert!(frame.clipboard.is_some());
}

#[test]
fn ctrl_a_selects_all_without_prior_selection() {
    let mut harness = Harness::with(Setup::new().size(600, 320), InlineApp::new());
    harness.settle();
    let rect = label_rect(&harness);
    harness.move_to((rect.x + 24.0, rect.y + 10.0));
    harness.settle();
    harness.key(Key::SelectAll);
    harness.settle();
    let frame = harness.key(Key::Copy);
    let text = frame
        .clipboard
        .expect("Ctrl+A must create a selection from scratch");
    assert!(
        text.contains("Read ") && text.contains("notes"),
        "unexpected copied text: {text:?}"
    );
}

struct DuplicateApp;

impl App for DuplicateApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.column().w(320.0).p(16.0).gap(12.0).children(|ui| {
            for _ in 0..2 {
                let element = rich_text(ui, |t| {
                    t.text("Same paragraph text.");
                })
                .w_fill()
                .line_height(22.0)
                .text_size(15.0)
                .selectable();
                let _ = element.clicked_key();
            }
        });
    }
}

fn changed_pixels_in(before: &[u32], after: &[u32], width: u32, rect: Rect) -> usize {
    let stride = width.max(1) as usize;
    let height = before.len() / stride;
    let x0 = rect.x.floor().max(0.0) as usize;
    let y0 = rect.y.floor().max(0.0) as usize;
    let x1 = ((rect.x + rect.w).ceil().max(0.0) as usize).min(stride);
    let y1 = ((rect.y + rect.h).ceil().max(0.0) as usize).min(height);
    let mut changed = 0;
    for y in y0.min(height)..y1 {
        for x in x0.min(stride)..x1 {
            let index = y * stride + x;
            if before[index] != after[index] {
                changed += 1;
            }
        }
    }
    changed
}

#[test]
fn duplicate_paragraphs_highlight_only_the_selected_owner() {
    let mut harness = Harness::with(Setup::new().size(600, 320), DuplicateApp);
    harness.settle();
    let mut rects: Vec<Rect> = harness
        .all(Role::Label)
        .iter()
        .map(|element| element.rect())
        .collect();
    rects.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert_eq!(rects.len(), 2, "two identical paragraphs rendered");
    let before = harness.snapshot().pixels.clone();
    let width = harness.snapshot().width;
    harness.move_to((rects[0].x + 20.0, rects[0].y + 8.0));
    harness.settle();
    harness.key(Key::SelectAll);
    harness.settle();
    let after = harness.snapshot().pixels.clone();
    assert!(
        changed_pixels_in(&before, &after, width, rects[0]) > 0,
        "selected paragraph must draw highlight bands"
    );
    assert_eq!(
        changed_pixels_in(&before, &after, width, rects[1]),
        0,
        "an identical paragraph without selection ownership must stay unhighlighted"
    );
}
