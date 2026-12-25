//! HTML 块图片链接（Phase-22 统一媒体域）：在 `BlockKind::HtmlBlock.raw` 中定位第 N 张有效
//! `<img>` 与其外层 `<a>`，读取/改写 alt 与 href；只做标签级扫描，不依赖 HTML DOM。

use std::ops::Range;

use crate::document::edit::EditError;

/// 属性值实体解码（与 L1 HTML 解析同口径；document 层零上层依赖）。
pub(super) fn decode_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let decoded = after.find(';').and_then(|semi| {
            let body = &after[..semi];
            if body.is_empty() || body.len() > 12 {
                return None;
            }
            let ch = match body {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if body.starts_with("#x") || body.starts_with("#X") => {
                    u32::from_str_radix(&body[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if body.starts_with('#') => {
                    body[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            }?;
            Some((ch, semi + 1))
        });
        if let Some((ch, consumed)) = decoded {
            out.push(ch);
            rest = &after[consumed..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[derive(Clone, Copy)]
struct AnchorSpan {
    open_start: usize,
    open_end: usize,
    close: Option<(usize, usize)>,
}

#[derive(Clone, Copy)]
struct ImageSpan {
    start: usize,
    end: usize,
    anchor: Option<AnchorSpan>,
}

pub(super) enum LinkChange<'a> {
    /// 只改 alt，不动链接。
    Keep,
    Set(&'a str),
    Remove,
}

pub(super) fn tag_end(raw: &str, start: usize) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut i = start + 1;
    let mut quote = 0u8;
    while i < bytes.len() {
        let byte = bytes[i];
        if quote != 0 {
            if byte == quote {
                quote = 0;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = byte;
        } else if byte == b'>' {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

pub(super) fn tag_name(raw: &str, start: usize, end: usize) -> (String, bool) {
    let mut inner = raw[start + 1..end - 1].trim_start();
    let closing = inner.starts_with('/');
    if closing {
        inner = inner[1..].trim_start();
    }
    let name_end = inner
        .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .unwrap_or(inner.len());
    (inner[..name_end].to_ascii_lowercase(), closing)
}

pub(super) fn self_closing(raw: &str, start: usize, end: usize) -> bool {
    let mut i = end - 1;
    let bytes = raw.as_bytes();
    while i > start && bytes[i - 1].is_ascii_whitespace() {
        i -= 1;
    }
    i > start && bytes[i - 1] == b'/'
}

enum AttrLoc {
    Missing,
    Bare { start: usize, end: usize },
    Value(Range<usize>),
}

/// 定位开标签内某属性的值字节区间（相对 `raw`）。
fn attr_loc(raw: &str, tag_start: usize, tag_end: usize, wanted: &str) -> AttrLoc {
    let bytes = raw.as_bytes();
    let inner_end = tag_end.saturating_sub(1);
    let mut i = tag_start + 1;
    while i < inner_end
        && !bytes[i].is_ascii_whitespace()
        && bytes[i] != b'>'
        && bytes[i] != b'='
        && bytes[i] != b'/'
    {
        i += 1;
    }
    while i < inner_end {
        while i < inner_end && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= inner_end || bytes[i] == b'>' {
            break;
        }
        let name_start = i;
        while i < inner_end
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let name_end = i;
        if name_end == name_start {
            i += 1;
            continue;
        }
        while i < inner_end && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut loc = AttrLoc::Bare {
            start: name_start,
            end: name_end,
        };
        if i < inner_end && bytes[i] == b'=' {
            i += 1;
            while i < inner_end && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < inner_end {
                if bytes[i] == b'"' || bytes[i] == b'\'' {
                    let quote = bytes[i];
                    i += 1;
                    let value_start = i;
                    while i < inner_end && bytes[i] != quote {
                        i += 1;
                    }
                    loc = AttrLoc::Value(value_start..i);
                    if i < inner_end {
                        i += 1;
                    }
                } else {
                    let value_start = i;
                    while i < inner_end && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                        i += 1;
                    }
                    loc = AttrLoc::Value(value_start..i);
                }
            }
        }
        if raw[name_start..name_end].eq_ignore_ascii_case(wanted) {
            return loc;
        }
    }
    AttrLoc::Missing
}

pub(super) fn attr_value(
    raw: &str,
    tag_start: usize,
    tag_end: usize,
    name: &str,
) -> Option<String> {
    match attr_loc(raw, tag_start, tag_end, name) {
        AttrLoc::Value(range) => Some(raw[range].to_owned()),
        _ => None,
    }
}

fn attr_insert_at(raw: &str, tag_start: usize, tag_end: usize) -> usize {
    let bytes = raw.as_bytes();
    let mut i = tag_end.saturating_sub(1);
    while i > tag_start && bytes[i - 1].is_ascii_whitespace() {
        i -= 1;
    }
    if i > tag_start && bytes[i - 1] == b'/' {
        i -= 1;
    }
    i
}

fn escape_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

pub(super) fn set_attr_edits(
    raw: &str,
    tag_start: usize,
    tag_end: usize,
    name: &str,
    value: &str,
    edits: &mut Vec<(Range<usize>, String)>,
) {
    let escaped = escape_attr(value);
    match attr_loc(raw, tag_start, tag_end, name) {
        AttrLoc::Value(range) => edits.push((range, escaped)),
        AttrLoc::Bare { start, end } => {
            edits.push((start..end, format!("{name}=\"{escaped}\"")));
        }
        AttrLoc::Missing => {
            let at = attr_insert_at(raw, tag_start, tag_end);
            edits.push((at..at, format!(" {name}=\"{escaped}\"")));
        }
    }
}

pub(super) fn apply_edits(raw: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by(|a, b| b.0.start.cmp(&a.0.start).then(b.0.end.cmp(&a.0.end)));
    let mut out = raw.to_owned();
    for (range, replacement) in edits {
        out.replace_range(range, &replacement);
    }
    out
}

fn updated_tag(raw: &str, tag_start: usize, tag_end: usize, alt: Option<&str>) -> String {
    let tag = &raw[tag_start..tag_end];
    let Some(alt) = alt else {
        return tag.to_owned();
    };
    let mut edits = Vec::new();
    set_attr_edits(tag, 0, tag.len(), "alt", alt, &mut edits);
    apply_edits(tag, edits)
}

/// 与语义层 `Block::Image` 同序的有效 `<img>`（`skip_tables` 时表格内图不计，因为表格走表格块）。
fn images(raw: &str, skip_tables: bool) -> Vec<ImageSpan> {
    let mut out = Vec::new();
    let mut anchors: Vec<AnchorSpan> = Vec::new();
    let mut table_depth = 0usize;
    let mut i = 0usize;
    while i < raw.len() {
        let Some(rel) = raw[i..].find('<') else {
            break;
        };
        let start = i + rel;
        if raw[start..].starts_with("<!--") {
            let Some(end) = raw[start + 4..].find("-->") else {
                break;
            };
            i = start + 4 + end + 3;
            continue;
        }
        let Some(end) = tag_end(raw, start) else {
            break;
        };
        let (name, closing) = tag_name(raw, start, end);
        match name.as_str() {
            "table" if skip_tables => {
                if closing {
                    table_depth = table_depth.saturating_sub(1);
                } else if !self_closing(raw, start, end) {
                    table_depth += 1;
                }
            }
            "a" if !closing => {
                if !self_closing(raw, start, end) {
                    anchors.push(AnchorSpan {
                        open_start: start,
                        open_end: end,
                        close: None,
                    });
                }
            }
            "a" => {
                if let Some(anchor) = anchors.iter_mut().rev().find(|a| a.close.is_none()) {
                    anchor.close = Some((start, end));
                }
            }
            "img" if !closing && table_depth == 0 => {
                let has_src = attr_value(raw, start, end, "src")
                    .is_some_and(|value| !value.trim().is_empty());
                if has_src {
                    let anchor = anchors.iter().rev().find(|a| a.close.is_none()).copied();
                    out.push(ImageSpan { start, end, anchor });
                }
            }
            _ => {}
        }
        i = end;
    }
    out
}

/// 第 `ordinal` 张 HTML 图片的原始 `<img ...>` 标签文本（不含外层 `<p>` / `<a>`；
/// 表格内图片也计入，与语义层整块 raw 的全图序一致）。
pub fn image_tag(raw: &str, ordinal: usize) -> Option<String> {
    image_tag_at(raw, ordinal).map(|(tag, _)| tag)
}

/// 同 [`image_tag`]，并返回标签在 `raw` 中的起始字节偏移（源码卡编辑映射回整块 raw）。
pub fn image_tag_at(raw: &str, ordinal: usize) -> Option<(String, usize)> {
    let img = images(raw, false).get(ordinal).copied()?;
    raw.get(img.start..img.end)
        .map(|tag| (tag.to_owned(), img.start))
}

/// 读取第 `ordinal` 张 HTML 图片的（alt，外层 href）；属性值按语义层同口径解码实体。
pub(super) fn info(
    raw: &str,
    ordinal: usize,
    skip_tables: bool,
) -> Option<(String, Option<String>)> {
    let images = images(raw, skip_tables);
    let img = images.get(ordinal).copied()?;
    let alt = attr_value(raw, img.start, img.end, "alt")
        .map(|value| decode_entities(&value))
        .unwrap_or_default();
    let href = img
        .anchor
        .and_then(|anchor| attr_value(raw, anchor.open_start, anchor.open_end, "href"))
        .map(|value| decode_entities(&value));
    Some((alt, href))
}

/// 第 `ordinal` 张有效 `<img>` 是否已带外层 `<a>`（同一 raw 内）。
pub(super) fn image_has_anchor(raw: &str, ordinal: usize, skip_tables: bool) -> bool {
    images(raw, skip_tables)
        .get(ordinal)
        .is_some_and(|img| img.anchor.is_some())
}

fn first_anchor(raw: &str) -> Option<(usize, usize, bool)> {
    let mut i = 0usize;
    while i < raw.len() {
        let rel = raw[i..].find('<')?;
        let start = i + rel;
        if raw[start..].starts_with("<!--") {
            i = start + 4 + raw[start + 4..].find("-->")? + 3;
            continue;
        }
        let end = tag_end(raw, start)?;
        let (name, closing) = tag_name(raw, start, end);
        if name == "a" {
            return Some((start, end, closing));
        }
        i = end;
    }
    None
}

/// 单个 RawHtml run 内第一个 `<a ...>` 开标签的 (href, title)（解码实体）。
pub(super) fn anchor_attrs(raw: &str) -> Option<(String, Option<String>)> {
    let (start, end, closing) = first_anchor(raw)?;
    if closing {
        return None;
    }
    let href = attr_value(raw, start, end, "href")
        .map(|value| decode_entities(&value))
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())?;
    let title = attr_value(raw, start, end, "title").map(|value| decode_entities(&value));
    Some((href, title))
}

/// 单个 RawHtml run 内 `<a>` 开标签的 href（跨 run 行内图片用）。
pub(super) fn anchor_href(raw: &str) -> Option<String> {
    let (start, end, closing) = first_anchor(raw)?;
    if closing {
        return None;
    }
    attr_value(raw, start, end, "href").map(|value| decode_entities(&value))
}

/// 修改单个 RawHtml run 内第一个 `<a>` 开标签的 href。
pub(super) fn set_anchor_href(raw: &str, url: &str) -> Result<String, EditError> {
    let Some((start, end, closing)) = first_anchor(raw) else {
        return Err(EditError::Unsupported("html anchor missing".into()));
    };
    if closing {
        return Err(EditError::Unsupported(
            "html anchor open tag missing".into(),
        ));
    }
    let mut edits = Vec::new();
    set_attr_edits(raw, start, end, "href", url, &mut edits);
    Ok(apply_edits(raw, edits))
}

/// 移除单个 RawHtml run 内第一个 `<a>` 标签（开或闭，其它内容保留）。
pub(super) fn remove_anchor_tag(raw: &str) -> Result<String, EditError> {
    let Some((start, end, _)) = first_anchor(raw) else {
        return Err(EditError::Unsupported("html anchor missing".into()));
    };
    Ok(apply_edits(raw, vec![(start..end, String::new())]))
}

/// 改写第 `ordinal` 张 HTML 图片的 alt 与外层链接（`Keep` 只改 alt）。
pub(super) fn edit(
    raw: &str,
    ordinal: usize,
    skip_tables: bool,
    alt: Option<&str>,
    link: LinkChange<'_>,
) -> Result<String, EditError> {
    let images = images(raw, skip_tables);
    let img = images
        .get(ordinal)
        .copied()
        .ok_or_else(|| EditError::Unsupported("html image target missing".into()))?;
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    match link {
        LinkChange::Keep => {
            if let Some(alt) = alt {
                set_attr_edits(raw, img.start, img.end, "alt", alt, &mut edits);
            }
        }
        LinkChange::Set(url) => {
            if let Some(anchor) = img.anchor {
                set_attr_edits(
                    raw,
                    anchor.open_start,
                    anchor.open_end,
                    "href",
                    url,
                    &mut edits,
                );
                if let Some(alt) = alt {
                    set_attr_edits(raw, img.start, img.end, "alt", alt, &mut edits);
                }
            } else {
                let img_text = updated_tag(raw, img.start, img.end, alt);
                edits.push((
                    img.start..img.end,
                    format!("<a href=\"{}\">{img_text}</a>", escape_attr(url)),
                ));
            }
        }
        LinkChange::Remove => {
            let Some(anchor) = img.anchor else {
                return Err(EditError::Unsupported("image has no link".into()));
            };
            edits.push((anchor.open_start..anchor.open_end, String::new()));
            if let Some((close_start, close_end)) = anchor.close {
                edits.push((close_start..close_end, String::new()));
            }
            if let Some(alt) = alt {
                set_attr_edits(raw, img.start, img.end, "alt", alt, &mut edits);
            }
        }
    }
    Ok(apply_edits(raw, edits))
}
