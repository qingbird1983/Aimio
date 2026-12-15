// Adapted from plinth-syntax (Apache-2.0, see licenses/plinth/): https://github.com/DEEIX-AI/plinth
use super::*;

impl Lexer<'_> {
    pub(super) fn token(&mut self, i: usize) -> usize {
        let language = self.language;
        let chars = self.chars;
        let n = chars.len();
        let c = chars[i];

        if language.markdown
            && let Some(end) = self.markdown_inline(i)
        {
            return end;
        }

        if language.stylesheet
            && let Some(end) = self.style_token(i)
        {
            return end;
        }

        if c == '\\' && language.backslash_commands {
            let end = scan(chars, i + 1, char::is_alphabetic);
            if end > i + 1 {
                self.push(i, end, TokenKind::Keyword);
                return end;
            }
            return i + 2;
        }

        if c == language.escape_char && language.code_escapes {
            return i + 2;
        }

        if matches!(c, '$' | '@' | '%' | '!')
            && let Some((end, kind)) = self.variable(i, false)
        {
            self.push(i, end, kind);
            return end;
        }

        if c == '<'
            && language.heredocs != Heredocs::None
            && let Some((end, tag)) = self.heredoc_opening(i)
        {
            self.push(i, end, TokenKind::Keyword);
            self.heredoc.get_or_insert(LineState::Heredoc(tag));
            return end;
        }

        if c == '/'
            && language.regex_literals
            && let Some(end) = self.regex(i)
        {
            self.push(i, end, TokenKind::String);
            return end;
        }

        if c == ':'
            && language.colon_symbols
            && let Some(end) = self.symbol(i)
        {
            self.push(i, end, TokenKind::Variable);
            return end;
        }

        if c == '\'' && !language.single_quote_string && language.code_tokens {
            let end = if chars.get(i + 1) == Some(&'\\') {
                (i + 3..n.min(i + 12))
                    .find(|&j| chars[j] == '\'')
                    .map(|j| j + 1)
            } else if chars.get(i + 2) == Some(&'\'') {
                Some(i + 3)
            } else {
                None
            };

            if let Some(end) = end {
                self.push(i, end, TokenKind::String);
                return end;
            }

            return i + 1;
        }

        if c == '@' && language.decorators && chars.get(i + 1).is_some_and(|&c| is_ident_start(c)) {
            let end = scan(chars, i + 1, |c| is_ident(c) || c == '.');
            self.push(i, end, TokenKind::Decorator);
            return end;
        }

        if c.is_ascii_digit() && language.code_tokens && (i == 0 || !is_ident(chars[i - 1])) {
            return self.number(i);
        }

        if is_ident_start(c) {
            let end = scan(chars, i + 1, is_ident);

            if self.tokens.is_some()
                && let Some(kind) = self.classify(i, end)
            {
                self.push(i, end, kind);
            }

            return end;
        }

        i + 1
    }

    pub(super) fn number(&mut self, i: usize) -> usize {
        let chars = self.chars;
        let digits = |from| scan(chars, from, |c| c.is_ascii_alphanumeric() || c == '_');
        let dot_digit = |at: usize| {
            chars.get(at) == Some(&'.') && chars.get(at + 1).is_some_and(char::is_ascii_digit)
        };
        let mut end = digits(i + 1);
        if dot_digit(end) {
            end = digits(end + 1);
        }
        let mut version = i > 0 && chars[i - 1] == '@';
        while dot_digit(end) {
            version = true;
            end = digits(end + 1);
        }
        if !version {
            self.push(i, end, TokenKind::Number);
        }
        end
    }

    pub(super) fn classify(&self, start: usize, end: usize) -> Option<TokenKind> {
        let language = self.language;
        let mut buf = [0u8; 24];

        if let Some(word) = ascii_word(&self.chars[start..end], &mut buf, language.ignore_case) {
            if language.keywords.contains(&word) {
                return Some(TokenKind::Keyword);
            }

            if language.builtins.contains(&word) {
                return Some(TokenKind::Builtin);
            }
        }

        let name = &self.chars[start..end];
        if language.capitalized_types
            && name[0].is_uppercase()
            && name.iter().any(|c| c.is_lowercase())
        {
            return Some(TokenKind::Type);
        }

        if !language.code_tokens || name == ['$'] {
            return None;
        }

        if language.macros
            && self.chars.get(end) == Some(&'!')
            && matches!(self.chars.get(end + 1), Some('(' | '[' | '{'))
        {
            return Some(TokenKind::Function);
        }

        let next = self.chars[end..].iter().find(|&&c| c != ' ' && c != '\t');
        (next == Some(&'(')).then_some(TokenKind::Function)
    }

    pub(super) fn symbol(&self, i: usize) -> Option<usize> {
        let chars = self.chars;
        if i > 0 && (is_ident(chars[i - 1]) || chars[i - 1] == ':') {
            return None;
        }
        let operator = scan(chars, i + 1, |c| "+-*/%<>=!~`[]^&|".contains(c));
        if operator > i + 1 && !matches!(chars.get(i + 1), Some('=' | '>' | '[')) {
            return Some(operator);
        }
        if !chars
            .get(i + 1)
            .is_some_and(|&c| c.is_alphabetic() || c == '_')
        {
            return None;
        }
        let end = scan(chars, i + 1, |c| is_name(c) || c == '-');
        Some(end + usize::from(matches!(chars.get(end), Some('?' | '!'))))
    }
}
