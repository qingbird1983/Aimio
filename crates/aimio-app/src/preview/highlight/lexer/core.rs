// Adapted from plinth-syntax (Apache-2.0, see licenses/plinth/): https://github.com/DEEIX-AI/plinth
use super::*;

impl Lexer<'_> {
    pub(super) fn push(&mut self, start: usize, end: usize, kind: TokenKind) {
        if end > start
            && let Some(tokens) = self.tokens.as_deref_mut()
        {
            tokens.push(Token {
                start: self.base + start,
                end: self.base + end,
                kind,
            });
        }
    }

    pub(super) fn token_count(&self) -> usize {
        self.tokens.as_deref().map_or(0, Vec::len)
    }

    pub(super) fn retag(&mut self, from: usize, kind: TokenKind) {
        if let Some(tokens) = self.tokens.as_deref_mut() {
            for token in &mut tokens[from..] {
                token.kind = kind;
            }
        }
    }

    pub(super) fn line_end(&self, carry: LineState) -> LineState {
        match (carry, self.heredoc) {
            (LineState::Normal, Some(heredoc)) => heredoc,
            (LineState::Normal, None) if self.in_value => LineState::StyleValue,
            (LineState::Normal, None) if self.language.block_scalars => self
                .block_scalar_start()
                .map_or(LineState::Normal, LineState::BlockScalar),
            _ => carry,
        }
    }

    pub(super) fn run(mut self, state: LineState) -> LineState {
        if self.language.markup != Markup::None {
            return self.markup_line(state);
        }

        let n = self.chars.len();

        if self.language.markdown
            && let Some(next) = self.fence(state)
        {
            return next;
        }

        let mut i = match self.resume(state) {
            Ok(i) => i,
            Err(next) => return next,
        };

        if i == 0 {
            if self.language.diff_lines {
                return self.diff_line();
            }

            if self.language.log_lines {
                return self.log_line();
            }

            if self.language.hash_lines
                && let Some(first) = self.chars.iter().position(|c| !c.is_whitespace())
                && self.chars[first] == '#'
                && !matches!(self.chars.get(first + 1), Some('"' | '#' | '['))
            {
                match self.directive(first) {
                    Some(end) => i = end,
                    None => {
                        self.push(first, n, TokenKind::Decorator);
                        return LineState::Normal;
                    }
                }
            }

            if self.language.markdown {
                match self.markdown_block() {
                    Ok(end) => i = end,
                    Err(next) => return next,
                }
            }

            if self.language.section_headers
                && let Some(end) = self.section_header()
            {
                i = end;
            }

            if self.language.stylesheet {
                self.style_line_start(state);
            }

            if i == 0
                && state != LineState::StyleValue
                && !self.language.key_separators.is_empty()
                && let Some(end) = self.key()
            {
                i = end;
                self.selector = false;
                self.in_value = self.language.stylesheet;
            }
        }

        while i < n {
            match self.step(i) {
                Ok(next) => i = next,
                Err(next) => return next,
            }
        }

        self.line_end(LineState::Normal)
    }

    pub(super) fn resume(&mut self, state: LineState) -> Result<usize, LineState> {
        match state {
            LineState::Normal => Ok(0),
            LineState::Heredoc(tag) => Err(self.heredoc_line(tag)),
            LineState::CppRaw(hash) => self.cpp_raw_close(0, 0, hash).ok_or(state),
            LineState::BlockComment { index, depth } => self.comment_close(0, 0, index, depth),
            LineState::LongString(level) => self.long_close(0, 0, level, false),
            LineState::LongComment(level) => self.long_close(0, 0, level, true),
            LineState::Percent { open, depth } => self.percent_close(0, 0, open, depth),
            LineState::BlockScalar(key) => self.block_scalar_line(key),
            _ => match state.span(self.language) {
                Some(span) => self.close(0, 0, &span).ok_or(span.carry),
                None => Ok(0),
            },
        }
    }

    pub(super) fn step(&mut self, i: usize) -> Result<usize, LineState> {
        let language = self.language;
        let n = self.chars.len();

        if language.hash_attributes
            && let Some(end) = self.hash_attribute(i)
        {
            return Ok(end);
        }

        if let Some(comment) = language.long_brackets
            && let Some((end, level, comment)) = self.long_opening(i, comment)
        {
            return self.long_close(i, end, level, comment);
        }

        if let Some((index, len)) = self.comment_opening(i) {
            return self.comment_close(i, i + len, index, 1);
        }

        if language.percent_literals
            && let Some((end, open)) = self.percent_opening(i)
        {
            return self.percent_close(i, end, open, 1);
        }

        if self.at_line_comment(i) {
            self.push(i, n, TokenKind::Comment);
            return Err(self.line_end(LineState::Normal));
        }

        if let Some(marker) = language.line_string
            && starts_with(self.chars, i, marker)
        {
            self.push(i, n, TokenKind::String);
            return Err(self.line_end(LineState::Normal));
        }

        if language.raw_strings == RawStrings::Cpp
            && let Some((open_end, hash)) = self.cpp_raw_opening(i)
        {
            return self
                .cpp_raw_close(i, open_end, hash)
                .ok_or(LineState::CppRaw(hash));
        }

        if let Some((open, span)) = self.opening(i) {
            let before = self.token_count();
            let end = self
                .close(i, i + open, &span)
                .ok_or_else(|| self.line_end(span.carry))?;
            if language.quoted_keys && self.chars[i] == '"' && self.followed_by_colon(end) {
                self.retag(before, TokenKind::Property);
            }
            return Ok(end);
        }

        Ok(self.token(i))
    }

    pub(super) fn directive(&mut self, first: usize) -> Option<usize> {
        let chars = self.chars;
        let blank = |from: usize| {
            from + chars[from..]
                .iter()
                .take_while(|c| c.is_whitespace())
                .count()
        };
        let word = |from: usize| {
            from + chars[from..]
                .iter()
                .take_while(|c| c.is_alphanumeric() || **c == '_')
                .count()
        };
        let start = blank(first + 1);
        let end = word(start);
        let name: String = chars[start..end].iter().collect();
        if !CODE_DIRECTIVES.contains(&name.as_str()) {
            return None;
        }
        self.push(first, end, TokenKind::Decorator);
        let next = blank(end);
        match name.as_str() {
            "define" | "undef" => {
                let name_end = word(next);
                self.push(next, name_end, TokenKind::Function);
                Some(name_end)
            }
            "include" | "include_next" | "import" if chars.get(next) == Some(&'<') => {
                let close = chars[next..].iter().position(|&c| c == '>')?;
                self.push(next, next + close + 1, TokenKind::String);
                Some(next + close + 1)
            }
            _ => Some(end),
        }
    }

    pub(super) fn diff_line(&mut self) -> LineState {
        let line = self.chars;
        let kind =
            if line.starts_with(&['+', '+', '+', ' ']) || line.starts_with(&['-', '-', '-', ' ']) {
                Some(TokenKind::Keyword)
            } else if line.starts_with(&['@', '@']) {
                Some(TokenKind::Function)
            } else {
                match line.first() {
                    Some('+') => Some(TokenKind::Inserted),
                    Some('-') => Some(TokenKind::Deleted),
                    Some('\\') => Some(TokenKind::Comment),
                    _ => None,
                }
            };
        if let Some(kind) = kind {
            self.push(0, line.len(), kind);
        }
        LineState::Normal
    }

    pub(super) fn followed_by_colon(&self, end: usize) -> bool {
        self.chars[end..].iter().find(|c| !c.is_whitespace()) == Some(&':')
    }

    pub(super) fn close(&mut self, start: usize, from: usize, span: &Span) -> Option<usize> {
        let n = self.chars.len();
        let escape = self.language.escape_char;
        let close_len = span.close.chars().count();
        let mut start = start;
        let mut j = from;

        while j < n {
            let c = self.chars[j];
            if let Some((open, closer)) = span.interpolation
                && starts_with(self.chars, j, open)
            {
                if open == "{" && self.chars.get(j + 1) == Some(&'{') {
                    j += 2;
                    continue;
                }
                // 行级负缓存(审计 16·16):确认整行没有该收尾符后不再试扫;
                // 只在「无收尾字符」这一全行事实上置位。
                let end = if self.interp_absent_closer == Some(closer) {
                    None
                } else {
                    self.interpolation(start, j + open.chars().count(), closer)
                };
                if let Some(end) = end {
                    start = end - 1;
                    j = end;
                    continue;
                }
                if self.interp_absent_closer.is_none() && !self.chars[j..].contains(&closer) {
                    self.interp_absent_closer = Some(closer);
                }
            }

            if span.escapes && c == escape {
                let len = escape_len(self.chars, j);
                if span.escape_tokens {
                    self.push(start, j, span.kind);
                    self.push(j, (j + len).min(n), TokenKind::Escape);
                    start = (j + len).min(n);
                }
                j += len.max(2);
            } else if span.variables
                && matches!(c, '$' | '%' | '!')
                && let Some((end, kind)) = self.variable(j, true)
            {
                self.push(start, j, span.kind);
                self.push(j, end, kind);
                start = end;
                j = end;
            } else if starts_with(self.chars, j, span.close) {
                if span.doubled && starts_with(self.chars, j + close_len, span.close) {
                    j += 2 * close_len;
                    continue;
                }
                let end = j + close_len;
                self.push(start, end, span.kind);
                return Some(end);
            } else {
                j += 1;
            }
        }

        self.push(start, n.max(start), span.kind);
        None
    }

    pub(super) fn comment_opening(&self, i: usize) -> Option<(u8, usize)> {
        let language = self.language;
        if language.line_start_comments && i != 0 {
            return None;
        }
        let index = language
            .block_comments
            .iter()
            .position(|(open, _)| starts_with(self.chars, i, open))?;
        let len = language.block_comments[index].0.chars().count();
        Some((u8::try_from(index).ok()?, len))
    }

    pub(super) fn comment_close(
        &mut self,
        start: usize,
        from: usize,
        index: u8,
        depth: u8,
    ) -> Result<usize, LineState> {
        let language = self.language;
        let n = self.chars.len();
        let Some(&(open, close)) = language.block_comments.get(usize::from(index)) else {
            return Ok(from);
        };

        if language.line_start_comments {
            self.push(start, n, TokenKind::Comment);
            return if from == 0 && starts_with(self.chars, 0, close) {
                Ok(n)
            } else {
                Err(LineState::BlockComment { index, depth })
            };
        }

        let mut depth = depth;
        let mut j = from;
        while j < n {
            if language.nested_comments && starts_with(self.chars, j, open) {
                depth = depth.saturating_add(1);
                j += open.chars().count();
            } else if starts_with(self.chars, j, close) {
                j += close.chars().count();
                depth -= 1;
                if depth == 0 {
                    self.push(start, j, TokenKind::Comment);
                    return Ok(j);
                }
            } else {
                j += 1;
            }
        }
        self.push(start, n, TokenKind::Comment);
        Err(LineState::BlockComment { index, depth })
    }

    pub(super) fn at_line_comment(&self, i: usize) -> bool {
        self.language
            .line_comments
            .iter()
            .any(|prefix| starts_with(self.chars, i, prefix))
            && (!self.language.comment_needs_space || i == 0 || self.chars[i - 1].is_whitespace())
    }

    pub(super) fn hash_attribute(&mut self, i: usize) -> Option<usize> {
        let chars = self.chars;
        if chars[i] != '#' {
            return None;
        }
        let open = if chars.get(i + 1) == Some(&'[') {
            i + 2
        } else if starts_with(chars, i + 1, "![") {
            i + 3
        } else {
            return None;
        };
        let end = scan(chars, open, |c| is_name(c) || c == ':' || c == '\\');
        self.push(i, end, TokenKind::Decorator);
        Some(end)
    }

    pub(super) fn prefix(&self, i: usize) -> Prefix {
        let language = self.language;
        let start = self.chars[..i]
            .iter()
            .rposition(|&c| !(is_ident(c) || c == '@'))
            .map_or(0, |s| s + 1);
        if start == i {
            return Prefix::plain(language);
        }
        let mut buf = [0u8; 24];
        let word = ascii_word(&self.chars[start..i], &mut buf, false).unwrap_or("");
        let raw = language.raw_prefixes.contains(&word);
        let interpolated = language.interpolation.is_some_and(|it| {
            if it.prefixes.is_empty() {
                !raw
            } else {
                it.prefixes.contains(&word)
            }
        });
        Prefix { raw, interpolated }
    }

    pub(super) fn opening(&self, i: usize) -> Option<(usize, Span)> {
        let language = self.language;
        let c = self.chars[i];

        if let Some(index) = language
            .block_strings
            .iter()
            .position(|b| starts_with(self.chars, i, b.open))
        {
            let len = language.block_strings[index].open.chars().count();
            return Some((len, block_string_span(language, u8::try_from(index).ok()?)?));
        }

        if language.triple_quotes {
            for (open, single, state) in [
                ("\"\"\"", false, LineState::TripleDouble),
                ("'''", true, LineState::TripleSingle),
            ] {
                if starts_with(self.chars, i, open) {
                    let span = quoted_span(language, open, single, self.prefix(i), state);
                    return Some((3, span));
                }
            }
        }

        if matches!(language.raw_strings, RawStrings::Rust | RawStrings::Swift)
            && let Some((open, state)) = self.raw_opening(i)
        {
            return Some((open, state.span(language)?));
        }

        match c {
            '"' if language.quoted_identifiers => Some((
                1,
                Span {
                    doubled: true,
                    ..literal_span("\"", TokenKind::Property, LineState::Normal)
                },
            )),
            '"' if !language.double_quote_string => None,
            '"' | '\'' if language.prose_quotes && self.after_word(i) => None,
            '"' => {
                let carry = if language.multiline_strings {
                    LineState::DoubleQuote
                } else {
                    LineState::Normal
                };
                Some((1, quoted_span(language, "\"", false, self.prefix(i), carry)))
            }
            '\'' if language.single_quote_string && !self.apostrophe(i) => {
                let carry = if language.multiline_strings {
                    LineState::SingleQuote
                } else {
                    LineState::Normal
                };
                Some((1, quoted_span(language, "'", true, self.prefix(i), carry)))
            }
            '`' if language.backtick_string => Some((1, backtick_span(language))),
            _ => None,
        }
    }

    pub(super) fn after_word(&self, i: usize) -> bool {
        let chars = self.chars;
        let Some(end) = chars[..i].iter().rposition(|c| !c.is_whitespace()) else {
            return false;
        };
        if !is_ident(chars[end]) {
            return false;
        }
        let start = chars[..end]
            .iter()
            .rposition(|&c| !is_ident(c))
            .map_or(0, |k| k + 1);
        let mut buf = [0u8; 24];
        !ascii_word(&chars[start..=end], &mut buf, false)
            .is_some_and(|w| STRING_AFTER_KEYWORDS.contains(&w))
    }
}
