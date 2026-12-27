//! 公式布局测试（W2）：块级公式居中 canvas + 失败回退源码；行内公式不撑行高；失败回退原文。

use std::fs;
use std::path::PathBuf;

use cpui_test::{Harness, Role, Setup};

mod common;

fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-math-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    (root, file)
}

fn formula_canvases(harness: &Harness<impl cpui::App>) -> Vec<cpui_test::Element> {
    harness
        .all(Role::Image)
        .into_iter()
        .filter(|element| {
            element
                .name()
                .is_some_and(|name| name.starts_with("formula:"))
        })
        .collect()
}

#[test]
fn block_formula_renders_canvas_and_failed_formula_falls_back_to_source() {
    let markdown = "# 公式\n\n$$\n\\frac{a}{b}\n$$\n\n$$\n\\unknowncommand{x}\n$$\n";
    let (root, file) = write_doc("block", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1000, 600),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    let canvases = formula_canvases(&harness);
    assert_eq!(canvases.len(), 1, "only the valid formula becomes a canvas");
    let rect = canvases[0].rect();
    assert!(
        rect.h > 30. && rect.h < 120.,
        "centered fraction formula height: {rect:?}"
    );
    assert!(
        common::ink_pixels(&harness, rect, 1000.) > 20,
        "formula canvas draws ink"
    );

    let source_labels: Vec<String> = harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|element| element.name().map(str::to_owned))
        .collect();
    assert!(
        source_labels
            .iter()
            .any(|label| label.contains("\\unknowncommand{x}")),
        "failed block formula falls back to source text: {source_labels:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn inline_math_keeps_line_height_and_draws_ink() {
    let markdown = "# T\n\n正文 $x^2$ 继续排布\n\n普通段落\n";
    let (root, file) = write_doc("inline", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1000, 600),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    let canvas = harness
        .all(Role::Image)
        .into_iter()
        .find(|element| element.name().is_some_and(|name| name.contains("$x^2$")))
        .expect("paragraph with inline math uses a drawn canvas");
    let rect = canvas.rect();
    assert!(
        (rect.h - 26.0).abs() < 0.6,
        "inline math keeps the body line height (26): {rect:?}"
    );
    assert!(common::ink_pixels(&harness, rect, 1000.) > 10);

    let plain = harness.get(Role::Label, "普通段落").rect();
    assert!(
        (rect.h - plain.h).abs() < 2.0,
        "math paragraph line count matches plain paragraph: math {:?} plain {:?}",
        rect.h,
        plain.h
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn failed_inline_formula_falls_back_to_raw_source_paragraph() {
    let markdown = "# T\n\n坏公式 $\\unknowncommand{x}$ 结尾\n";
    let (root, file) = write_doc("inline-fail", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1000, 600),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    let canvas = harness
        .all(Role::Image)
        .into_iter()
        .find(|element| {
            element
                .name()
                .is_some_and(|name| name.contains("\\unknowncommand{x}"))
        })
        .expect("failed inline formula still renders its paragraph");
    let rect = canvas.rect();
    assert!(
        (rect.h - 26.0).abs() < 0.6,
        "line height stays 26: {rect:?}"
    );
    assert!(
        common::ink_pixels(&harness, rect, 1000.) > 10,
        "fallback raw source text is painted"
    );
    let _ = fs::remove_dir_all(&root);
}
