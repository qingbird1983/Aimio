//! 免费翻译源的结构保护层：只把自然语言送译，Markdown 结构由本层保留。
//!
//! 免费源返回纯文本译文，直接送整段会改坏标题、列表、表格与代码。这里把单元拆成
//! 「保留段」（块前缀、管道、行内代码、URL、链接目标、HTML、转义）与「待译段」，
//! 译文回来后按原模板拼回。已验证的取舍：行内强调符号随文本送译，免费源可能保留也可能
//! 丢失——只影响加粗 / 斜体，不破坏块结构。

use crate::provider::ProviderError;

/// 单个待译段的 UTF-8 字节上限；超过按标点 / 空白切分，避免免费源单请求过大。
///
/// 口径必须按**字节**并与 Google 匿名接口的 URL 限制（`free/google.rs` 曾是 1600 字节）
/// 一致：两层限制曾分别是「1800 字符」与「1600 字节」，600 汉字段（≈1800 字节）绕过
/// 字符预切后被 Google 按字节硬切在句中（审计发现 9）。统一按字节预切后，Google 源
/// 拿到的每段都满足其字节限。已知取舍：Microsoft 源接口是字符口径且上限更高
/// （batch 4500 字符），受此约束只是被切得更细，按序拼回后语义不变。
pub(crate) const MAX_TEXT_BYTES: usize = 1600;

/// 单元里的一个片段：原样保留，或指向 `Prepared::texts` 的待译段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Keep(String),
    Translate(usize),
}

/// 一个单元的送译模板。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prepared {
    lines: Vec<Vec<Segment>>,
    texts: Vec<String>,
}

impl Prepared {
    /// 送译的自然语言片段，按原文顺序。
    pub fn texts(&self) -> &[String] {
        &self.texts
    }

    /// 把译文按模板拼回；段数不符或空译文视为协议失败（不写缓存）。
    pub fn restore(&self, translations: &[String]) -> Result<String, ProviderError> {
        if translations.len() != self.texts.len() {
            return Err(ProviderError::Protocol(format!(
                "free source returned {} of {} segments",
                translations.len(),
                self.texts.len()
            )));
        }
        let mut out = String::new();
        for line in &self.lines {
            for segment in line {
                match segment {
                    Segment::Keep(text) => out.push_str(text),
                    Segment::Translate(index) => {
                        let text = translations[*index].trim();
                        if text.is_empty() {
                            return Err(ProviderError::Protocol(
                                "free source returned an empty segment".to_owned(),
                            ));
                        }
                        out.push_str(text);
                    }
                }
            }
        }
        Ok(out)
    }
}

/// 把 Markdown 单元拆成送译模板。
pub fn prepare(source: &str) -> Prepared {
    let mut lines = Vec::new();
    let mut texts = Vec::new();
    for line in source.split_inclusive('\n') {
        let (body, ending) = split_ending(line);
        let mut segments = Vec::new();
        if body.is_empty() || is_table_alignment(body) {
            push_keep(&mut segments, body);
        } else if is_table_row(body) {
            prepare_table_row(body, &mut segments, &mut texts);
        } else {
            prepare_text_line(body, &mut segments, &mut texts);
        }
        push_keep(&mut segments, ending);
        lines.push(segments);
    }
    Prepared { lines, texts }
}

fn split_ending(line: &str) -> (&str, &str) {
    if let Some(body) = line.strip_suffix("\r\n") {
        (body, "\r\n")
    } else if let Some(body) = line.strip_suffix('\n') {
        (body, "\n")
    } else {
        (line, "")
    }
}

fn prepare_text_line(body: &str, out: &mut Vec<Segment>, texts: &mut Vec<String>) {
    let prefix = block_prefix_len(body);
    push_keep(out, &body[..prefix]);
    prepare_inline(&body[prefix..], out, texts);
}

/// 行首块前缀的字节长度：缩进 + 引用 / 标题 / 列表符号（可叠加）。
fn block_prefix_len(line: &str) -> usize {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
        i += 1;
    }
    loop {
        let before = i;
        if bytes.get(i) == Some(&b'>') {
            i += 1;
            if bytes.get(i) == Some(&b' ') {
                i += 1;
            }
        } else if bytes.get(i) == Some(&b'#') {
            let mut j = i;
            while bytes.get(j) == Some(&b'#') {
                j += 1;
            }
            if (1..=6).contains(&(j - i)) && bytes.get(j) == Some(&b' ') {
                i = j + 1;
            }
        } else if matches!(bytes.get(i), Some(b'-' | b'*' | b'+'))
            && bytes.get(i + 1) == Some(&b' ')
        {
            i += 2;
        } else if bytes.get(i).is_some_and(u8::is_ascii_digit) {
            let mut j = i;
            while bytes.get(j).is_some_and(u8::is_ascii_digit) {
                j += 1;
            }
            if matches!(bytes.get(j), Some(b'.' | b')')) && bytes.get(j + 1) == Some(&b' ') {
                i = j + 2;
            }
        }
        if i == before {
            break;
        }
    }
    i
}

fn is_table_row(body: &str) -> bool {
    let trimmed = body.trim();
    trimmed.contains('|') && (trimmed.starts_with('|') || trimmed.ends_with('|'))
}

fn is_table_alignment(body: &str) -> bool {
    let trimmed = body.trim();
    !trimmed.is_empty()
        && trimmed.contains('-')
        && trimmed
            .chars()
            .all(|ch| matches!(ch, '|' | '-' | ':' | ' ' | '\t'))
        && trimmed.contains('|')
}

fn prepare_table_row(body: &str, out: &mut Vec<Segment>, texts: &mut Vec<String>) {
    let mut cell = String::new();
    let mut i = 0;
    while i < body.len() {
        let ch = body[i..].chars().next().expect("char boundary");
        if ch == '\\' {
            cell.push(ch);
            i += ch.len_utf8();
            if i < body.len() {
                let next = body[i..].chars().next().expect("char boundary");
                cell.push(next);
                i += next.len_utf8();
            }
        } else if ch == '|' {
            prepare_inline(&cell, out, texts);
            cell.clear();
            push_keep(out, "|");
            i += 1;
        } else {
            cell.push(ch);
            i += ch.len_utf8();
        }
    }
    prepare_inline(&cell, out, texts);
}

/// 行内扫描：保护必须原样保留的结构，其余自然语言进入待译段。
fn prepare_inline(text: &str, out: &mut Vec<Segment>, texts: &mut Vec<String>) {
    let mut pending = String::new();
    let mut i = 0;
    while i < text.len() {
        let ch = text[i..].chars().next().expect("char boundary");
        match ch {
            '`' => {
                if let Some(end) = inline_code_end(text, i) {
                    flush(&mut pending, out, texts);
                    push_keep(out, &text[i..end]);
                    i = end;
                } else {
                    pending.push(ch);
                    i += 1;
                }
            }
            '[' => {
                if let Some((label_end, end)) = link_end(text, i) {
                    flush(&mut pending, out, texts);
                    push_keep(out, "[");
                    prepare_inline(&text[i + 1..label_end], out, texts);
                    push_keep(out, &text[label_end..end]);
                    i = end;
                } else {
                    pending.push(ch);
                    i += 1;
                }
            }
            'h' if text[i..].starts_with("http://") || text[i..].starts_with("https://") => {
                let end = url_end(text, i);
                flush(&mut pending, out, texts);
                push_keep(out, &text[i..end]);
                i = end;
            }
            '<' => {
                if let Some(end) = html_tag_end(text, i) {
                    flush(&mut pending, out, texts);
                    push_keep(out, &text[i..end]);
                    i = end;
                    continue;
                }
                pending.push(ch);
                i += 1;
            }
            '\\' => {
                flush(&mut pending, out, texts);
                let end = i
                    + ch.len_utf8()
                    + text[i + ch.len_utf8()..]
                        .chars()
                        .next()
                        .map_or(0, char::len_utf8);
                push_keep(out, &text[i..end]);
                i = end;
            }
            '$' => {
                if let Some(end) = inline_math_end(text, i) {
                    flush(&mut pending, out, texts);
                    push_keep(out, &text[i..end]);
                    i = end;
                } else {
                    pending.push(ch);
                    i += 1;
                }
            }
            _ => {
                pending.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    flush(&mut pending, out, texts);
}

/// 成对反引号（支持多重反引号）；找不到闭合返回 `None`。
fn inline_code_end(text: &str, start: usize) -> Option<usize> {
    let mut ticks = 0;
    for ch in text[start..].chars() {
        if ch == '`' {
            ticks += 1;
        } else {
            break;
        }
    }
    let delim = "`".repeat(ticks);
    let after = start + ticks;
    let offset = text[after..].find(&delim)?;
    Some(after + offset + ticks)
}

/// `[文字](地址)`：返回（`]` 的位置，`)` 之后的位置）；`[` 本身不包含在内。
fn link_end(text: &str, start: usize) -> Option<(usize, usize)> {
    let label_start = start + 1;
    let close = text[label_start..]
        .find(']')
        .map(|offset| label_start + offset)?;
    if text.as_bytes().get(close + 1) != Some(&b'(') {
        return None;
    }
    let mut depth = 1;
    let mut i = close + 2;
    while i < text.len() {
        let ch = text[i..].chars().next()?;
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((close, i + 1));
                }
            }
            '\n' => return None,
            _ => {}
        }
        i += ch.len_utf8();
    }
    None
}

fn url_end(text: &str, start: usize) -> usize {
    let mut end = start;
    for (offset, ch) in text[start..].char_indices() {
        if ch.is_whitespace() || matches!(ch, '<' | '>' | ')' | ']' | '"' | '\'') {
            return start + offset;
        }
        end = start + offset + ch.len_utf8();
    }
    end
}

/// HTML 标签 / 注释 / 自动链接：仅接受 `<` 后紧跟 ASCII 字母、`/` 或 `!` 的同行片段，
/// 避免把 `a < b and c > d` 这类普通比较式吞掉不译。
fn html_tag_end(text: &str, start: usize) -> Option<usize> {
    let next = text[start + 1..].chars().next()?;
    if !(next.is_ascii_alphabetic() || matches!(next, '/' | '!')) {
        return None;
    }
    let offset = text[start..].find('>')?;
    let end = start + offset + 1;
    (!text[start..end].contains('\n')).then_some(end)
}

/// 行内数学公式 `$...$`：开 `$` 后非空白、闭 `$` 前非空白、闭 `$` 后非数字（避免误吞 `$10 or $99`）。
fn inline_math_end(text: &str, start: usize) -> Option<usize> {
    let rest = &text[start + 1..];
    if rest.starts_with('$') || rest.chars().next().is_none_or(char::is_whitespace) {
        return None;
    }
    let offset = rest.find('$')?;
    let inner = &rest[..offset];
    if inner.is_empty()
        || inner.contains('\n')
        || inner.chars().next_back().is_none_or(char::is_whitespace)
    {
        return None;
    }
    let end = start + 1 + offset + 1;
    if text[end..]
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_digit())
    {
        return None;
    }
    (end - start <= 200).then_some(end)
}

fn flush(pending: &mut String, out: &mut Vec<Segment>, texts: &mut Vec<String>) {
    if pending.is_empty() {
        return;
    }
    if pending.trim().is_empty() {
        push_keep(out, pending);
        pending.clear();
        return;
    }
    let leading = pending.len() - pending.trim_start().len();
    let trailing = pending.trim_end().len();
    let leading_text = pending[..leading].to_owned();
    let trailing_text = pending[trailing..].to_owned();
    let core = pending[leading..trailing].to_owned();
    pending.clear();

    push_keep(out, &leading_text);
    // 纯标点 / 符号不单独送译：紧跟上一段时并进去，否则原样保留。
    if !core.chars().any(char::is_alphanumeric) {
        match out.last_mut() {
            Some(Segment::Translate(index)) => texts[*index].push_str(&core),
            _ => push_keep(out, &core),
        }
    } else {
        for piece in split_long(&core) {
            texts.push(piece.to_owned());
            out.push(Segment::Translate(texts.len() - 1));
        }
    }
    push_keep(out, &trailing_text);
}

/// 超长文本按标点 / 空白切分（预算按 UTF-8 字节计），尽量避免把一句话硬切两半；
/// 回退切点取字符边界，绝不把多字节字符切进两块。Google 源与本函数共用同一预算
/// （[`MAX_TEXT_BYTES`]），因此 prepare 的输出直接满足 Google 的字节限。
fn split_long(text: &str) -> Vec<&str> {
    if text.len() <= MAX_TEXT_BYTES {
        return vec![text];
    }
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut count = 0;
    let mut last_break = None;
    for (offset, ch) in text.char_indices() {
        // 加入当前字符会越过预算时先切一刀：优先标点 / 空白，否则切在当前字符前
        // （天然是字符边界）——切块严格不超过预算，也不会膨胀。
        if count + ch.len_utf8() > MAX_TEXT_BYTES {
            let end = last_break.filter(|end| *end > start).unwrap_or(offset);
            pieces.push(&text[start..end]);
            start = end;
            // 当前字符未计入切块，重置计数后照常累加。
            count = text[start..offset].len();
            last_break = None;
        }
        count += ch.len_utf8();
        if ch.is_whitespace()
            || matches!(
                ch,
                '。' | '！' | '？' | '，' | '；' | '.' | '!' | '?' | ',' | ';'
            )
        {
            last_break = Some(offset + ch.len_utf8());
        }
    }
    if start < text.len() {
        pieces.push(&text[start..]);
    }
    pieces
}

fn push_keep(out: &mut Vec<Segment>, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(Segment::Keep(last)) = out.last_mut() {
        last.push_str(text);
    } else {
        out.push(Segment::Keep(text.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(source: &str, translated: &[&str]) -> String {
        let prepared = prepare(source);
        assert_eq!(
            prepared.texts().len(),
            translated.len(),
            "segments: {:?}",
            prepared.texts()
        );
        let owned: Vec<String> = translated.iter().map(|text| (*text).to_owned()).collect();
        prepared.restore(&owned).expect("restore")
    }

    #[test]
    fn heading_keeps_the_hash_prefix_out_of_translation() {
        let prepared = prepare("# Hello **world**\n");
        assert_eq!(prepared.texts(), ["Hello **world**"]);
        assert_eq!(round_trip("# Hello\n", &["你好"]), "# 你好\n");
    }

    #[test]
    fn list_and_quote_prefixes_are_kept() {
        assert_eq!(
            round_trip("- item one\n> quoted\n", &["项目一", "引用"]),
            "- 项目一\n> 引用\n"
        );
        assert_eq!(
            round_trip("1. first\n2) second\n", &["第一", "第二"]),
            "1. 第一\n2) 第二\n"
        );
    }

    #[test]
    fn nested_prefixes_survive() {
        assert_eq!(round_trip("> - nested\n", &["嵌套"]), "> - 嵌套\n");
    }

    #[test]
    fn inline_code_and_links_are_protected() {
        let prepared = prepare("Use `code()` in [guide](https://example.com/a).\n");
        assert_eq!(prepared.texts(), ["Use", "in", "guide"]);
        assert_eq!(
            round_trip(
                "Use `code()` in [guide](https://example.com/a).\n",
                &["使用", "在", "指南"]
            ),
            "使用 `code()` 在 [指南](https://example.com/a).\n"
        );
    }

    #[test]
    fn bare_urls_and_escapes_are_protected() {
        let prepared = prepare("See https://example.com/x and \\*literal\\*.\n");
        assert_eq!(prepared.texts(), ["See", "and", "literal"]);
        assert_eq!(
            round_trip(
                "See https://example.com/x and \\*literal\\*.\n",
                &["见", "与", "字面"]
            ),
            "见 https://example.com/x 与 \\*字面\\*.\n"
        );
    }

    #[test]
    fn table_pipes_and_alignment_row_are_kept() {
        let source = "| Name | Value |\n|---|---|\n| a | 1 |\n";
        let prepared = prepare(source);
        assert_eq!(prepared.texts(), ["Name", "Value", "a", "1"]);
        assert_eq!(
            round_trip(source, &["名称", "数值", "甲", "一"]),
            "| 名称 | 数值 |\n|---|---|\n| 甲 | 一 |\n"
        );
    }

    #[test]
    fn long_segments_are_split_but_reassembled() {
        let source = format!("{}\n", "a ".repeat(1200));
        let prepared = prepare(&source);
        assert!(prepared.texts().len() > 1);
        let filled: Vec<String> = prepared.texts().iter().map(|_| "字".to_owned()).collect();
        let restored = prepared.restore(&filled).expect("restore");
        assert!(restored.trim_end().starts_with('字'), "{restored}");
        assert!(restored.trim_end().ends_with('字'), "{restored}");
    }

    #[test]
    fn mismatched_segment_count_is_a_protocol_error() {
        let prepared = prepare("a b\n");
        let err = prepared.restore(&[]).unwrap_err();
        assert!(matches!(err, ProviderError::Protocol(_)));
    }

    #[test]
    fn empty_translation_is_a_protocol_error() {
        let prepared = prepare("hello\n");
        let err = prepared.restore(&["   ".to_owned()]).unwrap_err();
        assert!(matches!(err, ProviderError::Protocol(_)));
    }

    #[test]
    fn plain_text_without_markup_round_trips_whole() {
        let prepared = prepare("This is a plain sentence.\n");
        assert_eq!(prepared.texts(), ["This is a plain sentence."]);
        assert_eq!(
            prepared
                .restore(&["这是一句话。".to_owned()])
                .expect("restore"),
            "这是一句话。\n"
        );
    }

    #[test]
    fn angle_brackets_in_comparisons_are_translated_while_html_tags_stay_kept() {
        let cmp = prepare("Check a < b and c > d here.\n");
        assert_eq!(cmp.texts(), ["Check a < b and c > d here."]);

        let html = prepare("Click <b>here</b> now.\n");
        assert_eq!(html.texts(), ["Click", "here", "now."]);
    }

    #[test]
    fn currency_dollars_are_translated_while_inline_math_is_kept() {
        let money = prepare("It costs $10 or $99 today.\n");
        assert_eq!(money.texts(), ["It costs $10 or $99 today."]);

        let math = prepare("Let $x + 1$ be positive.\n");
        assert_eq!(math.texts(), ["Let", "be positive."]);
    }

    #[test]
    fn split_long_budgets_by_bytes_and_never_splits_a_char() {
        // 600 汉字 ≈1800 字节：按字节预算（1600）必须预切；字符口径（1800）下不会
        // 预切，Google 侧会再按字节硬切在句中（审计发现 9）。任何切点都必须落在
        // 字符边界——不存在「一个多字节字符被切进两块」。
        let text = "汉".repeat(600);
        let pieces = split_long(&text);
        assert!(pieces.len() > 1, "must split by the byte budget");
        for piece in &pieces {
            assert!(piece.len() <= MAX_TEXT_BYTES, "{} bytes", piece.len());
        }
        assert_eq!(pieces.concat(), text);
    }

    #[test]
    fn split_long_prefers_sentence_punctuation_within_the_byte_budget() {
        // 带句号的长段（70 句 ≈2100 字节）：非末块的切点应落在句号之后，不在句中。
        let text = "这是第五个测试句子。".repeat(70);
        let pieces = split_long(&text);
        assert!(pieces.len() > 1);
        for piece in &pieces {
            assert!(piece.len() <= MAX_TEXT_BYTES, "{} bytes", piece.len());
        }
        assert_eq!(pieces.concat(), text);
        for piece in &pieces[..pieces.len() - 1] {
            assert!(
                piece.ends_with('。'),
                "piece cut mid-sentence ({} chars)",
                piece.chars().count()
            );
        }
    }

    #[test]
    fn multibyte_whitespace_splits_without_breaking_chars() {
        // 全角 / 不换行空格是合法切点（whitespace）：扫描走 char_indices、切点按
        // len_utf8 推进，多字节空白不会断在字符中间（原 Google 私有切分的既有覆盖）。
        for space in ["\u{3000}", "\u{00A0}"] {
            let text = format!("这是一段包含多字节空白的文本{space}").repeat(120);
            let pieces = split_long(&text);
            assert!(pieces.len() > 1);
            assert!(pieces.iter().all(|piece| piece.len() <= MAX_TEXT_BYTES));
            assert_eq!(pieces.concat(), text);
        }
    }

    #[test]
    fn split_long_respects_byte_budget_after_fallback_break() {
        // 前部有空白随后连续 3000 个无空白字符：回退切分后若计数清零，第二段会膨胀到 3000 字节。
        let text = format!("hello {}", "w".repeat(3000));
        let pieces = split_long(&text);
        assert_eq!(pieces.concat(), text);
        for piece in &pieces {
            assert!(
                piece.len() <= MAX_TEXT_BYTES,
                "piece {} bytes exceeded {}",
                piece.len(),
                MAX_TEXT_BYTES
            );
        }
    }
}
