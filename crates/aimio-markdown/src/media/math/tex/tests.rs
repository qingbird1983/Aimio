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
fn extended_symbols_parse() {
    let Node::Row(nodes) = parse(
        "\\varkappa \\varTheta \\imath \\lesssim \\leadsto \\lparen \\iiiint \\sgn \\leftrightarrow",
    )
    .expect("parses") else {
        panic!("expected row");
    };
    assert!(matches!(&nodes[0], Node::Sym(t, _, Font::Italic) if t == "ϰ"));
    assert!(matches!(&nodes[1], Node::Sym(t, _, Font::Roman) if t == "ϴ"));
    assert!(matches!(&nodes[2], Node::Sym(t, _, Font::Italic) if t == "ı"));
    assert!(matches!(&nodes[3], Node::Sym(t, Class::Rel, _) if t == "≲"));
    assert!(matches!(&nodes[4], Node::Sym(t, Class::Rel, _) if t == "⇝"));
    assert!(matches!(&nodes[5], Node::Sym(t, Class::Open, _) if t == "("));
    assert!(matches!(&nodes[6], Node::Op(t, true, Some(false)) if t == "⨌"));
    assert!(matches!(&nodes[7], Node::Op(t, false, Some(false)) if t == "sgn"));
    assert!(matches!(&nodes[8], Node::Sym(t, Class::Rel, _) if t == "↔"));
}

#[test]
fn all_added_symbol_commands_parse() {
    let symbols = r"\varkappa \digamma \varTheta \varGamma \varDelta \varLambda \varXi \varPi
        \varSigma \varUpsilon \varPhi \varPsi \varOmega \imath \jmath \Bbbk \eth \mho \Finv
        \Game \backprime \diagup \diagdown \measuredangle \sphericalangle \complement \surd
        \vartriangle \triangledown \lozenge \blacklozenge \square \Box \blacksquare \Diamond
        \blacktriangle \blacktriangledown \blacktriangleleft \blacktriangleright \bigstar
        \circledS \clubsuit \diamondsuit \heartsuit \spadesuit \flat \natural \sharp \maltese
        \yen \pounds \copyright \registered \P \dag \ddag \bigcirc \dotplus \smallsetminus
        \Cap \Cup \barwedge \veebar \doublebarwedge \boxminus \boxtimes \boxdot \boxplus
        \divideontimes \ltimes \rtimes \leftthreetimes \rightthreetimes \curlywedge \curlyvee
        \circleddash \circledast \circledcirc \intercal \amalg \triangleleft \triangleright
        \trianglelefteq \trianglerighteq \leqq \geqq \lneq \gneq \lneqq \gneqq \lesssim
        \gtrsim \lessapprox \gtrapprox \approxeq \thicksim \thickapprox \backsim \backsimeq
        \eqcirc \circeq \bumpeq \Bumpeq \doteqdot \risingdotseq \fallingdotseq \precsim
        \succsim \precapprox \succapprox \subseteqq \supseteqq \Subset \Supset \sqsubset
        \sqsupset \subsetneqq \varsubsetneqq \supsetneqq \varsupsetneqq \varsubsetneq
        \varsupsetneq \nsubseteq \nsupseteq \nless \ngtr \nleq \ngeq \ncong \nmid \nshortmid
        \shortmid \shortparallel \nshortparallel \vDash \Vdash \Vvdash \VDash \nvdash \nvDash
        \nVdash \nVDash \ntriangleleft \ntriangleright \ntrianglelefteq \ntrianglerighteq
        \lessgtr \gtrless \lesseqgtr \gtreqless \between \pitchfork \leadsto \rightsquigarrow
        \leftrightsquigarrow \looparrowleft \looparrowright \curvearrowleft \curvearrowright
        \circlearrowleft \circlearrowright \multimap \upuparrows \downdownarrows
        \upharpoonleft \upharpoonright \downharpoonleft \downharpoonright \Lleftarrow
        \Rrightarrow \nleftarrow \nrightarrow \nLeftarrow \nRightarrow \nleftrightarrow
        \nLeftrightarrow \dashrightarrow \dashleftarrow \leftarrowtail \rightarrowtail
        \lparen \rparen \lbrack \rbrack \lgroup \rgroup \lmoustache \rmoustache \ulcorner
        \urcorner \llcorner \lrcorner \iiiint \idotsint \smallint \injlim \varinjlim \projlim
        \varprojlim \varliminf \varlimsup \sgn \rank \tr \sech \csch \lessdot \gtrdot \lll
        \ggg \preccurlyeq \succcurlyeq \curlyeqprec \curlyeqsucc \nprec \nsucc \npreceq
        \nsucceq \lnsim \gnsim \lnapprox \gnapprox \eqslantless \eqslantgtr \nleqq \ngeqq
        \Join \Updownarrow";
    let node = parse(symbols).expect("all added symbols parse");
    let count = match node {
        Node::Row(nodes) => nodes.len(),
        _ => 1,
    };
    assert_eq!(
        count,
        symbols.split_whitespace().count(),
        "every symbol produced one node (no empty/failed command)"
    );
}

#[test]
fn extended_commands_parse() {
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
        "\\textsf{x}",
        "\\textsl{x}",
        "\\mathnormal{x}",
        "\\mathds{1}",
        "\\genfrac{(}{)}{0pt}{1}{n}{k}",
        "\\binom{n}{k}",
        "\\pmod{n}",
        "\\pod{n}",
        "\\substack{a \\\\ b}",
        "\\framebox{x}",
        "\\scriptscriptstyle x",
        "\\negmedspace x",
    ] {
        assert!(parse(source).is_ok(), "{source} should parse");
    }

    let Node::Fenced(left, frac, right) = parse("\\genfrac{(}{)}{0pt}{1}{n}{k}").expect("genfrac")
    else {
        panic!("expected fenced fraction");
    };
    assert_eq!((left.as_str(), right.as_str()), ("(", ")"));
    assert!(matches!(&*frac, Node::Frac(_, _, false, Some(false))));

    let Node::Grid(grid) = parse("\\substack{a \\\\ b}").expect("substack") else {
        panic!("expected grid");
    };
    assert_eq!(grid.rows.len(), 2);
    assert!(!grid.display);

    let Node::Accent(Accent::OverLeftRight, _) = parse("\\overleftrightarrow{AB}").expect("accent")
    else {
        panic!("expected accent");
    };
}

#[test]
fn extended_environments_parse() {
    assert!(parse("\\begin{smallmatrix} a & b \\\\ c & d \\end{smallmatrix}").is_ok());
    let Node::Grid(grid) =
        parse("\\begin{array}[t]{cc} a & b \\end{array}").expect("array with placement")
    else {
        panic!("expected grid");
    };
    assert_eq!(grid.align, vec!['c', 'c']);
    assert_eq!(grid.rows[0].len(), 2);

    let Node::Grid(grid) =
        parse("\\begin{alignedat}{2} a &= b & c &= d \\end{alignedat}").expect("alignedat")
    else {
        panic!("expected grid");
    };
    assert_eq!(grid.rows[0].len(), 4);
    assert!(!grid.gap);
    assert!(parse("\\begin{align*} a &= b \\end{align*}").is_ok());
    assert!(parse("\\begin{gather*} a \\\\ b \\end{gather*}").is_ok());
    assert!(parse("\\begin{pmatrix*} a & b \\end{pmatrix*}").is_ok());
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

#[test]
fn long_script_chains_parse_without_stack_overflow() {
    // 审计 43·3：上/下标与 prime 长链曾逐层包节点，树深随输入线性增长，
    // 排版递归与递归 Drop 都会栈溢出（MAX_DEPTH 不覆盖 script 链）；
    // 平铺进既有 Row 后深度恒定。
    let sup = format!("x{}", "^".repeat(5000));
    assert!(parse(&sup).is_ok());
    let sub = format!("x{}", "_".repeat(5000));
    assert!(parse(&sub).is_ok());
    let primes = format!("x{}", "'".repeat(5000));
    assert!(parse(&primes).is_ok());
    // 混合交替链同样安全。
    let mixed = "x".to_owned() + &"^a_b".repeat(2000);
    assert!(parse(&mixed).is_ok());
}
