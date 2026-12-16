//! 行内标记扫描器：给定文本与起始偏移，判定行内代码 / 链接 / 裸地址 / HTML /
//! 行内数学的结束位置。只做定位，不做分段——分段与文本抽取在 `markup` 的
//! `prepare_inline` 里。

/// 成对反引号（支持多重反引号）；找不到闭合返回 `None`。
pub(crate) fn inline_code_end(text: &str, start: usize) -> Option<usize> {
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
pub(crate) fn link_end(text: &str, start: usize) -> Option<(usize, usize)> {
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

/// `[label][ref]` 引用式链接：返回（label 的 `]` 位置，整段结束位置）。
/// 引用标识符 `[ref]` 必须原样保留，只有 label 参与翻译。
pub(crate) fn reference_link_end(text: &str, start: usize) -> Option<(usize, usize)> {
    let label_start = start + 1;
    let label_close = text[label_start..]
        .find(']')
        .map(|offset| label_start + offset)?;
    let ref_open = label_close + 1;
    if text.as_bytes().get(ref_open) != Some(&b'[') {
        return None;
    }
    let ref_start = ref_open + 1;
    let ref_close = text[ref_start..]
        .find(']')
        .map(|offset| ref_start + offset)?;
    if text[ref_start..ref_close].contains('\n') {
        return None;
    }
    Some((label_close, ref_close + 1))
}

/// 短路引用 `[ref]`（不含 `(` 内联地址、也不含 `][` 后续）：整段原样保留。
pub(crate) fn shortcut_reference_end(text: &str, start: usize) -> Option<usize> {
    let label_start = start + 1;
    let close = text[label_start..]
        .find(']')
        .map(|offset| label_start + offset)?;
    if text[label_start..close].contains('\n') {
        return None;
    }
    match text.as_bytes().get(close + 1) {
        None | Some(b'(') | Some(b'[') => None,
        Some(_) => Some(close + 1),
    }
}

pub(crate) fn url_end(text: &str, start: usize) -> usize {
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
pub(crate) fn html_tag_end(text: &str, start: usize) -> Option<usize> {
    let next = text[start + 1..].chars().next()?;
    if !(next.is_ascii_alphabetic() || matches!(next, '/' | '!')) {
        return None;
    }
    let offset = text[start..].find('>')?;
    let end = start + offset + 1;
    (!text[start..end].contains('\n')).then_some(end)
}

/// 行内数学公式 `$...$`：开 `$` 后非空白、闭 `$` 前非空白、闭 `$` 后非数字（避免误吞 `$10 or $99`）。
pub(crate) fn inline_math_end(text: &str, start: usize) -> Option<usize> {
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
