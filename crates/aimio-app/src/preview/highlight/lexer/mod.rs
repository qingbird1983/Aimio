// Adapted from plinth-syntax (Apache-2.0, see licenses/plinth/): https://github.com/DEEIX-AI/plinth
//! Generic line lexer adapted from plinth-syntax (Apache-2.0).

mod core;
mod data;
mod log;
mod markdown;
mod markup;
mod more1;
mod shell;
mod strings;
mod style;

use crate::preview::highlight::lang::{
    Heredocs, Language, Markup, RawStrings, Variables, language_at,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineState {
    #[default]
    Normal,
    BlockComment {
        index: u8,
        depth: u8,
    },
    TripleDouble,
    TripleSingle,
    Backtick,
    DoubleQuote,
    SingleQuote,
    /// Rust 原始字符串的跨行状态：`hashes` = `r###"` 的 `#` 数。参数化而不是
    /// 固定三档——旧 `Raw0..Raw2` 让 `r###"…"###`（3 个 `#`）查表落空，字符串从
    /// 首个 `"` 提前闭合、内部引号全错色（审计 13·33）。
    Raw(u8),
    Fence {
        tilde: bool,
        language: u8,
        /// 内嵌语言的跨行状态，`compact` 编码。u32：压缩域要装得下 heredoc
        /// （16 位 tag）等大负载状态——此前是 u8，heredoc / 块标量 / CppRaw 等
        /// 落入 `_ => 0` 被压平，内嵌代码块的跨行着色全错（审计 13·31）。
        inner: u32,
    },
    CppRaw(u16),
    Heredoc(u16),
    LongString(u8),
    LongComment(u8),
    BlockString(u8),
    Percent {
        open: u8,
        depth: u8,
    },
    Tag(u8),
    Embedded {
        script: bool,
        /// 内嵌语言的行首状态，`compact` 编码（同 [`LineState::Fence::inner`]）。
        inner: u32,
    },
    StyleValue,
    BlockScalar(u8),
}

/// 压缩域的高位段标记（审计 13·31）：0x00..=0xFF 是既有单字节编码，新变体各占
/// 一个高位段。Fence 嵌套（markdown 内嵌 markdown）没有编码——递归状态装不下，
/// 降级为 Normal（与旧行为一致，罕见场景）。
const COMPACT_HEREDOC: u32 = 0x0100_0000;
const COMPACT_CPP_RAW: u32 = 0x0200_0000;
const COMPACT_BLOCK_SCALAR: u32 = 0x0300_0000;
const COMPACT_PERCENT: u32 = 0x0400_0000;
const COMPACT_EMBEDDED_SCRIPT: u32 = 0x0500_0000;
const COMPACT_EMBEDDED_STYLE: u32 = 0x0600_0000;
const COMPACT_RAW: u32 = 0x0700_0000;

fn compact(state: LineState) -> u32 {
    match state {
        LineState::Backtick => 1,
        LineState::StyleValue => 2,
        LineState::TripleDouble => 3,
        LineState::TripleSingle => 4,
        LineState::DoubleQuote => 5,
        LineState::SingleQuote => 6,
        LineState::Raw(hashes) if hashes <= 2 => 7 + hashes as u32,
        LineState::Raw(hashes) => COMPACT_RAW | hashes as u32,
        LineState::BlockString(index) if index < 0x10 => 0x10 | index as u32,
        LineState::Tag(kind) if kind < 0x10 => 0x20 | kind as u32,
        LineState::BlockComment { index, depth } if index < 8 && depth < 8 => {
            0x40 | (index as u32) << 3 | depth as u32
        }
        LineState::LongString(level) if level < 0x40 => 0x80 | level as u32,
        LineState::LongComment(level) if level < 0x40 => 0xC0 | level as u32,
        LineState::Heredoc(tag) => COMPACT_HEREDOC | tag as u32,
        LineState::CppRaw(hash) => COMPACT_CPP_RAW | hash as u32,
        LineState::BlockScalar(indent) => COMPACT_BLOCK_SCALAR | indent as u32,
        LineState::Percent { open, depth } if open < 8 && depth < 8 => {
            COMPACT_PERCENT | (open as u32) << 3 | depth as u32
        }
        LineState::Embedded {
            script: true,
            inner,
        } => COMPACT_EMBEDDED_SCRIPT | inner,
        LineState::Embedded {
            script: false,
            inner,
        } => COMPACT_EMBEDDED_STYLE | inner,
        _ => 0,
    }
}

fn expand(inner: u32) -> LineState {
    match inner {
        1 => LineState::Backtick,
        2 => LineState::StyleValue,
        3 => LineState::TripleDouble,
        4 => LineState::TripleSingle,
        5 => LineState::DoubleQuote,
        6 => LineState::SingleQuote,
        7 => LineState::Raw(0),
        8 => LineState::Raw(1),
        9 => LineState::Raw(2),
        0x10..=0x1F => LineState::BlockString((inner & 0x0F) as u8),
        0x20..=0x2F => LineState::Tag((inner & 0x0F) as u8),
        0x40..=0x7F => LineState::BlockComment {
            index: ((inner >> 3) & 7) as u8,
            depth: (inner & 7).max(1) as u8,
        },
        0x80..=0xBF => LineState::LongString((inner & 0x3F) as u8),
        0xC0..=0xFF => LineState::LongComment((inner & 0x3F) as u8),
        _ if inner & 0xFF00_0000 == COMPACT_HEREDOC => LineState::Heredoc((inner & 0xFFFF) as u16),
        _ if inner & 0xFF00_0000 == COMPACT_CPP_RAW => LineState::CppRaw((inner & 0xFFFF) as u16),
        _ if inner & 0xFF00_0000 == COMPACT_BLOCK_SCALAR => {
            LineState::BlockScalar((inner & 0xFF) as u8)
        }
        _ if inner & 0xFF00_0000 == COMPACT_PERCENT => LineState::Percent {
            open: ((inner >> 3) & 7) as u8,
            depth: (inner & 7) as u8,
        },
        _ if inner & 0xFF00_0000 == COMPACT_EMBEDDED_SCRIPT => LineState::Embedded {
            script: true,
            inner: inner & 0x00FF_FFFF,
        },
        _ if inner & 0xFF00_0000 == COMPACT_EMBEDDED_STYLE => LineState::Embedded {
            script: false,
            inner: inner & 0x00FF_FFFF,
        },
        _ if inner & 0xFF00_0000 == COMPACT_RAW => LineState::Raw((inner & 0xFF) as u8),
        _ => LineState::Normal,
    }
}

const _: () = assert!(size_of::<LineState>() <= 8);

const HEREDOC_DASH: u16 = 0x8000;
const HEREDOC_QUOTED: u16 = 0x4000;
const HEREDOC_HASH: u16 = 0x3FFF;

/// 0–8 个 `#` 的静态收尾串（Span 借用静态串，零分配；9 个以上的 raw string
/// 不存在于现实代码，`raw_opening` 直接拒绝）。
const RAW_CLOSE: [&str; 9] = [
    "\"",
    "\"#",
    "\"##",
    "\"###",
    "\"####",
    "\"#####",
    "\"######",
    "\"#######",
    "\"########",
];

const MAX_TEMPLATE_DEPTH: u8 = 8;

const STRING_AFTER_KEYWORDS: &[&str] = &[
    "return",
    "from",
    "import",
    "export",
    "module",
    "default",
    "as",
    "assert",
    "with",
    "case",
    "throw",
    "yield",
    "await",
    "typeof",
    "void",
    "delete",
    "in",
    "of",
    "instanceof",
    "new",
    "else",
    "do",
];

const REGEX_AFTER_KEYWORDS: &[&str] = &[
    "return",
    "typeof",
    "instanceof",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "do",
    "else",
    "yield",
    "await",
    "if",
    "unless",
    "while",
    "until",
    "when",
    "and",
    "or",
    "not",
    "split",
    "grep",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// 词法子集不产出此 token;`document_theme` 的配色映射按全枚举穷尽匹配需要它。
    #[allow(dead_code)]
    Text,
    Keyword,
    Builtin,
    Type,
    String,
    Escape,
    Number,
    Comment,
    Function,
    Decorator,
    Property,
    Variable,
    Tag,
    Attribute,
    Heading,
    Emphasis,
    Strong,
    Link,
    Inserted,
    Deleted,
    Warning,
}

const CODE_DIRECTIVES: &[&str] = &[
    "define",
    "undef",
    "if",
    "ifdef",
    "ifndef",
    "elif",
    "elifdef",
    "elifndef",
    "elseif",
    "else",
    "endif",
    "include",
    "include_next",
    "import",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
}

struct Span {
    close: &'static str,
    escapes: bool,
    escape_tokens: bool,
    doubled: bool,
    kind: TokenKind,
    carry: LineState,
    interpolation: Option<(&'static str, char)>,
    variables: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Prefix {
    raw: bool,
    interpolated: bool,
}

impl Prefix {
    fn plain(language: &Language) -> Self {
        Prefix {
            raw: false,
            interpolated: language
                .interpolation
                .is_some_and(|it| it.prefixes.is_empty()),
        }
    }
}

fn quoted_span(
    language: &Language,
    close: &'static str,
    single: bool,
    prefix: Prefix,
    carry: LineState,
) -> Span {
    let escapes = !single || language.single_quote_escapes;
    let interpolation = language
        .interpolation
        .filter(|it| prefix.interpolated && (!single || it.single_quotes));
    let variables = match language.variables {
        Variables::None | Variables::Ruby => false,
        Variables::InStrings => interpolation.is_some(),
        _ => !single && !prefix.raw,
    };
    Span {
        close,
        escapes,
        escape_tokens: escapes && !prefix.raw,
        doubled: language.doubled_quotes,
        kind: TokenKind::String,
        carry,
        interpolation: interpolation.map(|it| (it.open, it.close)),
        variables,
    }
}

fn literal_span(close: &'static str, kind: TokenKind, carry: LineState) -> Span {
    Span {
        close,
        escapes: false,
        escape_tokens: false,
        doubled: false,
        kind,
        carry,
        interpolation: None,
        variables: false,
    }
}

impl LineState {
    fn span(self, language: &Language) -> Option<Span> {
        let plain = Prefix::plain(language);
        match self {
            LineState::TripleDouble => Some(quoted_span(language, "\"\"\"", false, plain, self)),
            LineState::TripleSingle => Some(quoted_span(language, "'''", true, plain, self)),
            LineState::DoubleQuote => Some(quoted_span(language, "\"", false, plain, self)),
            LineState::SingleQuote => Some(quoted_span(language, "'", true, plain, self)),
            LineState::Backtick => Some(backtick_span(language)),
            LineState::Raw(hashes) => {
                let close = RAW_CLOSE.get(hashes as usize)?;
                Some(literal_span(close, TokenKind::String, self))
            }
            LineState::BlockString(index) => block_string_span(language, index),
            _ => None,
        }
    }
}

fn backtick_span(language: &Language) -> Span {
    if language.quoted_identifiers {
        return literal_span("`", TokenKind::Property, LineState::Normal);
    }
    Span {
        close: "`",
        escapes: language.backtick_escapes,
        escape_tokens: language.backtick_escapes,
        doubled: false,
        kind: TokenKind::String,
        carry: LineState::Backtick,
        interpolation: language.template_interpolation.then_some(("${", '}')),
        variables: !matches!(
            language.variables,
            Variables::None | Variables::InStrings | Variables::Ruby
        ),
    }
}

fn block_string_span(language: &Language, index: u8) -> Option<Span> {
    let block = language.block_strings.get(usize::from(index))?;
    let interpolation = language.interpolation.filter(|_| block.interpolate);
    Some(Span {
        close: block.close,
        escapes: false,
        escape_tokens: false,
        doubled: language.doubled_quotes,
        kind: TokenKind::String,
        carry: LineState::BlockString(index),
        interpolation: interpolation.map(|it| (it.open, it.close)),
        variables: block.interpolate && language.variables != Variables::None,
    })
}

pub(super) fn highlight_line(
    language: &Language,
    chars: &[char],
    state: LineState,
    tokens: &mut Vec<Token>,
) -> LineState {
    tokens.clear();
    Lexer::new(language, chars, Some(tokens), 0).run(state)
}

struct Lexer<'a> {
    pub(super) language: &'a Language,
    pub(super) chars: &'a [char],
    pub(super) tokens: Option<&'a mut Vec<Token>>,
    pub(super) base: usize,
    pub(super) depth: u8,
    pub(super) closes_known: bool,
    pub(super) heredoc: Option<LineState>,
    pub(super) selector: bool,
    pub(super) expect_property: bool,
    pub(super) table_row: bool,
    pub(super) in_value: bool,
    /// 强调匹配的负缓存 `(mark, len)`：本行内该 (标记, 长度) 的开头已确认找不到
    /// 等长收尾。相同参数的后续开头直接短路——否则 `**a **a **a …` 这类病态行上
    /// 每个 mark 位置都重新扫到行尾，O(n²)（审计 13·35）。合法输入不受影响：
    /// 不同 (mark, len) 的配对照常尝试。每行新建 Lexer，天然行内有效。
    /// 审计 16·16：改 4 槽环形——单槽会被交替 (mark, len) 互相驱逐退回 O(n²)。
    pub(super) emphasis_dead: Vec<(char, usize)>,
    /// 本行内没有 `>`：`<` 的自动链接/HTML 标签全部短路（审计 16·16）。
    pub(super) angle_no_close: bool,
    /// 本行内没有 `]`：`[` 的链接全部短路；由失败路径确认后置位（审计 16·16）。
    pub(super) link_close_absent: bool,
    /// 本行内没有该收尾符：模板串插值试扫全部短路（审计 16·16）。
    pub(super) interp_absent_closer: Option<char>,
}

impl<'a> Lexer<'a> {
    fn new(
        language: &'a Language,
        chars: &'a [char],
        tokens: Option<&'a mut Vec<Token>>,
        base: usize,
    ) -> Self {
        Lexer {
            language,
            chars,
            tokens,
            base,
            depth: 0,
            closes_known: false,
            heredoc: None,
            selector: false,
            expect_property: false,
            in_value: false,
            table_row: false,
            emphasis_dead: Vec::new(),
            angle_no_close: false,
            link_close_absent: false,
            interp_absent_closer: None,
        }
    }
}

pub(super) fn escape_len(chars: &[char], j: usize) -> usize {
    let hex =
        |from: usize, max: usize| scan(chars, from, |c| c.is_ascii_hexdigit()).min(from + max) - j;
    match chars.get(j + 1) {
        None => 1,
        Some('x') => hex(j + 2, 2),
        Some('u') if chars.get(j + 2) == Some(&'{') => chars[j + 2..]
            .iter()
            .position(|&c| c == '}')
            .map_or(2, |k| k + 3),
        Some('u') => hex(j + 2, 4),
        Some('U') => hex(j + 2, 8),
        Some(c) if c.is_digit(8) => scan(chars, j + 1, |c| c.is_digit(8)).min(j + 4) - j,
        Some(_) => 2,
    }
}

pub(super) fn starts_with(chars: &[char], i: usize, pattern: &str) -> bool {
    pattern
        .chars()
        .enumerate()
        .all(|(k, p)| chars.get(i + k) == Some(&p))
}

pub(super) fn starts_with_ignore_case(chars: &[char], i: usize, pattern: &str) -> bool {
    pattern
        .chars()
        .enumerate()
        .all(|(k, p)| chars.get(i + k).is_some_and(|c| c.eq_ignore_ascii_case(&p)))
}

pub(super) fn scan(chars: &[char], from: usize, accept: impl Fn(char) -> bool) -> usize {
    from + chars[from.min(chars.len())..]
        .iter()
        .take_while(|&&c| accept(c))
        .count()
}

pub(super) fn ascii_word<'b>(
    chars: &[char],
    buf: &'b mut [u8; 24],
    lowercase: bool,
) -> Option<&'b str> {
    if chars.len() > buf.len() {
        return None;
    }

    for (b, &c) in buf.iter_mut().zip(chars) {
        if !c.is_ascii() {
            return None;
        }

        *b = if lowercase { c.to_ascii_lowercase() } else { c } as u8;
    }

    std::str::from_utf8(&buf[..chars.len()]).ok()
}

pub(super) fn delimiter_hash(word: &[char]) -> u16 {
    let mut hash: u32 = 0x811c_9dc5;
    for &c in word {
        hash ^= c as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    (hash ^ (hash >> 16)) as u16
}

pub(super) fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub(super) fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}

pub(super) fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}
