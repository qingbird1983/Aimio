//! L1 行内笔记方言切分（Phase-30）：在普通 `Text` 片段中识别 WikiLink、
//! Obsidian 图片嵌入与行内标签。只产出语义片段，不解析工作区目标、不排版。

/// 方言片段：偏移相对传入的文本切片。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DialectPiece {
    Plain {
        start: usize,
        end: usize,
    },
    WikiLink {
        start: usize,
        end: usize,
        target: String,
        alias: Option<String>,
        anchor: Option<String>,
        /// 显示文字在文本切片中的起点与字节长度（用于源映射）。
        label_start: usize,
        label_len: usize,
    },
    Embed {
        start: usize,
        end: usize,
        target: String,
        width: Option<u32>,
    },
    Tag {
        start: usize,
        end: usize,
    },
}

/// 图片嵌入目标扩展名白名单（与 `ImageFormat` 分类一致）。
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico"];

/// 切分一段文本；`prev_char` 为同一行内紧邻该段之前的字符（文本起点为 `None`）。
pub(crate) fn split_note_dialect(text: &str, prev_char: Option<char>) -> Vec<DialectPiece> {
    let mut pieces: Vec<DialectPiece> = Vec::new();
    let mut plain_start: Option<usize> = None;
    let mut pos = 0usize;
    let flush_plain = |out: &mut Vec<DialectPiece>, plain_start: &mut Option<usize>, end: usize| {
        if let Some(start) = plain_start.take()
            && start < end
        {
            out.push(DialectPiece::Plain { start, end });
        }
    };
    while pos < text.len() {
        let rest = &text[pos..];
        let prev = if pos == 0 {
            prev_char
        } else {
            text[..pos].chars().next_back()
        };
        // `![[...]]` 图片嵌入：非图片目标或非法参数整段保持字面（不再把内部 `[[...]]` 当 WikiLink）。
        if rest.starts_with("![[")
            && !escaped(text, pos)
            && let Some(close) = find_close(text, pos + 3)
        {
            match parse_embed(&text[pos + 3..close]) {
                Some((target, width)) => {
                    flush_plain(&mut pieces, &mut plain_start, pos);
                    pieces.push(DialectPiece::Embed {
                        start: pos,
                        end: close + 2,
                        target,
                        width,
                    });
                    pos = close + 2;
                    continue;
                }
                None => {
                    // 整段字面跳过，避免内部 `[[...]]` 被当作 WikiLink。
                    if plain_start.is_none() {
                        plain_start = Some(pos);
                    }
                    pos = close + 2;
                    continue;
                }
            }
        }
        if rest.starts_with("[[")
            && !escaped(text, pos)
            && let Some(close) = find_close(text, pos + 2)
            && let Some(link) = parse_wikilink(&text[pos + 2..close], pos + 2)
        {
            flush_plain(&mut pieces, &mut plain_start, pos);
            pieces.push(DialectPiece::WikiLink {
                start: pos,
                end: close + 2,
                target: link.target,
                alias: link.alias,
                anchor: link.anchor,
                label_start: link.label_start,
                label_len: link.label_len,
            });
            pos = close + 2;
            continue;
        }
        // 行内标签 `#tag`（仅普通文本内；不误伤标题 `# `、`##`、`url#anchor` 与转义 `\#`）。
        // shortcut: 转义 `\#` 在 RichText 文本中已去反斜杠，L1 无法区分转义标签；M4 接源映射时按源字节修正。
        if rest.starts_with('#') && !escaped(text, pos) && tag_boundary(prev) {
            let after = &rest[1..];
            let mut chars = after.char_indices();
            let tag_len = match chars.next() {
                Some((_, c)) if is_tag_start(c) => {
                    let mut len = c.len_utf8();
                    for (i, ch) in chars {
                        if is_tag_char(ch) {
                            len = i + ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    len
                }
                _ => 0,
            };
            if tag_len > 0 {
                flush_plain(&mut pieces, &mut plain_start, pos);
                let end = pos + 1 + tag_len;
                pieces.push(DialectPiece::Tag { start: pos, end });
                pos = end;
                continue;
            }
        }
        if plain_start.is_none() {
            plain_start = Some(pos);
        }
        // 前进一个 UTF-8 字符。
        let step = rest.chars().next().map_or(1, char::len_utf8);
        pos += step;
    }
    flush_plain(&mut pieces, &mut plain_start, text.len());
    pieces
}

struct ParsedWikiLink {
    target: String,
    alias: Option<String>,
    anchor: Option<String>,
    label_start: usize,
    label_len: usize,
}

/// 解析 `[[...]]` 内部文本；偏移相对整段文本（`inner_start` 为内部文本起点）。
fn parse_wikilink(inner: &str, inner_start: usize) -> Option<ParsedWikiLink> {
    if inner.is_empty() || inner.contains(['[', ']', '\n', '\r']) {
        return None;
    }
    let (left, alias_raw, alias_start) = match inner.find('|') {
        Some(bar) => (
            &inner[..bar],
            Some(&inner[bar + 1..]),
            inner_start + bar + 1,
        ),
        None => (inner, None, 0),
    };
    let (target_raw, anchor_raw, anchor_start) = match left.find('#') {
        Some(hash) => (
            &left[..hash],
            Some(&left[hash + 1..]),
            inner_start + hash + 1,
        ),
        None => (left, None, 0),
    };
    let (target, target_lead) = trim_with_lead(target_raw);
    let (anchor, _) = match anchor_raw {
        Some(raw) => trim_with_lead(raw),
        None => ("", 0),
    };
    let anchor = (!anchor.is_empty()).then(|| anchor.to_owned());
    let (alias, alias_lead) = match alias_raw {
        Some(raw) => {
            let (trimmed, lead) = trim_with_lead(raw);
            if trimmed.is_empty() || trimmed.contains('|') {
                return None;
            }
            (Some(trimmed.to_owned()), lead)
        }
        None => (None, 0),
    };
    if target.is_empty() && anchor.is_none() {
        return None;
    }
    let (label_start, label_len) = if alias.is_some() {
        (
            alias_start + alias_lead,
            alias.as_deref().map_or(0, str::len),
        )
    } else if target.is_empty() {
        (anchor_start, anchor.as_deref().map_or(0, str::len))
    } else {
        (inner_start + target_lead, target.len())
    };
    Some(ParsedWikiLink {
        target: target.to_owned(),
        alias,
        anchor,
        label_start,
        label_len,
    })
}

/// WikiLink 显示文字：别名优先；`[[#锚点]]` 显示锚点；否则显示目标原文。
pub fn wiki_link_label(target: &str, alias: Option<&str>, anchor: Option<&str>) -> String {
    if let Some(alias) = alias {
        return alias.to_owned();
    }
    if target.is_empty() {
        return anchor.unwrap_or_default().to_owned();
    }
    target.to_owned()
}

/// WikiLink 内部链接目标编码（沿用现有链接 `url` 字符串通道；App 按 `[[` 前缀分流到工作区解析）。
pub fn wiki_link_href(target: &str, anchor: Option<&str>) -> String {
    match anchor {
        Some(anchor) if !anchor.is_empty() => format!("[[{target}#{anchor}]]"),
        _ => format!("[[{target}]]"),
    }
}

/// 方言语法的完整文本区间（WikiLink / 图片嵌入 / 行内标签），供源码标记 reveal 使用。
pub(crate) fn marker_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    split_note_dialect(text, None)
        .into_iter()
        .filter_map(|piece| match piece {
            DialectPiece::WikiLink { start, end, .. }
            | DialectPiece::Embed { start, end, .. }
            | DialectPiece::Tag { start, end } => Some(start..end),
            DialectPiece::Plain { .. } => None,
        })
        .collect()
}

/// 解析 `![[...]]` 内部文本：仅图片扩展名且宽度参数合法（缺省或纯数字 px）时识别。
fn parse_embed(inner: &str) -> Option<(String, Option<u32>)> {
    if inner.is_empty() || inner.contains(['[', ']', '\n', '\r']) {
        return None;
    }
    let (target_raw, width_raw) = match inner.find('|') {
        Some(bar) => (&inner[..bar], Some(&inner[bar + 1..])),
        None => (inner, None),
    };
    let (target, _) = trim_with_lead(target_raw);
    if target.is_empty() || !is_image_target(target) {
        return None;
    }
    let width = match width_raw {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let width: u32 = trimmed.parse().ok()?;
            if width == 0 {
                return None;
            }
            Some(width)
        }
        None => None,
    };
    Some((target.to_owned(), width))
}

fn is_image_target(target: &str) -> bool {
    target
        .rsplit_once('.')
        .map(|(_, ext)| IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// 找 `]]` 闭合位置；内部出现 `[`/`]` 或换行视为非本语法。
fn find_close(text: &str, from: usize) -> Option<usize> {
    let mut pos = from;
    while pos + 1 < text.len() {
        let bytes = text.as_bytes();
        if bytes[pos] == b']' && bytes[pos + 1] == b']' {
            return Some(pos);
        }
        let ch = text[pos..].chars().next()?;
        if matches!(ch, '[' | ']' | '\n' | '\r') {
            return None;
        }
        pos += ch.len_utf8();
    }
    None
}

fn trim_with_lead(raw: &str) -> (&str, usize) {
    let trimmed_start = raw.trim_start();
    let lead = raw.len() - trimmed_start.len();
    (trimmed_start.trim_end(), lead)
}

/// 转义判定：标记前有奇数个反斜杠。
fn escaped(text: &str, pos: usize) -> bool {
    text[..pos.min(text.len())]
        .bytes()
        .rev()
        .take_while(|byte| *byte == b'\\')
        .count()
        % 2
        == 1
}

/// 标签前的边界：行首、空白或常见开启标点（防 `foo#bar`、URL 片段、`##` 标题）。
fn tag_boundary(prev: Option<char>) -> bool {
    match prev {
        None => true,
        Some(c) => {
            c.is_whitespace()
                || matches!(
                    c,
                    '(' | '['
                        | '{'
                        | '（'
                        | '【'
                        | '「'
                        | '『'
                        | '《'
                        | '“'
                        | '‘'
                        | '>'
                        | '"'
                        | '\''
                )
        }
    }
}

fn is_tag_start(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wikilink_three_spellings_and_offsets() {
        let text = "见 [[指南|别名]] 与 [[doc#锚点]] 与 [[#本章]]。";
        let pieces = split_note_dialect(text, None);
        let links: Vec<_> = pieces
            .iter()
            .filter_map(|p| match p {
                DialectPiece::WikiLink {
                    target,
                    alias,
                    anchor,
                    label_start,
                    label_len,
                    ..
                } => Some((
                    target.as_str(),
                    alias.as_deref(),
                    anchor.as_deref(),
                    &text[*label_start..*label_start + *label_len],
                )),
                _ => None,
            })
            .collect();
        assert_eq!(
            links,
            vec![
                ("指南", Some("别名"), None, "别名"),
                ("doc", None, Some("锚点"), "doc"),
                ("", None, Some("本章"), "本章"),
            ]
        );
    }

    #[test]
    fn image_embed_only_images_with_width() {
        let text = "![[pic.png|300]] ![[pic.png]] ![[README]] ![[pic.png|300x200]]";
        let pieces = split_note_dialect(text, None);
        let embeds: Vec<_> = pieces
            .iter()
            .filter_map(|p| match p {
                DialectPiece::Embed { target, width, .. } => Some((target.as_str(), *width)),
                _ => None,
            })
            .collect();
        assert_eq!(embeds, vec![("pic.png", Some(300)), ("pic.png", None)]);
        // 非图片嵌入整段字面，不产生 WikiLink。
        assert!(
            !pieces
                .iter()
                .any(|p| matches!(p, DialectPiece::WikiLink { .. }))
        );
    }

    #[test]
    fn tags_respect_boundaries_and_exclusions() {
        let tags: Vec<String> = split_note_dialect(
            "#标签/子 #2026-Q4\n标题 # 后正文 foo#bar (url#a) ##标题 \\#转义 （#括号）",
            None,
        )
        .into_iter()
        .filter_map(|p| match p {
            DialectPiece::Tag { start, end } => Some(
                // 仅取标签文本用于断言。
                format!("{start}:{end}"),
            ),
            _ => None,
        })
        .collect();
        assert_eq!(tags.len(), 3, "got {tags:?}");
    }
}
