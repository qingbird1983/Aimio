// Adapted from plinth-syntax (Apache-2.0, see licenses/plinth/): https://github.com/DEEIX-AI/plinth
//! shell 的词法：变量与花括号展开、heredoc 的开始和各行。

use super::*;

impl Lexer<'_> {
    /// 返回 `i` 处变量引用的末尾之后的位置和着色类别；`i` 处不是变量引用时返回 `None`。
    ///
    /// 变量的写法见 [`Variables`]。
    pub(super) fn variable(&self, i: usize) -> Option<(usize, TokenKind)> {
        let chars = self.chars;
        let sigil = chars[i];
        let next = *chars.get(i + 1)?;
        let name_start = |c: char| c.is_alphabetic() || c == '_';
        let variable = |end: usize| Some((end, TokenKind::Variable));

        match self.language.variables {
            Variables::None => None,
            Variables::Shell if sigil == '$' => match next {
                '{' => variable(self.shell_braced(i + 2)?),
                c if name_start(c) => variable(scan(chars, i + 2, is_name)),
                // 位置参数只取一位数字：`$10` 是 `$1` 后面跟着 `0`。
                c if c.is_ascii_digit() || matches!(c, '@' | '*' | '#' | '?' | '$' | '!' | '-') => {
                    variable(i + 2)
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// 返回 Shell 的 `${…}` 中 `from`（`${` 之后）起到收尾 `}` 之后的位置。
    ///
    /// 本行内没有收尾时返回 `None`。
    ///
    /// 其中可以嵌套引号和 `${…}`（`${x#"${p}"/}`、`${a:-"b"}`），引号内的 `}` 不收尾。
    pub(super) fn shell_braced(&self, from: usize) -> Option<usize> {
        let chars = self.chars;
        let mut nested = 0usize;
        let mut j = from;
        while j < chars.len() {
            match chars[j] {
                '\\' => j += 1,
                q @ ('\'' | '"') => {
                    let mut k = j + 1;
                    while k < chars.len() && chars[k] != q {
                        k += if q == '"' && chars[k] == '\\' { 2 } else { 1 };
                    }
                    j = k;
                }
                '{' => nested += 1,
                '}' if nested == 0 => return Some(j + 1),
                '}' => nested -= 1,
                _ => {}
            }
            j += 1;
        }
        None
    }

    /// 返回 `i` 处 here 文档开头的末尾之后的位置和对应的状态值；`i` 处不是开头时返回 `None`。
    pub(super) fn heredoc_opening(&self, i: usize) -> Option<(usize, u16)> {
        let chars = self.chars;
        if !starts_with(chars, i, "<<") || chars.get(i + 2) == Some(&'<') {
            return None;
        }
        if i > 0 && chars[i - 1] == '<' {
            return None;
        }
        // 算术展开和算术命令中的 `<<` 是左移（`$((a<<b))`、`(( x <<= 2 ))`）：之前有
        // 未配对的 `((`。
        let before = &chars[..i];
        let pairs = |pattern: [char; 2]| before.windows(2).filter(|w| *w == pattern).count();
        if pairs(['(', '(']) > pairs([')', ')']) {
            return None;
        }
        let mut j = i + 2;
        let mut dash = false;
        if chars.get(j) == Some(&'-') {
            dash = true;
            j += 1;
        }
        j = scan(chars, j, |c| c == ' ' || c == '\t');
        let word_char = |c: char| {
            !c.is_whitespace() && !matches!(c, ';' | '|' | '&' | '<' | '>' | '(' | ')' | '\'' | '"')
        };

        let (word, end, quoted) = match *chars.get(j)? {
            q @ ('\'' | '"') => {
                let close = j + 1 + chars[j + 1..].iter().position(|&c| c == q)?;
                (&chars[j + 1..close], close + 1, true)
            }
            '\\' => {
                let end = scan(chars, j + 1, word_char);
                (&chars[j + 1..end], end, true)
            }
            // POSIX shell 的结束标记可以含标点。
            c if c.is_alphabetic() || c == '_' => {
                let end = scan(chars, j, word_char);
                (&chars[j..end], end, false)
            }
            _ => return None,
        };
        if word.is_empty() {
            return None;
        }

        let mut tag = delimiter_hash(word) & HEREDOC_HASH;
        if dash {
            tag |= HEREDOC_DASH;
        }
        if quoted {
            tag |= HEREDOC_QUOTED;
        }
        Some((end, tag))
    }

    /// 处理 here 文档中的一行，返回下一行开头的状态；是结束行时返回 `Normal`，否则返回 `tag`。
    ///
    /// 结束行按整行的散列值判断（见 [`HEREDOC_HASH`]）；`<<-` 时先跳过行首的制表符缩进。
    ///
    /// 结束行按 [`TokenKind::Keyword`] 着色，其余行是内容，按字符串着色。结束标记不带引号时，内容
    /// 中的变量单独着色。
    pub(super) fn heredoc_line(&mut self, tag: u16) -> LineState {
        let chars = self.chars;
        let n = chars.len();
        let from = if tag & HEREDOC_DASH != 0 {
            scan(chars, 0, |c| c == '\t')
        } else {
            0
        };
        let to = n;
        if to > from && delimiter_hash(&chars[from..to]) & HEREDOC_HASH == tag & HEREDOC_HASH {
            self.push(from, to, TokenKind::Keyword);
            return LineState::Normal;
        }

        if tag & HEREDOC_QUOTED != 0 || self.language.variables == Variables::None {
            self.push(0, n, TokenKind::String);
            return LineState::Heredoc(tag);
        }

        let mut start = 0;
        let mut j = 0;
        while j < n {
            if chars[j] == self.language.escape_char {
                j += 2;
            } else if matches!(chars[j], '$' | '%' | '!')
                && let Some((end, kind)) = self.variable(j)
            {
                self.push(start, j, TokenKind::String);
                self.push(j, end, kind);
                start = end;
                j = end;
            } else {
                j += 1;
            }
        }
        self.push(start, n, TokenKind::String);
        LineState::Heredoc(tag)
    }
}
