//! 行内 HTML `<kbd>/<sub>/<sup>` 标签计数（编辑页显示层与预览 `md_inline::HtmlState` 同口径）。

/// 标签计数状态。
#[derive(Clone, Copy, Default)]
pub(crate) struct HtmlCounters {
    pub(crate) kbd: usize,
    pub(crate) sub: usize,
    pub(crate) sup: usize,
}

/// 整段只由 `kbd`/`sub`/`sup` 开闭标签组成时更新计数并返回 true（含其他 HTML 不改状态）。
pub(crate) fn consume_html_tags(raw: &str, counters: &mut HtmlCounters) -> bool {
    let mut rest = raw.trim();
    if rest.is_empty() {
        return true;
    }
    let mut parsed = Vec::new();
    while !rest.is_empty() {
        if !rest.starts_with('<') {
            return false;
        }
        let Some(end) = rest.find('>') else {
            return false;
        };
        let tag = rest[1..end].trim();
        let (closing, body) = match tag.strip_prefix('/') {
            Some(rest) => (true, rest.trim()),
            None => (false, tag),
        };
        let name_end = body
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(body.len());
        let name = body[..name_end].to_ascii_lowercase();
        let self_closing = body.trim_end().ends_with('/');
        let idx = match name.as_str() {
            "kbd" => 0u8,
            "sub" => 1,
            "sup" => 2,
            _ => return false,
        };
        parsed.push((idx, closing, self_closing));
        rest = rest[end + 1..].trim_start();
    }
    for (idx, closing, self_closing) in parsed {
        let counter = match idx {
            0 => &mut counters.kbd,
            1 => &mut counters.sub,
            _ => &mut counters.sup,
        };
        if closing {
            *counter = counter.saturating_sub(1);
        } else if !self_closing {
            *counter += 1;
        }
    }
    true
}
