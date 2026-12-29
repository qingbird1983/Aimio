//! Q-226 代码块 / Mermaid 卡片在阅读基座的折叠动效、悬停语言名与放大交互。

use std::time::Duration;

use aimio_markdown::document::BlockKind;
use cpui::accesskit::Role;
use cpui_test::{Harness, Setup};

use super::tests::{block_height, block_point, open_doc, wait_loaded, write_doc};

#[test]
fn base_code_fold_animates_collapses_and_copies_full_source() {
    let markdown = "# Code\n\n```rust\nfn main() {\n    let n = 1;\n}\n```\n\nAfter\n";
    let (root, path) = write_doc("code-fold-motion", markdown);
    let setup = Setup::new()
        .size(1000, 700)
        .theme(crate::theme(false))
        .fonts(crate::preview::fonts::document_fonts())
        .motion(true);
    let mut harness = Harness::with(
        setup,
        crate::boot::offscreen("preview", Some(path), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.config_file = None;
    wait_loaded(&mut harness);
    let is_code = |k: &BlockKind| matches!(k, BlockKind::CodeBlock { .. });
    let full_h = block_height(&harness, is_code);
    let (code_id, header_h) = {
        let laid = harness.app.base_reading.last_layout.as_ref().unwrap();
        let block = laid
            .blocks
            .iter()
            .find(|block| {
                block
                    .chrome
                    .iter()
                    .any(|chrome| chrome.kind == crate::md_base::ActionKind::CodeFold)
            })
            .expect("code block");
        let header_h = block
            .items
            .iter()
            .find_map(|item| match item {
                crate::md_base::Item::FillCorners { rect, .. } => Some(rect.height),
                _ => None,
            })
            .expect("header fill");
        (block.id, header_h)
    };
    let pt = block_point(&harness, is_code).expect("code block");
    harness.move_to(pt);
    harness.settle();
    let lang = harness.get(Role::Label, "Rust").rect();
    harness.move_to((lang.x + lang.w * 0.5, lang.y + lang.h * 0.5));
    harness.settle();
    assert_eq!(
        harness.app.base_reading.lang_hover,
        Some(code_id),
        "language chip hover tracked for hover fill"
    );
    let fold_label = aimio_i18n::t!("preview-code-fold").to_string();
    harness.click(Role::Button, &fold_label);
    harness.advance(Duration::from_millis(60));
    harness.frame();
    let mid_h = block_height(&harness, is_code);
    assert!(
        mid_h < full_h - 0.5 && mid_h > header_h + 0.5,
        "fold animation has intermediate height: full={full_h} header={header_h} mid={mid_h}"
    );
    harness.settle();
    let collapsed_h = block_height(&harness, is_code);
    assert!(
        collapsed_h < full_h - 10.0,
        "collapsed keeps top bar only: full={full_h} collapsed={collapsed_h}"
    );
    assert!(harness.app.base_reading.code_collapsed.contains(&code_id));
    assert!(harness.find(Role::Label, "fn main() {").is_none());
    assert!(harness.find(Role::Label, "Rust").is_some());
    // 折叠态复制仍复制完整源码。
    let lang = harness.get(Role::Label, "Rust").rect();
    harness.move_to((lang.x + lang.w * 0.5, lang.y + lang.h * 0.5));
    harness.settle();
    let copy_label = aimio_i18n::t!("preview-code-copy").to_string();
    let out = harness.click(Role::Button, &copy_label);
    assert_eq!(
        out.clipboard.as_deref(),
        Some("fn main() {\n    let n = 1;\n}"),
        "collapsed copy still takes full code"
    );
    let unfold_label = aimio_i18n::t!("preview-code-unfold").to_string();
    harness.click(Role::Button, &unfold_label);
    harness.settle();
    assert!(!harness.app.base_reading.code_collapsed.contains(&code_id));
    assert!(
        (block_height(&harness, is_code) - full_h).abs() < 0.5,
        "unfold restores full height"
    );
    assert!(harness.find(Role::Label, "fn main() {").is_some());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn base_code_fold_is_immediate_under_reduce_motion() {
    let markdown = "```rust\nfn main() {\n    let n = 1;\n}\n```\n";
    let (mut harness, root) = open_doc("code-fold-reduce", markdown, 1000, 600);
    let is_code = |k: &BlockKind| matches!(k, BlockKind::CodeBlock { .. });
    let full_h = block_height(&harness, is_code);
    let pt = block_point(&harness, is_code).expect("code block");
    harness.move_to(pt);
    harness.settle();
    let fold_label = aimio_i18n::t!("preview-code-fold").to_string();
    harness.click(Role::Button, &fold_label);
    harness.frame();
    let collapsed_h = block_height(&harness, is_code);
    assert!(
        collapsed_h < full_h - 10.0,
        "reduce_motion snaps fold instantly: full={full_h} collapsed={collapsed_h}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn base_mermaid_preview_hover_buttons_zoom_copy_and_fold() {
    let markdown = "```mermaid\ngraph TD\nA-->B\n```\n";
    let (mut harness, root) = open_doc("mermaid-card", markdown, 800, 600);
    let is_code = |k: &BlockKind| matches!(k, BlockKind::CodeBlock { .. });
    let pt = block_point(&harness, is_code).expect("mermaid block");
    harness.move_to(pt);
    harness.settle();
    assert!(harness.find(Role::Label, "Mermaid").is_some());
    let zoom_label = aimio_i18n::t!("preview-code-zoom").to_string();
    let copy_label = aimio_i18n::t!("preview-code-copy").to_string();
    let fold_label = aimio_i18n::t!("preview-code-fold").to_string();
    assert!(harness.find(Role::Button, &zoom_label).is_some());
    assert!(harness.find(Role::Button, &copy_label).is_some());
    let out = harness.click(Role::Button, &copy_label);
    assert!(
        out.clipboard
            .as_deref()
            .is_some_and(|text| text.contains("graph TD")),
        "mermaid copy takes source"
    );
    harness.move_to(pt);
    harness.settle();
    harness.click(Role::Button, &zoom_label);
    harness.settle();
    assert!(
        harness.app.lightbox.is_open(),
        "preview mermaid zoom opens lightbox"
    );
    harness.key(cpui::Key::Escape);
    harness.settle();
    assert!(!harness.app.lightbox.is_open());

    harness.move_to(pt);
    harness.settle();
    harness.click(Role::Button, &fold_label);
    harness.settle();
    assert!(harness.find(Role::Label, "Mermaid").is_some());
    assert!(
        harness
            .all(Role::Image)
            .iter()
            .all(|node| !node.name().unwrap_or("").starts_with("mermaid:")),
        "collapsed mermaid hides the diagram"
    );
    let unfold_label = aimio_i18n::t!("preview-code-unfold").to_string();
    harness.click(Role::Button, &unfold_label);
    harness.settle();
    assert!(
        harness
            .all(Role::Image)
            .iter()
            .any(|node| node.name().unwrap_or("").starts_with("mermaid:")),
        "unfold restores the mermaid diagram"
    );
    let _ = std::fs::remove_dir_all(&root);
}
