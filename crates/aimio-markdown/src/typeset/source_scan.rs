//! 段落原文中的图片源码片段扫描（行内徽标 / 图片只读源码卡用）：Markdown 图片、链接包图
//! `[![alt](src)](url)`、引用式图片与 HTML `<a><img></a>` / `<img>` 片段，按出现顺序返回。

/// 扫描原始 Markdown/HTML 片段，返回按出现顺序排列的图片源码片段。
pub(super) fn markdown_image_sources(raw: &str) -> Vec<String> {
    let bytes = raw.as_bytes();
    let mut index = ScanIndex::new(bytes);
    let mut sources = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i = (i + 2).min(bytes.len()),
            b'`' => {
                let mut ticks = 0usize;
                while i + ticks < bytes.len() && bytes[i + ticks] == b'`' {
                    ticks += 1;
                }
                if let Some(close) = code_span_end(raw, i + ticks, ticks) {
                    i = close + ticks;
                } else {
                    i += ticks;
                }
            }
            b'$' => {
                if let Some(end) = inline_math_end(bytes, i) {
                    i = end;
                } else {
                    i += 1;
                }
            }
            b'!' if bytes.get(i + 1) == Some(&b'[') && !is_escaped(raw, i) => {
                if let Some(image_end) = parse_md_image(raw, i, &mut index) {
                    let (start, end) = if i > 0
                        && bytes[i - 1] == b'['
                        && !is_escaped(raw, i - 1)
                        && let Some(link_end) = parse_wrapping_link(raw, image_end, &mut index)
                    {
                        (i - 1, link_end)
                    } else {
                        (i, image_end)
                    };
                    sources.push(raw[start..end].to_owned());
                    i = end;
                } else {
                    i += 2;
                }
            }
            b'<' if bytes
                .get(i..i + 4)
                .is_some_and(|b| b.eq_ignore_ascii_case(b"<!--")) =>
            {
                match raw[i + 4..].find("-->") {
                    Some(end) => i += 4 + end + 3,
                    None => break,
                }
            }
            b'<' if bytes
                .get(i..i + 4)
                .is_some_and(|b| b.eq_ignore_ascii_case(b"<img"))
                && bytes
                    .get(i + 4)
                    .is_none_or(|b| b.is_ascii_whitespace() || *b == b'>' || *b == b'/') =>
            {
                if let Some(tag_end) = scan_tag_end(raw, i) {
                    let (start, end) = match anchor_open_before(raw, i) {
                        Some(anchor_start) => match anchor_close_after(raw, tag_end) {
                            Some(close_end) => (anchor_start, close_end),
                            None => (i, tag_end),
                        },
                        None => (i, tag_end),
                    };
                    sources.push(raw[start..end].to_owned());
                    i = end;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    sources
}

/// 行内公式 `$…$` 的结束位置（开 `$` 后不能空白、闭 `$` 前不能空白、闭 `$` 后不能接数字）。
fn inline_math_end(bytes: &[u8], open: usize) -> Option<usize> {
    let next = *bytes.get(open + 1)?;
    if next.is_ascii_whitespace() || next == b'$' {
        return None;
    }
    let mut i = open + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'$' => {
                let prev = bytes[i - 1];
                let after = bytes.get(i + 1).copied();
                if !prev.is_ascii_whitespace() && !after.is_some_and(|b| b.is_ascii_digit()) {
                    return Some(i + 1);
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

/// 一次括号索引：方括号栈匹配 + 圆括号目标惰性缓存，避免未闭合序列反复扫到段尾。
struct ScanIndex {
    brackets: Vec<usize>,
    parens: Vec<i64>,
}

impl ScanIndex {
    fn new(bytes: &[u8]) -> Self {
        let mut brackets = vec![usize::MAX; bytes.len()];
        let mut stack: Vec<usize> = Vec::new();
        let mut i = 0usize;
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => i += 2,
                b'[' => {
                    stack.push(i);
                    i += 1;
                }
                b']' => {
                    if let Some(open) = stack.pop() {
                        brackets[open] = i;
                    }
                    i += 1;
                }
                _ => i += 1,
            }
        }
        Self {
            brackets,
            parens: vec![-2; bytes.len()],
        }
    }

    fn bracket_close(&self, open: usize) -> Option<usize> {
        self.brackets
            .get(open)
            .copied()
            .filter(|&close| close != usize::MAX)
    }

    /// 目标圆括号 `(...)` 的结束位置（跳过引号内/转义字符）；结果缓存含本次扫描见的嵌套开括号。
    fn paren_target(&mut self, raw: &str, open: usize) -> Option<usize> {
        let cached = self.parens.get(open).copied().unwrap_or(-2);
        if cached != -2 {
            return (cached >= 0).then_some(cached as usize);
        }
        let bytes = raw.as_bytes();
        let mut stack = vec![open];
        let mut i = open + 1;
        let mut quote = 0u8;
        while i < bytes.len() {
            let byte = bytes[i];
            if byte == b'\\' {
                i += 2;
                continue;
            }
            if quote != 0 {
                if byte == quote {
                    quote = 0;
                }
                i += 1;
                continue;
            }
            match byte {
                b'"' | b'\'' => quote = byte,
                b'(' => stack.push(i),
                b')' => {
                    if let Some(inner) = stack.pop()
                        && let Some(slot) = self.parens.get_mut(inner)
                    {
                        *slot = (i + 1) as i64;
                    }
                    if stack.is_empty() {
                        return Some(i + 1);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        for inner in stack {
            if let Some(slot) = self.parens.get_mut(inner) {
                *slot = -1;
            }
        }
        None
    }
}

fn is_escaped(raw: &str, index: usize) -> bool {
    let bytes = raw.as_bytes();
    let mut count = 0usize;
    let mut i = index;
    while i > 0 && bytes[i - 1] == b'\\' {
        count += 1;
        i -= 1;
    }
    count % 2 == 1
}

fn code_span_end(raw: &str, start: usize, ticks: usize) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let mut run = 0usize;
            while i + run < bytes.len() && bytes[i + run] == b'`' {
                run += 1;
            }
            if run == ticks {
                return Some(i);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

fn parse_md_image(raw: &str, start: usize, index: &mut ScanIndex) -> Option<usize> {
    let bytes = raw.as_bytes();
    let close = index.bracket_close(start + 1)?;
    let i = close + 1;
    match bytes.get(i) {
        Some(b'(') => index.paren_target(raw, i),
        Some(b'[') => parse_bracket_label(raw, i, index),
        _ => None,
    }
}

fn parse_bracket_label(_raw: &str, open: usize, index: &ScanIndex) -> Option<usize> {
    index.bracket_close(open).map(|close| close + 1)
}

/// `[![alt](src)](url)` / `[![alt][ref]][ref2]`：图片后紧跟的外层链接尾段。
fn parse_wrapping_link(raw: &str, image_end: usize, index: &mut ScanIndex) -> Option<usize> {
    let bytes = raw.as_bytes();
    if bytes.get(image_end) != Some(&b']') {
        return None;
    }
    let after = image_end + 1;
    match bytes.get(after) {
        Some(b'(') => index.paren_target(raw, after),
        Some(b'[') => parse_bracket_label(raw, after, index),
        _ => None,
    }
}

fn scan_tag_end(raw: &str, start: usize) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut i = start + 1;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

/// `<img>` 前紧邻的 `<a ...>` 开标签起点（外层链接包裹）。
fn anchor_open_before(raw: &str, image_start: usize) -> Option<usize> {
    let before = raw[..image_start].trim_end();
    if !before.ends_with('>') {
        return None;
    }
    let gt = before.len() - 1;
    let lt = before[..gt].rfind('<')?;
    let tag = before[lt..=gt].to_ascii_lowercase();
    if tag.starts_with("<a")
        && tag
            .as_bytes()
            .get(2)
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>')
    {
        Some(lt)
    } else {
        None
    }
}

fn anchor_close_after(raw: &str, from: usize) -> Option<usize> {
    let lower = raw[from..].to_ascii_lowercase();
    let pos = lower.find("</a")?;
    let abs = from + pos;
    let bytes = raw.as_bytes();
    let mut i = abs + 3;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    (bytes.get(i) == Some(&b'>')).then_some(i + 1)
}

#[cfg(test)]
mod tests {
    use super::markdown_image_sources;

    #[test]
    fn less_than_before_multibyte_text_does_not_panic() {
        assert!(markdown_image_sources("x < 中").is_empty());
        assert!(markdown_image_sources("<😀").is_empty());
        assert!(markdown_image_sources("a <b <img src=x>").len() == 1);
    }

    #[test]
    fn skips_html_comments_inline_math_and_handles_unclosed_badges_linearly() {
        assert_eq!(
            markdown_image_sources("<!-- <img src=\"old.png\"> --> ![real](u)"),
            vec!["![real](u)"]
        );
        assert_eq!(
            markdown_image_sources("$![x](y)$ ![real](z)"),
            vec!["![real](z)"]
        );
        // 货币写法不是公式：不应把后续图片吞掉。
        assert_eq!(
            markdown_image_sources("$5 and $10 ![real](z)"),
            vec!["![real](z)"]
        );
        let raw = "![".repeat(20_000);
        let started = std::time::Instant::now();
        assert!(markdown_image_sources(&raw).is_empty());
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "unclosed badges must scan linearly"
        );
        let raw = "![a](".repeat(10_000);
        let started = std::time::Instant::now();
        assert!(markdown_image_sources(&raw).is_empty());
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "unclosed targets must scan linearly"
        );
    }

    #[test]
    fn scans_markdown_link_badges_inline_images_and_html_anchors() {
        let raw = "[![Build](https://e.com/ci.svg)](https://e.com/ci) \
![Docs](https://e.com/docs.svg \"T\") [![Ref][r]](https://e.com/r)\n\
<a href=\"https://e.com/a\"><img src=\"https://e.com/a.svg\" alt=\"A\"></a>\n\
`![code](no)` and ![Tail](data:image/png;base64,AAAA)";
        let sources = markdown_image_sources(raw);
        assert_eq!(
            sources,
            vec![
                "[![Build](https://e.com/ci.svg)](https://e.com/ci)",
                "![Docs](https://e.com/docs.svg \"T\")",
                "[![Ref][r]](https://e.com/r)",
                "<a href=\"https://e.com/a\"><img src=\"https://e.com/a.svg\" alt=\"A\"></a>",
                "![Tail](data:image/png;base64,AAAA)",
            ]
        );
    }
}
