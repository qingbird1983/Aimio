//! 公式盒子布局与缓存测试（用随包 KaTeX 字体度量）。

use std::rc::Rc;

use cpui::{Color, FontSystem};

use super::{MathBox, MathItem, layout};
use crate::preview::document_theme::Typography;
use crate::preview::fonts::document_fonts;
use crate::preview::math::MathCache;

fn system() -> FontSystem {
    FontSystem::new(&document_fonts()).expect("document fonts")
}

fn color() -> Color {
    Color::hex(0x1f2329)
}

fn has_fill(b: &MathBox) -> bool {
    b.items
        .iter()
        .any(|item| matches!(item, MathItem::Fill { .. }))
}

fn has_strokes(b: &MathBox) -> bool {
    b.items
        .iter()
        .any(|item| matches!(item, MathItem::Strokes { .. }))
}

fn has_text(b: &MathBox, needle: &str) -> bool {
    b.items
        .iter()
        .any(|item| matches!(item, MathItem::Text { text, .. } if text.contains(needle)))
}

#[test]
fn fraction_has_bar_and_vertical_extent() {
    let system = system();
    let frac = layout("\\frac{a}{b}", true, 18., color(), &system).expect("frac");
    let single = layout("a", true, 18., color(), &system).expect("a");
    assert!(frac.w > single.w, "fraction is wider than one letter");
    assert!(
        frac.asc + frac.desc > single.asc + single.desc,
        "fraction is taller than one letter: {frac:?}"
    );
    assert!(has_fill(&frac), "fraction bar is a filled rule");
    assert!(has_text(&frac, "a") && has_text(&frac, "b"));
}

#[test]
fn scripts_sqrt_and_operators_lay_out() {
    let system = system();
    let plain = layout("x", false, 16., color(), &system).expect("x");
    let scripts = layout("x_i^2", false, 16., color(), &system).expect("scripts");
    assert!(scripts.w > plain.w);
    assert!(
        scripts.asc + scripts.desc > plain.asc + plain.desc,
        "scripts extend above/below base"
    );

    let root = layout("\\sqrt[3]{x}", false, 16., color(), &system).expect("sqrt");
    assert!(has_strokes(&root), "sqrt draws strokes");
    assert!(has_text(&root, "3") && has_text(&root, "x"));

    let display = layout("\\sum_{i=1}^n", true, 18., color(), &system).expect("sum display");
    let inline = layout("\\sum_{i=1}^n", false, 16., color(), &system).expect("sum inline");
    assert!(display.asc + display.desc > inline.asc + inline.desc);
}

#[test]
fn fences_accents_and_matrices_lay_out() {
    let system = system();
    let fenced =
        layout("\\left( \\frac{a}{b} \\right)", true, 18., color(), &system).expect("fenced");
    let plain_fence = layout("( )", true, 18., color(), &system).expect("plain fence");
    assert!(
        fenced.asc + fenced.desc > plain_fence.asc + plain_fence.desc,
        "tall fences grow with the fraction"
    );

    for source in ["\\hat{x}", "\\bar{x}", "\\vec{x}"] {
        let accent = layout(source, false, 16., color(), &system).expect("accent");
        assert!(
            has_fill(&accent) || has_strokes(&accent),
            "{source} draws an accent mark"
        );
    }

    let matrix = layout(
        "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
        true,
        18.,
        color(),
        &system,
    )
    .expect("matrix");
    assert!(has_text(&matrix, "a") && has_text(&matrix, "d"));
    let single = layout("a", true, 18., color(), &system).expect("a");
    assert!(matrix.w > single.w * 2.0);
    assert!(matrix.asc + matrix.desc > single.asc + single.desc);

    let fonts = layout(
        "\\mathbb{R} \\mathcal{A} \\mathfrak{g} \\mathtt{x}",
        true,
        18.,
        color(),
        &system,
    )
    .expect("fonts");
    assert!(has_text(&fonts, "R") && has_text(&fonts, "g") && has_text(&fonts, "x"));

    let align = layout(
        "\\begin{aligned} a &= b \\\\ c &= d \\end{aligned}",
        true,
        18.,
        color(),
        &system,
    )
    .expect("aligned");
    assert!(has_text(&align, "="));
}

#[test]
fn extended_accents_commands_and_environments_lay_out() {
    let system = system();
    for source in [
        "\\acute{x}",
        "\\grave{x}",
        "\\breve{x}",
        "\\mathring{x}",
        "\\dddot{x}",
        "\\overleftrightarrow{AB}",
        "\\underleftarrow{AB}",
        "\\underrightarrow{AB}",
        "\\underleftrightarrow{AB}",
    ] {
        let accent = layout(source, false, 16., color(), &system).expect("accent");
        assert!(
            has_fill(&accent) || has_strokes(&accent),
            "{source} draws an accent mark"
        );
        let plain = layout("AB", false, 16., color(), &system).expect("plain");
        assert!(
            accent.asc + accent.desc >= plain.asc + plain.desc,
            "{source} keeps or grows the box"
        );
    }

    let genfrac =
        layout("\\genfrac{(}{)}{0pt}{}{n}{k}", true, 18., color(), &system).expect("genfrac");
    assert!(has_text(&genfrac, "n") && has_text(&genfrac, "k"));
    assert!(has_text(&genfrac, "(") && has_text(&genfrac, ")"));

    let pmod = layout("a \\pmod{n}", false, 16., color(), &system).expect("pmod");
    assert!(has_text(&pmod, "mod") && has_text(&pmod, "n"));
    let pod = layout("a \\pod{n}", false, 16., color(), &system).expect("pod");
    assert!(has_text(&pod, "(") && has_text(&pod, "n"));

    let substack = layout(
        "\\sum_{\\substack{i=1 \\\\ j=2}}^n",
        true,
        18.,
        color(),
        &system,
    )
    .expect("substack");
    assert!(has_text(&substack, "1") && has_text(&substack, "2"));

    let matrix = layout(
        "\\begin{smallmatrix} a & b \\\\ c & d \\end{smallmatrix}",
        true,
        18.,
        color(),
        &system,
    )
    .expect("smallmatrix");
    assert!(has_text(&matrix, "a") && has_text(&matrix, "d"));

    let alignedat = layout(
        "\\begin{alignedat}{2} a &= b & c &= d \\end{alignedat}",
        true,
        18.,
        color(),
        &system,
    )
    .expect("alignedat");
    assert!(has_text(&alignedat, "="));

    let symbols = layout(
        "\\varkappa \\lesssim \\leadsto \\lparen \\iiiint \\sgn",
        false,
        16.,
        color(),
        &system,
    )
    .expect("symbols");
    assert!(has_text(&symbols, "ϰ") && has_text(&symbols, "⇝") && has_text(&symbols, "⨌"));

    let huge = layout(
        "\\left\\lgroup \\frac{a}{b} \\right\\rgroup",
        true,
        18.,
        color(),
        &system,
    )
    .expect("lgroup fence");
    assert!(has_text(&huge, "⟮") && has_text(&huge, "⟯"));
}

#[test]
fn unsupported_or_empty_formula_returns_none() {
    let system = system();
    assert!(layout("\\unknowncommand{x}", true, 18., color(), &system).is_none());
    assert!(layout("   ", true, 18., color(), &system).is_none());
}

#[test]
fn cache_reuses_layout_and_keys_on_style() {
    let system = system();
    let mut cache = MathCache::default();
    let size = Typography::from_reading(16, 1.625).math.inline_size;
    let first = cache
        .layout("x^2", false, size, color(), &system)
        .expect("first");
    let second = cache
        .layout("x^2", false, size, color(), &system)
        .expect("second");
    assert!(Rc::ptr_eq(&first, &second), "same source/style hits cache");
    assert_eq!(cache.len(), 1);

    let _ = cache
        .layout("x^2", true, size, color(), &system)
        .expect("display key");
    let _ = cache
        .layout("x^2", false, 18., color(), &system)
        .expect("size key");
    let dark = Color::hex(0xe8e8e8);
    let _ = cache
        .layout("x^2", false, size, dark, &system)
        .expect("color key");
    assert_eq!(cache.len(), 4, "display/size/color are part of the key");

    // 失败结果也缓存。
    assert!(
        cache
            .layout("\\foo", false, size, color(), &system)
            .is_none()
    );
    assert!(
        cache
            .layout("\\foo", false, size, color(), &system)
            .is_none()
    );
    assert_eq!(cache.len(), 5);

    // LRU 上限 128：塞满后不增长。
    for i in 0..200 {
        let tex = format!("x_{{{i}}}");
        let _ = cache.layout(&tex, false, size, color(), &system);
    }
    assert_eq!(cache.len(), 128, "cache is bounded");
}
