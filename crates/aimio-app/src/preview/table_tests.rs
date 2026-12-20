use super::*;

#[test]
fn column_weights_give_longest_column_six_shares() {
    assert_eq!(column_weights(&[0, 0]), vec![1.0, 1.0]);
    assert_eq!(column_weights(&[1, 3, 10]), vec![1.5, 2.5, 6.0]);
}

#[test]
fn few_columns_fill_available_width_by_content_weight() {
    // 两列内容 1:10 → 权重 1.5:6；可用 202 扣 1px 竖线后 inner=201。
    let (widths, scroll) = layout_widths(&[1, 10], 202.0, 5, 144.0, 1.0);
    assert!(!scroll);
    assert!((widths[0] - 40.2).abs() < 0.01, "{widths:?}");
    assert!((widths[1] - 160.8).abs() < 0.01, "{widths:?}");
    assert!((total_width(&widths, 1.0) - 202.0).abs() < 0.01);
}

#[test]
fn five_columns_scale_to_fill_available_width() {
    let (widths, scroll) = layout_widths(&[4; 5], 804.0, 5, 144.0, 1.0);
    assert!(!scroll);
    // 等权重：inner = 804 - 4 条竖线 = 800，每列 160。
    assert!(widths.iter().all(|w| (w - 160.0).abs() < 0.01));
    assert!((total_width(&widths, 1.0) - 804.0).abs() < 0.01);
}

#[test]
fn more_than_five_columns_scroll_at_minimum_readable_width() {
    let (widths, scroll) = layout_widths(&[5, 8, 3, 9, 4, 6], 820.0, 5, 144.0, 1.0);
    assert!(scroll);
    assert_eq!(widths, vec![144.0; 6]);
    assert_eq!(total_width(&widths, 1.0), 6.0 * 144.0 + 5.0);
}

#[test]
fn empty_tables_produce_no_columns() {
    assert_eq!(
        layout_widths(&[], 820.0, 5, 144.0, 1.0),
        (Vec::new(), false)
    );
}

use cpui_test::{Harness, Role, Setup};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

fn wait_loaded(harness: &mut Harness<crate::app::App>) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while harness.app.source_doc.is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "document parse pending"
        );
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
}

fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-table-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    (root, file)
}

fn labels(harness: &Harness<crate::app::App>) -> Vec<(String, Rect)> {
    harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|element| element.name().map(|name| (name.to_owned(), element.rect())))
        .collect()
}

fn dark_pixels(harness: &Harness<crate::app::App>, rect: Rect, window_width: f32) -> usize {
    let snapshot = harness.snapshot();
    let scale = snapshot.width as f32 / window_width;
    let x0 = (rect.x * scale).floor().max(0.) as usize;
    let y0 = (rect.y * scale).floor().max(0.) as usize;
    let x1 = ((rect.x + rect.w) * scale).ceil() as usize;
    let y1 = ((rect.y + rect.h) * scale).ceil() as usize;
    let mut count = 0;
    for y in y0..y1.min(snapshot.height as usize) {
        for x in x0..x1.min(snapshot.width as usize) {
            let pixel = snapshot.pixels[y * snapshot.width as usize + x] & 0x00ff_ffff;
            let (r, g, b) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
            if (r * 3 + g * 6 + b) / 10 < 180 {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn math_cells_draw_formula_ink_and_keep_measured_row_height() {
    let markdown = "\
| 名称 | 内容 |
| --- | --- |
| 普通 | 纯文本单元格 |
| 二次 | 前文 $x^2$ 后文 |
| 分式 | $\\frac{\\frac{a}{b}}{\\frac{c}{d}}$ |
| 超宽 | $\\frac{a+b+c+d+e+f+g+h+i+j+k+l+m+n+o+p}{q+r+s+t+u+v+w+x+y+z}$ 超长文本超长文本超长文本超长文本超长文本超长文本超长文本 |
";
    let (root, file) = write_doc("math-cell", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        crate::boot::offscreen("preview", Some(file), None, false),
    );
    harness.app.base_reading.enabled = false;
    harness.frame();
    wait_loaded(&mut harness);
    let formula = harness
        .all(Role::Image)
        .into_iter()
        .find(|element| element.name().is_some_and(|name| name.contains("$x^2$")))
        .expect("formula cell canvas");
    let formula_rect = formula.rect();
    assert!(
        formula_rect.h >= 21.0,
        "formula cell height should fit a table line: {formula_rect:?}"
    );
    assert!(
        dark_pixels(&harness, formula_rect, 1000.0) > 60,
        "text and formula ink should paint inside the cell"
    );
    let fraction = harness
        .all(Role::Image)
        .into_iter()
        .find(|element| element.name().is_some_and(|name| name.contains("\\frac")))
        .expect("fraction cell canvas");
    let plain = labels(&harness)
        .into_iter()
        .find(|(name, _)| name.contains("纯文本"))
        .map(|(_, rect)| rect)
        .expect("plain cell label");
    assert!(
        fraction.rect().h > plain.h + 4.0,
        "taller formula should expand the measured row: {:?} vs {plain:?}",
        fraction.rect()
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn large_tables_virtualize_rows_while_small_tables_render_all() {
    let mut markdown = String::from("| 编号 | 值 |\n| --- | --- |\n");
    for row in 0..400 {
        markdown.push_str(&format!("| 行{row} | 值{row} |\n"));
    }
    let (root, file) = write_doc("virtual-large", &markdown);
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        crate::boot::offscreen("preview", Some(file), None, false),
    );
    harness.app.base_reading.enabled = false;
    harness.frame();
    wait_loaded(&mut harness);
    let row_labels = |harness: &Harness<crate::app::App>| -> Vec<String> {
        labels(harness)
            .into_iter()
            .filter_map(|(name, _)| name.starts_with('行').then_some(name))
            .collect()
    };
    let first = row_labels(&harness);
    assert!(
        first.iter().any(|name| name == "行0"),
        "top row visible: {first:?}"
    );
    assert!(
        first.len() > 3 && first.len() < 120,
        "large table renders only a window of rows, got {}",
        first.len()
    );
    assert!(!first.iter().any(|name| name == "行399"));
    let top_rect = labels(&harness)
        .into_iter()
        .find(|(name, _)| name == "行0")
        .map(|(_, rect)| rect)
        .expect("top row rect");
    harness.scroll_at((500.0, 400.0), 0.0, 9000.0);
    harness.settle();
    let names = row_labels(&harness);
    let nums: Vec<usize> = names
        .iter()
        .filter_map(|name| name.strip_prefix('行').and_then(|v| v.parse().ok()))
        .collect();
    let has_late_row = nums.iter().any(|row| (170..=270).contains(row));
    assert!(
        has_late_row,
        "scrolled viewport should show later rows: {nums:?} scroll={}",
        harness.app.preview_scroll
    );
    assert!(!names.iter().any(|name| name == "行0"));
    assert!(
        names.len() < 120,
        "scrolled window stays partial: {}",
        names.len()
    );
    let later_rect = labels(&harness)
        .into_iter()
        .find(|(name, _)| names.contains(name))
        .map(|(_, rect)| rect)
        .expect("later row rect");
    assert!(
        (later_rect.w - top_rect.w).abs() < 0.5,
        "column width stays stable across virtualization: {later_rect:?} vs {top_rect:?}"
    );
    let _ = fs::remove_dir_all(&root);

    let mut small = String::from("| 编号 | 值 |\n| --- | --- |\n");
    for row in 0..30 {
        small.push_str(&format!("| 行{row} | 值{row} |\n"));
    }
    let (root, file) = write_doc("virtual-small", &small);
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        crate::boot::offscreen("preview", Some(file), None, false),
    );
    harness.app.base_reading.enabled = false;
    harness.frame();
    wait_loaded(&mut harness);
    let all = row_labels(&harness);
    assert!(
        all.iter().any(|name| name == "行29"),
        "small table renders every row: {all:?}"
    );
    assert_eq!(all.len(), 30);
    let _ = fs::remove_dir_all(&root);
}
