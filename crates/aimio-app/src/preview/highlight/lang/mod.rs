// Adapted from plinth-syntax (Apache-2.0, see licenses/plinth/): https://github.com/DEEIX-AI/plinth
//! Language rules trimmed/adapted from plinth-syntax (Apache-2.0).
#![allow(dead_code)]
//! Selected languages: Python, Rust, JavaScript, TypeScript, Go, C, C++, Java,
//! Shell, TOML, YAML, JSON, HTML, CSS, SQL, Markdown, Mermaid.

mod code;
mod data;

use code::*;
use data::*;

#[allow(dead_code)]
#[derive(Debug)]
pub struct Language {
    pub id: &'static str,
    pub name: &'static str,
    pub extensions: &'static [&'static str],
    pub file_names: &'static [&'static str],
    pub name_prefixes: &'static [&'static str],
    pub interpreters: &'static [&'static str],
    pub keywords: &'static [&'static str],
    pub builtins: &'static [&'static str],
    pub ignore_case: bool,
    pub line_comments: &'static [&'static str],
    pub comment_needs_space: bool,
    pub block_comments: &'static [(&'static str, &'static str)],
    pub nested_comments: bool,
    pub line_start_comments: bool,
    pub double_quote_string: bool,
    pub triple_quotes: bool,
    pub multiline_strings: bool,
    pub single_quote_string: bool,
    pub escape_char: char,
    pub doubled_quotes: bool,
    pub single_quote_escapes: bool,
    pub apostrophes: bool,
    pub backtick_string: bool,
    pub backtick_escapes: bool,
    pub template_interpolation: bool,
    pub interpolation: Option<Interpolation>,
    pub raw_prefixes: &'static [&'static str],
    pub block_strings: &'static [BlockString],
    pub long_brackets: Option<&'static str>,
    pub line_string: Option<&'static str>,
    pub regex_literals: bool,
    pub markdown: bool,
    pub code_tokens: bool,
    pub surround: &'static [char],
    pub raw_strings: RawStrings,
    pub code_escapes: bool,
    pub variables: Variables,
    pub heredocs: Heredocs,
    pub decorators: bool,
    pub hash_attributes: bool,
    pub hash_lines: bool,
    pub diff_lines: bool,
    pub log_lines: bool,
    pub key_separators: &'static [char],
    pub section_headers: bool,
    pub quoted_keys: bool,
    pub quoted_identifiers: bool,
    pub markup: Markup,
    pub script_tags: &'static [&'static str],
    pub stylesheet: bool,
    pub colon_symbols: bool,
    pub block_scalars: bool,
    pub prose_quotes: bool,
    pub name_chars: &'static [char],
    pub name_sigils: &'static [char],
    pub name_suffixes: &'static [char],
    pub percent_literals: bool,
    pub backslash_commands: bool,
    pub capitalized_types: bool,
    pub macros: bool,
    pub indent_after: &'static [char],
    pub tag_indent: bool,
    pub indent_unit: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawStrings {
    None,
    Rust,
    Cpp,
    Swift,
}

#[derive(Debug, Clone, Copy)]
pub struct Interpolation {
    pub open: &'static str,
    pub close: char,
    pub prefixes: &'static [&'static str],
    pub single_quotes: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct BlockString {
    pub open: &'static str,
    pub close: &'static str,
    pub interpolate: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heredocs {
    None,
    Shell,
    Compact,
    Php,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    None,
    Xml,
    Html,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variables {
    None,
    Shell,
    Make,
    Dollar,
    InStrings,
    Ruby,
    Batch,
}

const fn concat_keywords<const N: usize>(
    first: &[&'static str],
    second: &[&'static str],
) -> [&'static str; N] {
    let mut out = [""; N];
    let mut i = 0;
    while i < first.len() {
        out[i] = first[i];
        i += 1;
    }
    let mut j = 0;
    while j < second.len() {
        out[first.len() + j] = second[j];
        j += 1;
    }
    out
}

const BASE: Language = Language {
    id: "text",
    name: "Plain Text",
    extensions: &[],
    file_names: &[],
    name_prefixes: &[],
    interpreters: &[],
    keywords: &[],
    builtins: &[],
    ignore_case: false,
    line_comments: &[],
    comment_needs_space: false,
    block_comments: &[],
    nested_comments: false,
    line_start_comments: false,
    triple_quotes: false,
    multiline_strings: false,
    double_quote_string: false,
    single_quote_string: false,
    single_quote_escapes: true,
    escape_char: '\\',
    doubled_quotes: false,
    apostrophes: false,
    backtick_string: false,
    backtick_escapes: false,
    template_interpolation: false,
    interpolation: None,
    raw_prefixes: &[],
    block_strings: &[],
    long_brackets: None,
    line_string: None,
    regex_literals: false,
    markdown: false,
    code_tokens: false,
    surround: &[],
    raw_strings: RawStrings::None,
    code_escapes: false,
    variables: Variables::None,
    heredocs: Heredocs::None,
    decorators: false,
    hash_attributes: false,
    hash_lines: false,
    diff_lines: false,
    log_lines: false,
    key_separators: &[],
    section_headers: false,
    quoted_keys: false,
    quoted_identifiers: false,
    markup: Markup::None,
    script_tags: &["script"],
    stylesheet: false,
    colon_symbols: false,
    percent_literals: false,
    name_chars: &[],
    name_sigils: &[],
    name_suffixes: &[],
    block_scalars: false,
    prose_quotes: false,
    backslash_commands: false,
    capitalized_types: false,
    macros: false,
    indent_after: &[],
    tag_indent: false,
    indent_unit: "    ",
};

const CODE: Language = Language {
    double_quote_string: true,
    code_tokens: true,
    ..BASE
};

const C_COMMENTS: &[(&str, &str)] = &[("/*", "*/")];
const BRACKETS: &[char] = &['{', '(', '['];

static MERMAID: Language = Language {
    id: "mermaid",
    name: "Mermaid",
    extensions: &["mmd", "mermaid"],
    ..BASE
};

static ALL: &[&Language] = &[
    &PYTHON,
    &RUST,
    &TYPESCRIPT,
    &JAVASCRIPT,
    &GO,
    &C,
    &CPP,
    &JAVA,
    &SHELL,
    &TOML,
    &YAML,
    &JSON,
    &HTML,
    &CSS,
    &SQL,
    &MARKDOWN,
];

pub(crate) fn languages() -> &'static [&'static Language] {
    ALL
}

pub(crate) fn find(key: &str) -> Option<&'static Language> {
    ALL.iter()
        .find(|l| l.id.eq_ignore_ascii_case(key) || l.name.eq_ignore_ascii_case(key))
        .copied()
}

pub(crate) fn embedded(script: bool) -> &'static Language {
    if script { &TYPESCRIPT } else { &CSS }
}

const FENCE_ALIASES: &[(&str, &str)] = &[
    ("bash", "shell"),
    ("sh", "shell"),
    ("zsh", "shell"),
    ("sequel", "sql"),
    ("js", "javascript"),
    ("ts", "typescript"),
    ("py", "python"),
    ("rs", "rust"),
    ("yml", "yaml"),
    ("md", "markdown"),
    ("golang", "go"),
    ("c++", "cpp"),
    ("console", "shell"),
    ("text", "text"),
];

pub(crate) fn resolve_fence(info: &str) -> Option<&'static Language> {
    let word = info
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '{' | '}'))
        .find(|w| !w.is_empty())?
        .trim_start_matches('.');
    find(word)
        .or_else(|| {
            FENCE_ALIASES
                .iter()
                .find(|(alias, _)| alias.eq_ignore_ascii_case(word))
                .and_then(|(_, id)| find(id))
        })
        .or_else(|| {
            let lower = word.to_ascii_lowercase();
            ALL.iter()
                .find(|l| {
                    l.extensions
                        .iter()
                        .any(|ext| ext.eq_ignore_ascii_case(&lower))
                })
                .copied()
        })
}

pub(crate) fn fence_language(info: &str) -> Option<u8> {
    let language = resolve_fence(info)?;
    let index = ALL.iter().position(|l| std::ptr::eq(*l, language))?;
    u8::try_from(index).ok()
}

pub(crate) fn language_at(index: u8) -> Option<&'static Language> {
    ALL.get(usize::from(index)).copied()
}
