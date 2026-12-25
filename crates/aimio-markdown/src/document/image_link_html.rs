//! HTML 图片标签定位（Phase-22 统一媒体域）：与 L1 语义 HTML 解析同口径忽略
//! 注释/script/style/template/noscript/head/title、`<caption>` 与嵌套表内容，按语义层图序
//! 返回第 N 张有效 `<img>` 标签文本与 raw 起始偏移。

struct Elem {
    name: String,
    start: usize,
    end: usize,
    attrs: Vec<(String, String)>,
    children: Vec<Elem>,
}

impl Elem {
    fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }
}

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

const SKIPPED: &[&str] = &["script", "style", "template", "noscript", "head", "title"];

fn find_tag_end(input: &str, lt: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut quote = 0u8;
    let mut i = lt + 1;
    while i < bytes.len() {
        let byte = bytes[i];
        if quote != 0 {
            if byte == quote {
                quote = 0;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = byte;
        } else if byte == b'>' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_ci(hay: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (from..=hay.len() - needle.len())
        .find(|&pos| hay[pos..pos + needle.len()].eq_ignore_ascii_case(needle))
}

fn skip_raw_element(input: &str, from: usize, name: &str) -> usize {
    let bytes = input.as_bytes();
    let needle = format!("</{name}");
    let Some(pos) = find_ci(bytes, from, needle.as_bytes()) else {
        return input.len();
    };
    let after = pos + needle.len();
    input[after..]
        .find('>')
        .map(|end| after + end + 1)
        .unwrap_or(input.len())
}

fn take_tag_name(raw: &str, pos: &mut usize) -> String {
    let bytes = raw.as_bytes();
    while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
    let start = *pos;
    while *pos < bytes.len() {
        let byte = bytes[*pos];
        if byte.is_ascii_whitespace() || byte == b'/' || byte == b'>' || byte == b'=' {
            break;
        }
        *pos += 1;
    }
    raw[start..*pos].to_ascii_lowercase()
}

fn parse_attrs(raw: &str, mut pos: usize) -> Vec<(String, String)> {
    let bytes = raw.as_bytes();
    let mut attrs = Vec::new();
    while pos < bytes.len() {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let start = pos;
        while pos < bytes.len()
            && !bytes[pos].is_ascii_whitespace()
            && !matches!(bytes[pos], b'=' | b'/' | b'>')
        {
            pos += 1;
        }
        if pos == start {
            pos += 1;
            continue;
        }
        let name = raw[start..pos].to_ascii_lowercase();
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let mut value = String::new();
        if pos < bytes.len() && bytes[pos] == b'=' {
            pos += 1;
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if pos < bytes.len() {
                let quote = bytes[pos];
                if quote == b'"' || quote == b'\'' {
                    pos += 1;
                    let vstart = pos;
                    while pos < bytes.len() && bytes[pos] != quote {
                        pos += 1;
                    }
                    value = raw[vstart..pos].to_owned();
                    if pos < bytes.len() {
                        pos += 1;
                    }
                } else {
                    let vstart = pos;
                    while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() {
                        pos += 1;
                    }
                    value = raw[vstart..pos].to_owned();
                }
            }
        }
        attrs.push((name, value));
    }
    attrs
}

fn parse(input: &str) -> Vec<Elem> {
    let bytes = input.as_bytes();
    let mut stack: Vec<Elem> = Vec::new();
    let mut root: Vec<Elem> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = input[i..].find('<') else {
            break;
        };
        let lt = i + rel;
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
            break;
        };
        let raw = &input[lt + 1..end];
        i = end + 1;
        if let Some(closing) = raw.strip_prefix('/') {
            let name = closing.trim().to_ascii_lowercase();
            if let Some(index) = stack.iter().rposition(|open| open.name == name) {
                while stack.len() > index {
                    let element = stack.pop().expect("pushed frame");
                    push_elem(&mut stack, &mut root, element);
                }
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
        if name == "script" || name == "style" {
            i = skip_raw_element(input, i, &name);
            continue;
        }
        let attrs = parse_attrs(content, pos);
        let element = Elem {
            name: name.clone(),
            start: lt,
            end: end + 1,
            attrs,
            children: Vec::new(),
        };
        if self_closing || VOID.contains(&name.as_str()) {
            push_elem(&mut stack, &mut root, element);
        } else {
            stack.push(element);
        }
    }
    while let Some(element) = stack.pop() {
        push_elem(&mut stack, &mut root, element);
    }
    root
}

fn push_elem(stack: &mut [Elem], root: &mut Vec<Elem>, element: Elem) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(element);
    } else {
        root.push(element);
    }
}

fn has_src(element: &Elem) -> bool {
    element
        .attr("src")
        .is_some_and(|value| !value.trim().is_empty())
}

fn find_descendant<'a>(element: &'a Elem, name: &str) -> Option<&'a Elem> {
    for child in &element.children {
        if child.name == name {
            return Some(child);
        }
        if let Some(found) = find_descendant(child, name) {
            return Some(found);
        }
    }
    None
}

fn collect(nodes: &[Elem], raw: &str, out: &mut Vec<(String, usize)>) {
    for element in nodes {
        if SKIPPED.contains(&element.name.as_str()) {
            continue;
        }
        match element.name.as_str() {
            "img" | "picture" => {
                let image = if element.name == "img" {
                    Some(element)
                } else {
                    find_descendant(element, "img")
                };
                if let Some(image) = image
                    && has_src(image)
                {
                    out.push((raw[image.start..image.end].to_owned(), image.start));
                }
            }
            "table" => collect_table(&element.children, raw, out),
            _ => collect(&element.children, raw, out),
        }
    }
}

/// 表格单元按语义层 `parse_html_table` 口径：只走 thead/tbody/tfoot/tr/td|th，忽略 caption；
/// 单元格内嵌套表内容被语义层丢弃（`cell_pieces` 忽略 `Block::Table`），同样跳过。
fn collect_table(nodes: &[Elem], raw: &str, out: &mut Vec<(String, usize)>) {
    for element in nodes {
        match element.name.as_str() {
            "thead" | "tbody" | "tfoot" => collect_table(&element.children, raw, out),
            "tr" => {
                for cell in &element.children {
                    if matches!(cell.name.as_str(), "td" | "th") {
                        collect_cell(&cell.children, raw, out);
                    }
                }
            }
            _ => {}
        }
    }
}

fn collect_cell(nodes: &[Elem], raw: &str, out: &mut Vec<(String, usize)>) {
    for element in nodes {
        if SKIPPED.contains(&element.name.as_str()) {
            continue;
        }
        match element.name.as_str() {
            "table" | "source" | "br" | "hr" => {}
            "img" => {
                if has_src(element) {
                    out.push((raw[element.start..element.end].to_owned(), element.start));
                }
            }
            "picture" => {
                if let Some(image) = find_descendant(element, "img")
                    && has_src(image)
                {
                    out.push((raw[image.start..image.end].to_owned(), image.start));
                }
            }
            _ => collect_cell(&element.children, raw, out),
        }
    }
}

/// 第 `ordinal` 张 HTML 图片的原始 `<img ...>` 标签文本（不含外层 `<p>` / `<a>`；
/// 表格内图片也计入，与语义层整块 raw 的全图序一致）。
pub fn image_tag(raw: &str, ordinal: usize) -> Option<String> {
    image_tag_at(raw, ordinal).map(|(tag, _)| tag)
}

/// 同 [`image_tag`]，并返回标签在 `raw` 中的起始字节偏移（源码卡编辑映射回整块 raw）。
pub fn image_tag_at(raw: &str, ordinal: usize) -> Option<(String, usize)> {
    let nodes = parse(raw);
    let mut images = Vec::new();
    collect(&nodes, raw, &mut images);
    images.into_iter().nth(ordinal)
}
