//! 轻量 HTML 片段解析（手写扫描器）：标签/属性/注释/常见实体。
//!
//! 只做渲染所需的最小解析：不执行脚本/样式，容错 HTML 片段（不要求单根或 XML 合法）。

use crate::semantic::source::{SourcePiece, push_source_piece, push_source_piece_raw};

#[derive(Debug, Clone)]
pub(crate) struct TextNode {
    pub(crate) text: String,
    /// 解码文本 → raw 起始字节的源片段（段长之和等于 `text` 字节长；实体拆为独立段）。
    pub(crate) source: Vec<SourcePiece>,
}

#[derive(Debug, Clone)]
pub(crate) enum Node {
    Text(TextNode),
    Element(Element),
}

#[derive(Debug, Clone)]
pub(crate) struct Element {
    pub(crate) name: String,
    pub(crate) attrs: Vec<(String, String)>,
    pub(crate) children: Vec<Node>,
}

impl Element {
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

type Frame = (String, Vec<(String, String)>, Vec<Node>);

/// 最大嵌套深度：超过后剩余内容按文本处理，避免递归建树/析构栈溢出。
const MAX_HTML_DEPTH: usize = 64;

const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// 把 HTML 片段解析成节点树（容错：未闭合标签在末尾自动闭合、孤立闭合标签忽略）。
pub(crate) fn parse(input: &str) -> Vec<Node> {
    let mut stack: Vec<Frame> = Vec::new();
    let mut root: Vec<Node> = Vec::new();
    let mut i = 0;
    while i < input.len() {
        let Some(rel) = input[i..].find('<') else {
            push_text(&mut stack, &mut root, &input[i..], i);
            break;
        };
        let lt = i + rel;
        if stack.len() >= MAX_HTML_DEPTH {
            // 超深嵌套按纯文本收尾：继续递归建树会让渲染/析构栈溢出。
            push_text(&mut stack, &mut root, &input[lt..], lt);
            break;
        }
        if lt > i {
            push_text(&mut stack, &mut root, &input[i..lt], i);
        }
        let rest = &input[lt..];
        if rest.starts_with("<!--") {
            i = rest
                .find("-->")
                .map(|end| lt + end + 3)
                .unwrap_or(input.len());
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            i = rest
                .find('>')
                .map(|end| lt + end + 1)
                .unwrap_or(input.len());
            continue;
        }
        let Some(end) = find_tag_end(input, lt) else {
            push_text(&mut stack, &mut root, &input[lt..], lt);
            break;
        };
        let raw = &input[lt + 1..end];
        i = end + 1;
        if let Some(closing) = raw.strip_prefix('/') {
            let name = closing.trim().to_ascii_lowercase();
            close_tag(&mut stack, &mut root, &name);
            continue;
        }
        let self_closing = raw.trim_end().ends_with('/');
        let content = raw.trim_end().strip_suffix('/').unwrap_or(raw);
        let mut pos = 0;
        let name = take_tag_name(content, &mut pos);
        if name.is_empty() {
            continue;
        }
        if matches!(name.as_str(), "script" | "style") {
            i = skip_raw_element(input, i, &name);
            continue;
        }
        let attrs = parse_attrs(content, pos);
        if self_closing || VOID_TAGS.contains(&name.as_str()) {
            append(
                &mut stack,
                &mut root,
                Node::Element(Element {
                    name,
                    attrs,
                    children: Vec::new(),
                }),
            );
        } else {
            stack.push((name, attrs, Vec::new()));
        }
    }
    while let Some((name, attrs, children)) = stack.pop() {
        append(
            &mut stack,
            &mut root,
            Node::Element(Element {
                name,
                attrs,
                children,
            }),
        );
    }
    root
}

/// 从 `<` 之后扫描到闭合 `>`（跳过引号内的 `>`）。
fn find_tag_end(input: &str, lt: usize) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (offset, ch) in input[lt + 1..].char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '>' => return Some(lt + 1 + offset),
            None => {}
        }
    }
    None
}

fn skip_raw_element(input: &str, from: usize, name: &str) -> usize {
    let rest = &input[from..];
    let lower = rest.to_ascii_lowercase();
    let needle = format!("</{name}");
    match lower.find(&needle) {
        Some(pos) => {
            let after = from + pos + needle.len();
            input[after..]
                .find('>')
                .map(|end| after + end + 1)
                .unwrap_or(input.len())
        }
        None => input.len(),
    }
}

fn take_tag_name(content: &str, pos: &mut usize) -> String {
    while *pos < content.len() {
        let ch = content[*pos..].chars().next().unwrap();
        if ch.is_whitespace() {
            *pos += ch.len_utf8();
        } else {
            break;
        }
    }
    let start = *pos;
    while *pos < content.len() {
        let ch = content[*pos..].chars().next().unwrap();
        if ch.is_whitespace() || ch == '/' || ch == '>' || ch == '=' {
            break;
        }
        *pos += ch.len_utf8();
    }
    content[start..*pos].to_ascii_lowercase()
}

fn parse_attrs(content: &str, mut pos: usize) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    while pos < content.len() {
        while pos < content.len() {
            let ch = content[pos..].chars().next().unwrap();
            if ch.is_whitespace() {
                pos += ch.len_utf8();
            } else {
                break;
            }
        }
        if pos >= content.len() {
            break;
        }
        let start = pos;
        while pos < content.len() {
            let ch = content[pos..].chars().next().unwrap();
            if ch.is_whitespace() || ch == '=' || ch == '/' || ch == '>' {
                break;
            }
            pos += ch.len_utf8();
        }
        if pos == start {
            let ch = content[pos..].chars().next().unwrap();
            pos += ch.len_utf8();
            continue;
        }
        let name = content[start..pos].to_ascii_lowercase();
        while pos < content.len() {
            let ch = content[pos..].chars().next().unwrap();
            if ch.is_whitespace() {
                pos += ch.len_utf8();
            } else {
                break;
            }
        }
        let mut value = String::new();
        if pos < content.len() && content[pos..].starts_with('=') {
            pos += 1;
            while pos < content.len() {
                let ch = content[pos..].chars().next().unwrap();
                if ch.is_whitespace() {
                    pos += ch.len_utf8();
                } else {
                    break;
                }
            }
            if pos < content.len() {
                let ch = content[pos..].chars().next().unwrap();
                if ch == '"' || ch == '\'' {
                    pos += ch.len_utf8();
                    let vstart = pos;
                    if let Some(found) = content[pos..].find(ch) {
                        value = content[vstart..vstart + found].to_owned();
                        pos = vstart + found + 1;
                    } else {
                        value = content[vstart..].to_owned();
                        pos = content.len();
                    }
                } else {
                    let vstart = pos;
                    while pos < content.len() {
                        let c = content[pos..].chars().next().unwrap();
                        if c.is_whitespace() {
                            break;
                        }
                        pos += c.len_utf8();
                    }
                    value = content[vstart..pos].to_owned();
                }
            }
        }
        attrs.push((name, decode_entities(&value)));
    }
    attrs
}

fn push_text(stack: &mut [Frame], root: &mut Vec<Node>, raw: &str, base: usize) {
    let (text, source) = decode_text(raw, base);
    if text.is_empty() {
        return;
    }
    let target = if let Some((_, _, children)) = stack.last_mut() {
        children
    } else {
        root
    };
    if let Some(Node::Text(previous)) = target.last_mut() {
        previous.text.push_str(&text);
        for piece in &source {
            push_source_piece_raw(&mut previous.source, piece.len, piece.raw_len, piece.offset);
        }
    } else {
        target.push(Node::Text(TextNode { text, source }));
    }
}

fn append(stack: &mut [Frame], root: &mut Vec<Node>, node: Node) {
    if let Some((_, _, children)) = stack.last_mut() {
        children.push(node);
    } else {
        root.push(node);
    }
}

fn close_tag(stack: &mut Vec<Frame>, root: &mut Vec<Node>, name: &str) {
    let Some(index) = stack.iter().rposition(|(open, _, _)| open == name) else {
        return;
    };
    while stack.len() > index {
        let Some((open, attrs, children)) = stack.pop() else {
            break;
        };
        append(
            stack,
            root,
            Node::Element(Element {
                name: open,
                attrs,
                children,
            }),
        );
    }
}

/// 常见命名实体与数字实体（`&amp;` / `&#38;` / `&#x26;`）；未知实体保留原文。
pub(crate) fn decode_entities(input: &str) -> String {
    decode_text(input, 0).0
}

/// 同 [`decode_entities`]，同时返回解码文本每段对应的 raw 起始字节（`base` 为 `input` 在整段 raw 中的偏移）。
fn decode_text(input: &str, base: usize) -> (String, Vec<SourcePiece>) {
    let mut out = String::with_capacity(input.len());
    let mut source = Vec::new();
    if !input.contains('&') {
        push_source_piece(&mut source, input.len(), Some(base));
        out.push_str(input);
        return (out, source);
    }
    let mut i = 0;
    while let Some(rel) = input[i..].find('&') {
        let amp = i + rel;
        if amp > i {
            out.push_str(&input[i..amp]);
            push_source_piece(&mut source, amp - i, Some(base + i));
        }
        // find_limit 按字节数截断，可能落在多字节字符中间；先退到字符边界再切片。
        let mut limit = find_limit(input, amp);
        while limit > amp && !input.is_char_boundary(limit) {
            limit -= 1;
        }
        let decoded = input[amp..limit].find(';').and_then(|semi_rel| {
            let semi = amp + semi_rel;
            let body = &input[amp + 1..semi];
            let ch = if let Some(hex) = body.strip_prefix("#x").or_else(|| body.strip_prefix("#X"))
            {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            } else if let Some(dec) = body.strip_prefix('#') {
                dec.parse::<u32>().ok().and_then(char::from_u32)
            } else {
                match body {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" | "#39" => Some('\''),
                    "nbsp" => Some('\u{00a0}'),
                    "copy" => Some('©'),
                    "mdash" => Some('—'),
                    "ndash" => Some('–'),
                    "hellip" => Some('…'),
                    "middot" => Some('·'),
                    "times" => Some('×'),
                    _ => None,
                }
            }?;
            Some((ch, semi + 1))
        });
        if let Some((ch, end)) = decoded {
            out.push(ch);
            push_source_piece_raw(&mut source, ch.len_utf8(), end - amp, Some(base + amp));
            i = end;
        } else {
            out.push('&');
            push_source_piece(&mut source, 1, Some(base + amp));
            i = amp + 1;
        }
    }
    if i < input.len() {
        out.push_str(&input[i..]);
        push_source_piece(&mut source, input.len() - i, Some(base + i));
    }
    (out, source)
}

fn find_limit(input: &str, amp: usize) -> usize {
    let bytes = input.as_bytes();
    let mut end = amp + 1;
    while end < bytes.len() && end - amp <= 32 && bytes[end] != b'&' {
        end += 1;
    }
    end
}

/// 流式标签令牌：L1 归一需要把跨多个 `RawHtml` 片段的开/闭标签配对
/// （mdast 会把 `<a href="u">text</a>` 拆成独立片段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Token {
    Text(String),
    Open {
        name: String,
        attrs: Vec<(String, String)>,
    },
    Close(String),
    Void {
        name: String,
        attrs: Vec<(String, String)>,
    },
}

/// 与 [`parse`] 同规则的容错扫描：保留开/闭/空元素与文本令牌（script/style 内容丢弃）。
pub(crate) fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < input.len() {
        let Some(rel) = input[i..].find('<') else {
            push_token_text(&mut tokens, &input[i..]);
            break;
        };
        let lt = i + rel;
        if lt > i {
            push_token_text(&mut tokens, &input[i..lt]);
        }
        let rest = &input[lt..];
        if rest.starts_with("<!--") {
            i = rest
                .find("-->")
                .map(|end| lt + end + 3)
                .unwrap_or(input.len());
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            i = rest
                .find('>')
                .map(|end| lt + end + 1)
                .unwrap_or(input.len());
            continue;
        }
        let Some(end) = find_tag_end(input, lt) else {
            push_token_text(&mut tokens, &input[lt..]);
            break;
        };
        let raw = &input[lt + 1..end];
        i = end + 1;
        if let Some(closing) = raw.strip_prefix('/') {
            let name = closing.trim().to_ascii_lowercase();
            if !name.is_empty() {
                tokens.push(Token::Close(name));
            }
            continue;
        }
        let self_closing = raw.trim_end().ends_with('/');
        let content = raw.trim_end().strip_suffix('/').unwrap_or(raw);
        let mut pos = 0;
        let name = take_tag_name(content, &mut pos);
        if name.is_empty() {
            continue;
        }
        if matches!(name.as_str(), "script" | "style") {
            i = skip_raw_element(input, i, &name);
            continue;
        }
        let attrs = parse_attrs(content, pos);
        if self_closing || VOID_TAGS.contains(&name.as_str()) {
            tokens.push(Token::Void { name, attrs });
        } else {
            tokens.push(Token::Open { name, attrs });
        }
    }
    tokens
}

fn push_token_text(tokens: &mut Vec<Token>, raw: &str) {
    let text = decode_entities(raw);
    if text.is_empty() {
        return;
    }
    if let Some(Token::Text(previous)) = tokens.last_mut() {
        previous.push_str(&text);
    } else {
        tokens.push(Token::Text(text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn elements(nodes: &[Node]) -> Vec<&Element> {
        nodes
            .iter()
            .filter_map(|node| match node {
                Node::Element(el) => Some(el),
                Node::Text(_) => None,
            })
            .collect()
    }

    #[test]
    fn parses_nested_tags_attrs_and_entities() {
        let nodes = parse(
            r#"<div align="center"><a href="x?a=1&amp;b=2"><img src="a.png" alt='图' width=240></a></div>"#,
        );
        let div = nodes.first();
        let Some(Node::Element(div)) = div else {
            panic!("expected div");
        };
        assert_eq!(div.attr("align"), Some("center"));
        let link = elements(&div.children).first().copied().unwrap();
        assert_eq!(link.name, "a");
        assert_eq!(link.attr("href"), Some("x?a=1&b=2"));
        let img = elements(&link.children).first().copied().unwrap();
        assert_eq!(img.name, "img");
        assert_eq!(img.attr("src"), Some("a.png"));
        assert_eq!(img.attr("alt"), Some("图"));
        assert_eq!(img.attr("width"), Some("240"));
    }

    #[test]
    fn skips_comments_scripts_and_styles_but_keeps_text() {
        let nodes = parse(
            "<!-- c --><p>a <script>alert(1)</script><style>.x{}</style><unknown>b</unknown></p>",
        );
        let Some(Node::Element(p)) = nodes.first() else {
            panic!("expected p");
        };
        fn texts(nodes: &[Node], out: &mut String) {
            for node in nodes {
                match node {
                    Node::Text(node) => out.push_str(&node.text),
                    Node::Element(el) => texts(&el.children, out),
                }
            }
        }
        let mut text = String::new();
        texts(&p.children, &mut text);
        assert!(text.contains('a') && text.contains('b'), "text: {text}");
        assert!(!text.contains("alert") && !text.contains(".x"));
    }

    #[test]
    fn entity_decoder_does_not_panic_on_multibyte_limit() {
        let input = "&一二三四五六七八九十甲";
        assert_eq!(decode_entities(input), input);
        assert_eq!(decode_entities("&amp;"), "&");
    }

    #[test]
    fn deeply_nested_html_stops_at_depth_cap() {
        let mut html = "<div>".repeat(500);
        html.push_str("deep");
        let nodes = parse(&html);
        fn depth(nodes: &[Node]) -> usize {
            nodes
                .iter()
                .map(|node| match node {
                    Node::Text(_) => 0,
                    Node::Element(element) => 1 + depth(&element.children),
                })
                .max()
                .unwrap_or(0)
        }
        assert!(depth(&nodes) <= MAX_HTML_DEPTH);
        assert!(depth(&nodes) > 1);
    }

    #[test]
    fn tolerates_unclosed_and_orphan_closing_tags() {
        let nodes = parse("<p><strong>x</p></div><br/>");
        let Some(Node::Element(p)) = nodes.first() else {
            panic!("expected p");
        };
        assert_eq!(p.children.len(), 1);
        let Node::Element(strong) = &p.children[0] else {
            panic!("expected strong");
        };
        assert!(matches!(strong.children.first(), Some(Node::Text(t)) if t.text == "x"));
    }

    #[test]
    fn tokenize_splits_open_close_and_void_tags() {
        let tokens =
            tokenize(r#"<a href="u">t<br><img src="p.png" alt="图"></a><script>x</script>"#);
        assert!(matches!(&tokens[0], Token::Open { name, .. } if name == "a"));
        assert_eq!(tokens[1], Token::Text("t".to_owned()));
        assert!(matches!(&tokens[2], Token::Void { name, .. } if name == "br"));
        assert!(
            matches!(&tokens[3], Token::Void { name, attrs } if name == "img" && attrs.iter().any(|(k, v)| k == "src" && v == "p.png"))
        );
        assert_eq!(tokens[4], Token::Close("a".to_owned()));
        assert_eq!(tokens.len(), 5);
    }
}
