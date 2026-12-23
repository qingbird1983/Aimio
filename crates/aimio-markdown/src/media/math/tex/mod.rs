//! TeX 子集解析：`$…$` / `$$…$$` 里的 LaTeX → 公式树。
//!
//! Adapted from plinth-markdown/src/math.rs (Apache-2.0, see licenses/plinth/).
//! 裁剪：去掉自定义宏表与编辑器实时预览辅助；`\mathbb` 等不再替换成 Unicode 数学字母，
//! 而是保留原字母并记为字体变体，由 KaTeX 对应字体出字形。
//! 适配：未知命令 / 未配对 / 嵌套超限不再局部红字，而是整条公式返回 `Err`（渲染层回退源码）。

mod parser;
mod table;
#[cfg(test)]
mod tests;

pub(crate) use parser::parse_raw;

/// 公式树允许的最大嵌套层数（每个 `{…}`、`\left…\right`、环境、命令参数各算一层）。
pub(crate) const MAX_DEPTH: usize = 100;
/// 单条公式源码上限（字节）：超过直接回退，防病态输入耗时。
pub(crate) const MAX_TEX_BYTES: usize = 16 * 1024;

/// 公式解析/子集失败原因（渲染层据此回退）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TexError {
    /// 源码为空或只有空白。
    Empty,
    /// 源码超过 [`MAX_TEX_BYTES`]。
    TooLong,
    /// 子集外命令、未配对或嵌套超限（附带原文片段）。
    Unsupported(String),
}

/// 符号的类别：决定符号与左右相邻符号之间留多宽的间距（TeX 的规则，见排版部分）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Class {
    /// 普通符号：字母、数字。
    Ord,
    /// 大运算符：`\sum`、`\lim`。
    Op,
    /// 二元运算：`+`、`\times`。
    Bin,
    /// 关系：`=`、`\le`、`\to`。
    Rel,
    /// 左括号。
    Open,
    /// 右括号。
    Close,
    /// 标点：`,`。
    Punct,
}

/// 公式字体变体（映射到 KaTeX 字体栈，见 `preview/fonts.rs`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Font {
    /// 数学变量斜体（KaTeX_Math-Italic）。
    Italic,
    /// 正体（KaTeX_Main-Regular）。
    Roman,
    /// 正体粗体（`\mathbf`）。
    Bold,
    /// 粗斜体（`\boldsymbol`）。
    BoldItalic,
    /// 等宽（`\mathtt`）。
    Mono,
    /// 正文文字（`\text{}` 与 `\mathsf`：系统 UI 字体，含中文）。
    Text,
    /// 双线体（`\mathbb`）。
    DoubleStruck,
    /// 花体（`\mathcal` / `\mathscr`）。
    Calligraphic,
    /// 哥特体（`\mathfrak`）。
    Fraktur,
    /// 无衬线体（`\mathsf`；用系统 UI 字体）。
    SansSerif,
}

/// 重音和上下的线。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Accent {
    /// `\hat`、`\widehat`。
    Hat,
    /// `\check`。
    Check,
    /// `\tilde`、`\widetilde`。
    Tilde,
    /// `\bar`、`\overline`（`wide` 时盖住整个内容）。
    Bar,
    /// `\underline`。
    Underline,
    /// `\vec`、`\overrightarrow`。
    Vec,
    /// `\overleftarrow`。
    LeftArrow,
    /// `\dot`。
    Dot,
    /// `\ddot`。
    DDot,
    /// `\overbrace`。
    OverBrace,
    /// `\underbrace`。
    UnderBrace,
    /// `\acute`。
    Acute,
    /// `\grave`。
    Grave,
    /// `\breve`。
    Breve,
    /// `\mathring`。
    Ring,
    /// `\overleftrightarrow`。
    OverLeftRight,
    /// `\underleftarrow`。
    UnderLeftArrow,
    /// `\underrightarrow`。
    UnderRightArrow,
    /// `\underleftrightarrow`。
    UnderLeftRight,
    /// `\dddot`。
    DDDot,
}

/// 矩阵这类环境的列对齐方式与两侧括号。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Grid {
    /// 各行各格。
    pub(crate) rows: Vec<Vec<Node>>,
    /// 各列的对齐：`l`、`c`、`r`；列数超过列表时按最后一项对齐。
    pub(crate) align: Vec<char>,
    /// 左边的括号（空字符串时不画）。
    pub(crate) left: String,
    /// 右边的括号（空字符串时不画）。
    pub(crate) right: String,
    /// 是否在各列之间留一个字宽的空白（矩阵、`cases` 为 `true`；`aligned` 为 `false`）。
    pub(crate) gap: bool,
    /// 是否按正文的文字大小排版单元格（`cases`、`aligned` 等）。
    pub(crate) display: bool,
}

/// 可随标签伸缩的关系箭头。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Arrow {
    Right,
    Left,
    Both,
    DoubleRight,
    DoubleLeft,
    DoubleBoth,
    Mapsto,
    RightLeft,
    LeftRight,
    RightLeftHarpoons,
    LeftRightHarpoons,
    Equal,
}

/// 公式树的一个节点。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Node {
    /// 一个符号（或者 `\sin` 这类一串字母）。
    Sym(String, Class, Font),
    /// 一串节点，`{}` 包着的一组。
    Row(Vec<Node>),
    /// 分式：分子、分母、是否有分数线（`\binom` 没有）、强制大小。
    Frac(Box<Node>, Box<Node>, bool, Option<bool>),
    /// 根号：开几次方、被开方的。
    Sqrt(Option<Box<Node>>, Box<Node>),
    /// 上下标：底、上标、下标。
    Scripts(Box<Node>, Option<Box<Node>>, Option<Box<Node>>),
    /// 大运算符：符号或名字、是否为放大的符号、上下限位置。
    Op(String, bool, Option<bool>),
    /// `\left( … \right)`：左右括号随内容变高（`.` 为空）。
    Fenced(String, Box<Node>, String),
    /// `\big(` 这类：括号、放大级数（1 至 4）、类别。
    Big(String, u8, Class),
    /// 重音、上下的线和括号。
    Accent(Accent, Box<Node>),
    /// `\overset`、`\underset`：底、上面的、下面的。
    Stack(Box<Node>, Option<Box<Node>>, Option<Box<Node>>),
    /// 关系箭头及其上下标签。
    ExtensibleArrow(Arrow, Box<Node>, Option<Box<Node>>),
    /// 空白，单位为字号的 1/18。
    Space(u16),
    /// 矩阵、`cases`、`aligned` 这类。
    Grid(Grid),
    /// `\displaystyle`（`true`）、`\textstyle`（`false`）之后的部分。
    Style(bool, Box<Node>),
    /// `\color{red}{…}`：颜色（名字或 `#rrggbb`）。
    Color(String, Box<Node>),
    /// 改了类别的（`\mathrel{…}`、`\mathbin{…}`）。
    Class(Class, Box<Node>),
    /// `\boxed{…}`。
    Boxed(Box<Node>),
    /// `\phantom{…}`：只占位置，不绘制。
    Phantom(Box<Node>),
    /// 子集外命令 / 未配对 / 嵌套超限（由 [`parse`] 转成整体失败）。
    Error(String),
}

impl Node {
    /// 空的一组。
    pub(crate) fn empty() -> Node {
        Node::Row(Vec::new())
    }
}

/// 解析一条公式：空白、超长、未知命令等子集外输入返回 `Err`。
pub(crate) fn parse(tex: &str) -> Result<Node, TexError> {
    if tex.len() > MAX_TEX_BYTES {
        return Err(TexError::TooLong);
    }
    if tex.trim().is_empty() {
        return Err(TexError::Empty);
    }
    let node = parse_raw(tex);
    match first_error(&node) {
        Some(error) => Err(TexError::Unsupported(error)),
        None => Ok(node),
    }
}

fn first_error(node: &Node) -> Option<String> {
    match node {
        Node::Error(text) => Some(text.clone()),
        Node::Row(nodes) => nodes.iter().find_map(first_error),
        Node::Frac(a, b, ..) => first_error(a).or_else(|| first_error(b)),
        Node::Scripts(a, sup, sub) => first_error(a)
            .or_else(|| sup.as_deref().and_then(first_error))
            .or_else(|| sub.as_deref().and_then(first_error)),
        Node::Sqrt(i, n) => i
            .as_deref()
            .and_then(first_error)
            .or_else(|| first_error(n)),
        Node::Fenced(_, n, _)
        | Node::Accent(_, n)
        | Node::Style(_, n)
        | Node::Color(_, n)
        | Node::Class(_, n)
        | Node::Boxed(n)
        | Node::Phantom(n) => first_error(n),
        Node::Stack(b, over, under) => first_error(b)
            .or_else(|| over.as_deref().and_then(first_error))
            .or_else(|| under.as_deref().and_then(first_error)),
        Node::ExtensibleArrow(_, over, under) => {
            first_error(over).or_else(|| under.as_deref().and_then(first_error))
        }
        Node::Grid(grid) => grid.rows.iter().flatten().find_map(first_error),
        Node::Sym(..) | Node::Op(..) | Node::Big(..) | Node::Space(..) => None,
    }
}

/// 不在环境里写的多行公式。
pub(super) fn grid(rows: Vec<Vec<Node>>, align: Vec<char>) -> Node {
    Node::Grid(Grid {
        rows,
        align,
        left: String::new(),
        right: String::new(),
        gap: false,
        display: true,
    })
}

/// 把一个字转成符号节点。
pub(super) fn symbol(c: char) -> Node {
    let (text, class, font) = match c {
        'a'..='z' | 'A'..='Z' => (c.to_string(), Class::Ord, Font::Italic),
        'α'..='ω' => (c.to_string(), Class::Ord, Font::Italic),
        '+' => ("+".into(), Class::Bin, Font::Roman),
        '-' => ("−".into(), Class::Bin, Font::Roman),
        '*' => ("∗".into(), Class::Bin, Font::Roman),
        '=' | '<' | '>' | ':' => (c.to_string(), Class::Rel, Font::Roman),
        '(' | '[' => (c.to_string(), Class::Open, Font::Roman),
        ')' | ']' => (c.to_string(), Class::Close, Font::Roman),
        ',' | ';' => (c.to_string(), Class::Punct, Font::Roman),
        '~' => (" ".into(), Class::Ord, Font::Roman),
        _ => (c.to_string(), Class::Ord, Font::Roman),
    };
    Node::Sym(text, class, font)
}

/// 把 `node` 里的字母换成字体 `font`（`\mathbf{x}`、`\mathrm{d}`、`\mathbb{R}`）。
pub(super) fn restyle(node: Node, font: Font) -> Node {
    match node {
        Node::Sym(text, class, old) => {
            // 粗体只管字母、数字：`\mathbf{+}` 还是普通的加号。
            let keep = old == Font::Roman && matches!(class, Class::Bin | Class::Rel);
            Node::Sym(text, class, if keep { old } else { font })
        }
        Node::Row(nodes) => Node::Row(nodes.into_iter().map(|n| restyle(n, font)).collect()),
        Node::Scripts(base, up, down) => Node::Scripts(Box::new(restyle(*base, font)), up, down),
        other => other,
    }
}

/// `\not` 后面的符号：有现成的否定符号时用它，否则叠一道斜线。
pub(super) fn negate(s: &str) -> String {
    let negated = match s {
        "=" => "≠",
        "<" => "≮",
        ">" => "≯",
        "≤" => "≰",
        "≥" => "≱",
        "∈" => "∉",
        "∋" => "∌",
        "⊂" => "⊄",
        "⊃" => "⊅",
        "⊆" => "⊈",
        "⊇" => "⊉",
        "≡" => "≢",
        "∼" => "≁",
        "≈" => "≉",
        "≅" => "≇",
        "≃" => "≄",
        "≲" => "≴",
        "≳" => "≵",
        "≺" => "⊀",
        "≻" => "⊁",
        "∣" | "|" => "∤",
        "∥" => "∦",
        "⊢" => "⊬",
        "⊨" => "⊭",
        _ => return format!("{s}\u{338}"),
    };
    negated.to_owned()
}
