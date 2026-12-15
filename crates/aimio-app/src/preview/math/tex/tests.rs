//! TeX 子集解析测试：子集 AST 构造、子集外整条失败、嵌套深度与长度上限。

use super::*;

#[test]
fn parses_core_subset_into_expected_tree() {
    let Node::Row(nodes) =
        parse("\\frac{a}{b} \\sqrt[3]{x} \\left( y \\right] \\sum_{i=1}^n \\text{中文}")
            .expect("parses")
    else {
        panic!("expected row");
    };
    assert!(matches!(&nodes[0], Node::Frac(..)));
    assert!(matches!(&nodes[1], Node::Sqrt(Some(_), _)));
    assert!(matches!(&nodes[2], Node::Fenced(l, _, r) if l == "(" && r == "]"));
    assert!(matches!(
        &nodes[3],
        Node::Scripts(op, Some(_), Some(_)) if matches!(&**op, Node::Op(t, true, _) if t == "∑")
    ));
    assert!(matches!(&nodes[4], Node::Sym(t, _, Font::Text) if t == "中文"));
}

#[test]
fn fonts_map_to_variants_without_unicode_rewrite() {
    let Node::Row(nodes) = parse(
        "\\mathbb{R} \\mathcal{A} \\mathfrak{g} \\mathsf{X} \\mathtt{x} \\mathbf{v} \\text{字}",
    )
    .expect("parses") else {
        panic!("expected row");
    };
    assert!(
        matches!(&nodes[0], Node::Row(v) if matches!(&v[0], Node::Sym(t, _, Font::DoubleStruck) if t == "R"))
    );
    assert!(
        matches!(&nodes[1], Node::Row(v) if matches!(&v[0], Node::Sym(t, _, Font::Calligraphic) if t == "A"))
    );
    assert!(
        matches!(&nodes[2], Node::Row(v) if matches!(&v[0], Node::Sym(t, _, Font::Fraktur) if t == "g"))
    );
    assert!(
        matches!(&nodes[3], Node::Row(v) if matches!(&v[0], Node::Sym(t, _, Font::SansSerif) if t == "X"))
    );
    assert!(
        matches!(&nodes[4], Node::Row(v) if matches!(&v[0], Node::Sym(t, _, Font::Mono) if t == "x"))
    );
    assert!(
        matches!(&nodes[5], Node::Row(v) if matches!(&v[0], Node::Sym(t, _, Font::Bold) if t == "v"))
    );
}

#[test]
fn environments_build_grids() {
    let Node::Grid(grid) =
        parse("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}").expect("parses")
    else {
        panic!("expected grid");
    };
    assert_eq!(grid.rows.len(), 2);
    assert_eq!(grid.rows[0].len(), 2);
    assert_eq!((grid.left.as_str(), grid.right.as_str()), ("(", ")"));
    assert!(grid.gap, "matrix cells have one-em column gaps");
    assert!(parse("\\begin{aligned} a &= b \\end{aligned}").is_ok());
    assert!(parse("\\begin{cases} x & 1 \\end{cases}").is_ok());
}

#[test]
fn unsupported_input_fails_whole_formula() {
    assert!(matches!(parse("\\foo{x}"), Err(TexError::Unsupported(_))));
    assert!(matches!(parse("\\right)"), Err(TexError::Unsupported(_))));
    assert!(matches!(
        parse("\\begin{tikzcd} a \\end{tikzcd}"),
        Err(TexError::Unsupported(_))
    ));
    assert!(matches!(parse("   "), Err(TexError::Empty)));
    let long = "x".repeat(MAX_TEX_BYTES + 1);
    assert!(matches!(parse(&long), Err(TexError::TooLong)));
}

#[test]
fn deep_nesting_is_rejected_without_stack_overflow() {
    let tex = format!("{}x", "{".repeat(150));
    assert!(matches!(parse(&tex), Err(TexError::Unsupported(_))));
    let ok = format!("{}x{}", "{".repeat(50), "}".repeat(50));
    assert!(parse(&ok).is_ok());
}

#[test]
fn symbol_commands_and_spacing_parse() {
    let Node::Row(nodes) = parse("\\alpha \\le \\times \\infty \\sin \\quad \\,").expect("parses")
    else {
        panic!("expected row");
    };
    assert_eq!(nodes.len(), 7);
    assert!(matches!(&nodes[0], Node::Sym(t, _, Font::Italic) if t == "α"));
    assert!(matches!(&nodes[1], Node::Sym(t, Class::Rel, Font::Roman) if t == "≤"));
    assert!(matches!(&nodes[2], Node::Sym(t, Class::Bin, Font::Roman) if t == "×"));
    assert!(matches!(&nodes[5], Node::Space(18)));
    assert!(matches!(&nodes[6], Node::Space(3)));
}
