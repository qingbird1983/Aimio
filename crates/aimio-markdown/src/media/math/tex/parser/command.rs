//! 命令分派与环境构造（`\frac`、`\sqrt`、字体、重音、矩阵等）。
//!
//! Adapted from plinth-markdown/src/math.rs (Apache-2.0, see licenses/plinth/).

use super::super::table::{self, Kind};
use super::super::{Accent, Arrow, Class, Font, Grid, Node, negate, restyle};
use super::{Parser, Stop};

impl Parser {
    /// 读完名字的命令 `name`，生成一个节点。
    pub(super) fn command_node(&mut self, name: &str) -> Node {
        if let Some(node) = self.command_arrow(name) {
            return node;
        }
        let boxed = |n: Node| Box::new(n);
        if let Some(node) = self.command_style(name) {
            return node;
        }
        if let Some(node) = spacing_command(name) {
            return node;
        }
        match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" | "binom" | "dbinom" | "tbinom" => {
                let num = self.argument();
                let den = self.argument();
                let size = match name {
                    "dfrac" | "cfrac" | "dbinom" => Some(true),
                    "tfrac" | "tbinom" => Some(false),
                    _ => None,
                };
                Node::Frac(boxed(num), boxed(den), !name.ends_with("binom"), size)
            }
            "sqrt" => {
                let index = self.optional().map(Box::new);
                Node::Sqrt(index, boxed(self.argument()))
            }
            "left" => {
                let left = self.delimiter();
                let (body, _) = self.row(Stop::Right);
                Node::Fenced(left, boxed(body), std::mem::take(&mut self.right))
            }
            "right" => Node::Error("\\right".into()),
            "middle" => Node::Big(self.delimiter(), 2, Class::Rel),
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "Bigl" | "biggl" | "Biggl" | "bigr"
            | "Bigr" | "biggr" | "Biggr" | "bigm" | "Bigm" | "biggm" | "Biggm" => {
                let level = match name.trim_end_matches(['l', 'r', 'm']) {
                    "big" => 1,
                    "Big" => 2,
                    "bigg" => 3,
                    _ => 4,
                };
                let class = match name.chars().last() {
                    Some('l') => Class::Open,
                    Some('r') => Class::Close,
                    Some('m') => Class::Rel,
                    _ => Class::Ord,
                };
                Node::Big(self.delimiter(), level, class)
            }
            "text" | "textrm" | "textnormal" | "mbox" | "textup" | "hbox" | "textmd" | "textsc" => {
                Node::Sym(self.group_text().replace('~', " "), Class::Ord, Font::Text)
            }
            "textsf" => Node::Sym(self.group_text(), Class::Ord, Font::SansSerif),
            "textsl" => Node::Sym(self.group_text(), Class::Ord, Font::Italic),
            "textbf" => Node::Sym(self.group_text(), Class::Ord, Font::Bold),
            "textit" | "emph" => Node::Sym(self.group_text(), Class::Ord, Font::Italic),
            "texttt" => Node::Sym(self.group_text(), Class::Ord, Font::Mono),
            "operatorname" | "operatorname*" => {
                let text = self.group_text();
                // 不带星号的上下标写在右边，带星号的和 `\lim` 一样。
                Node::Op(text, false, (!name.ends_with('*')).then_some(false))
            }
            "mathop" => {
                let arg = self.argument();
                Node::Class(Class::Op, boxed(arg))
            }
            "mathrel" | "mathbin" | "mathord" | "mathopen" | "mathclose" | "mathpunct" => {
                let class = match name {
                    "mathrel" => Class::Rel,
                    "mathbin" => Class::Bin,
                    "mathopen" => Class::Open,
                    "mathclose" => Class::Close,
                    "mathpunct" => Class::Punct,
                    _ => Class::Ord,
                };
                Node::Class(class, boxed(self.argument()))
            }
            "genfrac" => self.genfrac(),
            "pmod" => {
                let arg = self.argument();
                Node::Row(vec![
                    Node::Space(6),
                    Node::Sym("(".into(), Class::Open, Font::Roman),
                    Node::Sym("mod".into(), Class::Ord, Font::Roman),
                    Node::Space(3),
                    arg,
                    Node::Sym(")".into(), Class::Close, Font::Roman),
                ])
            }
            "pod" => {
                let arg = self.argument();
                Node::Row(vec![
                    Node::Space(6),
                    Node::Sym("(".into(), Class::Open, Font::Roman),
                    arg,
                    Node::Sym(")".into(), Class::Close, Font::Roman),
                ])
            }
            "substack" => self.substack(),
            "overset" | "stackrel" => {
                let over = self.argument();
                let base = self.argument();
                Node::Class(
                    Class::Rel,
                    boxed(Node::Stack(boxed(base), Some(boxed(over)), None)),
                )
            }
            "underset" => {
                let under = self.argument();
                let base = self.argument();
                Node::Stack(boxed(base), None, Some(boxed(under)))
            }
            "boxed" | "fbox" | "framebox" => {
                if name == "framebox" {
                    let _ = self.optional();
                }
                Node::Boxed(boxed(self.argument()))
            }
            "phantom" | "hphantom" => Node::Phantom(boxed(self.argument())),
            "vphantom" | "label" | "nonumber" | "notag" => {
                if name == "vphantom" || name == "label" {
                    self.argument();
                }
                Node::empty()
            }
            "cancel" | "bcancel" | "xcancel" | "smash" | "mathstrut" => {
                if name == "mathstrut" {
                    Node::empty()
                } else {
                    self.argument()
                }
            }
            "textcolor" => {
                let color = self.group_text();
                Node::Color(color, boxed(self.argument()))
            }
            "tag" | "tag*" => {
                let text = self.group_text();
                let shown = if name == "tag" {
                    format!("({text})")
                } else {
                    text
                };
                Node::Row(vec![
                    Node::Space(36),
                    Node::Sym(shown, Class::Ord, Font::Text),
                ])
            }
            "hspace" | "hspace*" | "kern" | "mkern" | "mskip" | "hskip" => {
                self.group_text();
                Node::Space(6)
            }
            "not" => {
                let next = self.argument();
                match next {
                    Node::Sym(s, class, font) => Node::Sym(negate(&s), class, font),
                    other => Node::Row(vec![
                        other,
                        Node::Sym("\u{338}".into(), Class::Rel, Font::Roman),
                    ]),
                }
            }
            "begin" => self.environment(),
            "end" => {
                self.group_text();
                Node::empty()
            }
            _ => match table::lookup(name) {
                Some((text, kind)) => match kind {
                    Kind::Sym(class, font) => Node::Sym(text.to_owned(), class, font),
                    Kind::BigOp(limits) => {
                        Node::Op(text.to_owned(), true, (!limits).then_some(false))
                    }
                    Kind::Func(limits) => {
                        Node::Op(text.to_owned(), false, (!limits).then_some(false))
                    }
                },
                None => Node::Error(format!("\\{name}")),
            },
        }
    }

    fn command_arrow(&mut self, name: &str) -> Option<Node> {
        let arrow = match name {
            "xrightarrow" => Some(Arrow::Right),
            "xleftarrow" => Some(Arrow::Left),
            "xleftrightarrow" => Some(Arrow::Both),
            "xRightarrow" => Some(Arrow::DoubleRight),
            "xLeftarrow" => Some(Arrow::DoubleLeft),
            "xLeftrightarrow" => Some(Arrow::DoubleBoth),
            "xmapsto" => Some(Arrow::Mapsto),
            "xrightleftarrows" => Some(Arrow::RightLeft),
            "xleftrightarrows" => Some(Arrow::LeftRight),
            "xrightleftharpoons" => Some(Arrow::RightLeftHarpoons),
            "xleftrightharpoons" => Some(Arrow::LeftRightHarpoons),
            "xlongequal" => Some(Arrow::Equal),
            _ => None,
        };
        let arrow = arrow?;
        let under = self.optional().map(Box::new);
        Some(Node::ExtensibleArrow(
            arrow,
            Box::new(self.argument()),
            under,
        ))
    }

    fn command_style(&mut self, name: &str) -> Option<Node> {
        let boxed = |n: Node| Box::new(n);
        Some(match name {
            "mathnormal" => self.argument(),
            "mathrm" | "mathup" | "rm" => restyle(self.argument(), Font::Roman),
            "mathit" | "it" => restyle(self.argument(), Font::Italic),
            "mathbf" | "bf" | "textbf*" => restyle(self.argument(), Font::Bold),
            "boldsymbol" | "bm" | "pmb" | "mathbfit" => restyle(self.argument(), Font::BoldItalic),
            "mathtt" | "tt" => restyle(self.argument(), Font::Mono),
            "mathsf" | "mathsfit" | "sf" => restyle(self.argument(), Font::SansSerif),
            "mathbb" | "Bbb" | "mathds" => restyle(self.argument(), Font::DoubleStruck),
            "mathcal" | "mathscr" => restyle(self.argument(), Font::Calligraphic),
            "mathfrak" => restyle(self.argument(), Font::Fraktur),
            "hat" | "widehat" => Node::Accent(Accent::Hat, boxed(self.argument())),
            "check" | "widecheck" => Node::Accent(Accent::Check, boxed(self.argument())),
            "tilde" | "widetilde" => Node::Accent(Accent::Tilde, boxed(self.argument())),
            "bar" | "overline" => Node::Accent(Accent::Bar, boxed(self.argument())),
            "underline" => Node::Accent(Accent::Underline, boxed(self.argument())),
            "vec" | "overrightarrow" => Node::Accent(Accent::Vec, boxed(self.argument())),
            "overleftarrow" => Node::Accent(Accent::LeftArrow, boxed(self.argument())),
            "overleftrightarrow" => Node::Accent(Accent::OverLeftRight, boxed(self.argument())),
            "underleftarrow" => Node::Accent(Accent::UnderLeftArrow, boxed(self.argument())),
            "underrightarrow" => Node::Accent(Accent::UnderRightArrow, boxed(self.argument())),
            "underleftrightarrow" => Node::Accent(Accent::UnderLeftRight, boxed(self.argument())),
            "acute" => Node::Accent(Accent::Acute, boxed(self.argument())),
            "grave" => Node::Accent(Accent::Grave, boxed(self.argument())),
            "breve" => Node::Accent(Accent::Breve, boxed(self.argument())),
            "mathring" => Node::Accent(Accent::Ring, boxed(self.argument())),
            "dot" => Node::Accent(Accent::Dot, boxed(self.argument())),
            "ddot" => Node::Accent(Accent::DDot, boxed(self.argument())),
            "dddot" => Node::Accent(Accent::DDDot, boxed(self.argument())),
            "overbrace" => Node::Accent(Accent::OverBrace, boxed(self.argument())),
            "underbrace" => Node::Accent(Accent::UnderBrace, boxed(self.argument())),
            _ => return None,
        })
    }

    /// `\genfrac{左}{右}{线粗}{样式}{分子}{分母}`。
    fn genfrac(&mut self) -> Node {
        let left = delimiter_text(&self.group_text());
        let right = delimiter_text(&self.group_text());
        let thickness = self.group_text();
        let style = self.group_text();
        let num = self.argument();
        let den = self.argument();
        let display = match style.trim() {
            "0" => Some(true),
            "1" | "2" | "3" => Some(false),
            _ => None,
        };
        let bar = !matches!(thickness.trim(), "" | "0" | "0pt" | "0em" | "0ex" | "0px");
        let frac = Node::Frac(Box::new(num), Box::new(den), bar, display);
        if left.is_empty() && right.is_empty() {
            frac
        } else {
            Node::Fenced(left, Box::new(frac), right)
        }
    }

    /// `\substack{a \\ b}`：在上下标里竖排几行。
    fn substack(&mut self) -> Node {
        self.skip_space();
        if self.peek() != Some('{') {
            return Node::empty();
        }
        self.at += 1;
        let rows = self.rows_stop(Stop::CellBrace);
        Node::Grid(Grid {
            rows,
            align: vec!['c'],
            left: String::new(),
            right: String::new(),
            gap: true,
            display: false,
        })
    }

    /// `\begin{…}` 之后：环境的名字、内容，直到 `\end{…}` 为止。
    fn environment(&mut self) -> Node {
        let name = self.group_text();
        let name = name.trim_end_matches('*');
        // 只认子集内的环境名；其余回退整条公式。
        if !matches!(
            name,
            "matrix"
                | "pmatrix"
                | "bmatrix"
                | "Bmatrix"
                | "vmatrix"
                | "Vmatrix"
                | "smallmatrix"
                | "cases"
                | "dcases"
                | "rcases"
                | "array"
                | "aligned"
                | "align"
                | "alignat"
                | "alignedat"
                | "split"
                | "eqnarray"
                | "flalign"
                | "gather"
                | "gathered"
                | "equation"
                | "multline"
                | "subarray"
        ) {
            return Node::Error(format!("\\begin{{{name}}}"));
        }
        // 环境可带位置可选参数（`aligned[t]`、`array[t]{cc}`），忽略。
        self.skip_space();
        if self.peek() == Some('[') {
            self.skip_to(']');
        }
        // `array` 写了列格式 `{lcr}`；`alignat` 写了列数。
        let mut align: Vec<char> = Vec::new();
        if name == "array" || name == "alignat" || name == "alignedat" || name == "subarray" {
            let spec = self.group_text();
            align = spec
                .chars()
                .filter(|c| matches!(c, 'l' | 'c' | 'r'))
                .collect();
        }
        let rows = self.rows();
        let (left, right) = match name {
            "pmatrix" => ("(", ")"),
            "bmatrix" => ("[", "]"),
            "Bmatrix" => ("{", "}"),
            "vmatrix" => ("|", "|"),
            "Vmatrix" => ("‖", "‖"),
            "cases" | "dcases" => ("{", ""),
            "rcases" => ("", "}"),
            _ => ("", ""),
        };
        let aligned = matches!(
            name,
            "aligned" | "align" | "alignat" | "alignedat" | "split" | "eqnarray" | "flalign"
        );
        if align.is_empty() {
            align = match name {
                "cases" | "dcases" | "rcases" => vec!['l', 'l'],
                _ if aligned => vec!['r', 'l'],
                _ => vec!['c'],
            };
        }
        Node::Grid(Grid {
            rows,
            align,
            left: left.into(),
            right: right.into(),
            gap: !aligned,
            display: aligned
                || matches!(
                    name,
                    "gather" | "gathered" | "equation" | "multline" | "dcases"
                ),
        })
    }
}

/// `\genfrac` 括号参数里的原文定界符 → 排版用的符号。
fn delimiter_text(raw: &str) -> String {
    let raw = raw.trim();
    match raw {
        "" => String::new(),
        "\\{" | "\\lbrace" => "{".into(),
        "\\}" | "\\rbrace" => "}".into(),
        "\\|" | "\\Vert" | "\\lVert" | "\\rVert" => "‖".into(),
        "\\vert" | "\\lvert" | "\\rvert" => "|".into(),
        other => match other.strip_prefix('\\') {
            Some(name) => table::lookup(name)
                .map(|(text, _)| text.to_owned())
                .unwrap_or_else(|| other.to_owned()),
            None => other.to_owned(),
        },
    }
}

fn spacing_command(name: &str) -> Option<Node> {
    Some(match name {
        "," | "thinspace" => Node::Space(3),
        ":" | ">" | "medspace" => Node::Space(4),
        ";" | "thickspace" => Node::Space(5),
        "!" | "negthinspace" | "negmedspace" | "negthickspace" => Node::Space(0),
        " " | "space" | "nobreakspace" => Node::Space(4),
        "quad" => Node::Space(18),
        "qquad" => Node::Space(36),
        "enspace" | "enskip" => Node::Space(9),
        "hfill" => Node::Space(36),
        _ => return None,
    })
}
