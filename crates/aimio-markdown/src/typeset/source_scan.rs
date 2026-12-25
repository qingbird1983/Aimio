//! 段落原文中的图片源码片段扫描（行内徽标 / 图片只读源码卡用）：Markdown 图片、链接包图
//! `[![alt](src)](url)`、引用式图片与 HTML `<a><img></a>` / `<img>` 片段，按出现顺序返回。

/// 扫描原始 Markdown/HTML 片段，返回按出现顺序排列的图片源码片段。
pub(super) fn markdown_image_sources(raw: &str) -> Vec<String> {
    let bytes = raw.as_bytes();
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
            b'!' if bytes.get(i + 1) == Some(&b'[') && !is_escaped(raw, i) => {
                if let Some(image_end) = parse_md_image(raw, i) {
                    let (start, end) = if i > 0
                        && bytes[i - 1] == b'['
                        && !is_escaped(raw, i - 1)
                        && let Some(link_end) = parse_wrapping_link(raw, image_end)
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
            b'<' if raw[i..].len() >= 4
                && raw[i..i + 4].eq_ignore_ascii_case("<img")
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

fn parse_md_image(raw: &str, start: usize) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut i = start + 2;
    let mut depth = 1usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    i += 1;
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    if depth != 0 {
        return None;
    }
    match bytes.get(i) {
        Some(b'(') => parse_paren_target(raw, i),
        Some(b'[') => parse_bracket_label(raw, i),
        _ => None,
    }
}

fn parse_paren_target(raw: &str, open: usize) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut i = open + 1;
    let mut depth = 1usize;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            i += 2;
            continue;
        }
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn parse_bracket_label(raw: &str, open: usize) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut i = open + 1;
    let mut depth = 1usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// `[![alt](src)](url)` / `[![alt][ref]][ref2]`：图片后紧跟的外层链接尾段。
fn parse_wrapping_link(raw: &str, image_end: usize) -> Option<usize> {
    let bytes = raw.as_bytes();
    if bytes.get(image_end) != Some(&b']') {
        return None;
    }
    let after = image_end + 1;
    match bytes.get(after) {
        Some(b'(') => parse_paren_target(raw, after),
        Some(b'[') => parse_bracket_label(raw, after),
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
