//! `<style>` 内的极简 CSS：简单选择器（标签 / `.class` / `#id`）与声明级联。

#[derive(Clone)]
pub(super) struct CssRule {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    specificity: u16,
    pub(super) declarations: Vec<(String, String)>,
}

/// 规则总数上限（审计 16·17）：`matching` 对每个元素线性扫全部规则，数万条
/// 规则 × 5000 元素是秒级卡顿；超限截断（保留源顺序靠前的规则）。
const MAX_RULES: usize = 500;

/// 收集文档内所有 `<style>` 的规则（不执行脚本，仅解析静态文本）。
pub(super) fn collect(doc: &roxmltree::Document<'_>) -> Vec<CssRule> {
    let mut rules = Vec::new();
    for node in doc.descendants() {
        if !node.is_element() || node.tag_name().name() != "style" {
            continue;
        }
        let css: String = node
            .descendants()
            .filter(|child| child.is_text())
            .filter_map(|child| child.text())
            .collect();
        parse_into(&strip_comments(&css), &mut rules);
        if rules.len() >= MAX_RULES {
            rules.truncate(MAX_RULES);
            break;
        }
    }
    rules.truncate(MAX_RULES);
    rules
}

fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = match rest[start + 2..].find("*/") {
            Some(end) => &rest[start + 2 + end + 2..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

fn parse_into(css: &str, out: &mut Vec<CssRule>) {
    for block in css.split('}') {
        let Some((selectors, body)) = block.split_once('{') else {
            continue;
        };
        let declarations = parse_declarations(body);
        if declarations.is_empty() {
            continue;
        }
        for raw in selectors.split(',') {
            if let Some((tag, id, classes)) = parse_selector(raw.trim()) {
                let mut specificity = u16::from(tag.is_some());
                specificity += (classes.len() as u16) * 10;
                specificity += if id.is_some() { 100 } else { 0 };
                out.push(CssRule {
                    tag,
                    id,
                    classes,
                    specificity,
                    declarations: declarations.clone(),
                });
            }
        }
    }
}

fn parse_declarations(body: &str) -> Vec<(String, String)> {
    let mut declarations = Vec::new();
    for declaration in body.split(';') {
        let Some((name, value)) = declaration.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().trim_end_matches("!important").trim();
        if !name.is_empty() && !value.is_empty() {
            declarations.push((name, value.to_owned()));
        }
    }
    declarations
}

fn parse_selector(selector: &str) -> Option<(Option<String>, Option<String>, Vec<String>)> {
    if selector.is_empty() {
        return None;
    }
    if selector == "*" {
        return Some((None, None, Vec::new()));
    }
    let bytes = selector.as_bytes();
    let mut at = 0;
    let mut tag = None;
    if bytes[0].is_ascii_alphabetic() || bytes[0] == b'_' {
        let start = at;
        while at < bytes.len()
            && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'-' || bytes[at] == b'_')
        {
            at += 1;
        }
        tag = Some(selector[start..at].to_owned());
    }
    let mut id = None;
    let mut classes = Vec::new();
    while at < bytes.len() {
        let kind = bytes[at];
        if kind != b'.' && kind != b'#' {
            return None;
        }
        at += 1;
        let start = at;
        while at < bytes.len()
            && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'-' || bytes[at] == b'_')
        {
            at += 1;
        }
        if at == start {
            return None;
        }
        let value = selector[start..at].to_owned();
        if kind == b'.' {
            classes.push(value);
        } else if id.replace(value).is_some() {
            return None;
        }
    }
    if tag.is_none() && id.is_none() && classes.is_empty() {
        return None;
    }
    Some((tag, id, classes))
}

/// 返回命中该元素的规则，按 (优先级, 源顺序) 升序，调用方依次应用即可完成级联。
pub(super) fn matching<'a>(
    node: &roxmltree::Node<'_, '_>,
    rules: &'a [CssRule],
) -> Vec<&'a CssRule> {
    let mut matched: Vec<(u16, usize, &CssRule)> = Vec::new();
    for (order, rule) in rules.iter().enumerate() {
        if rule.matches(node) {
            matched.push((rule.specificity, order, rule));
        }
    }
    matched.sort_by_key(|&(specificity, order, _)| (specificity, order));
    matched.into_iter().map(|(_, _, rule)| rule).collect()
}

impl CssRule {
    fn matches(&self, node: &roxmltree::Node<'_, '_>) -> bool {
        if let Some(tag) = &self.tag
            && node.tag_name().name() != tag
        {
            return false;
        }
        if let Some(id) = &self.id
            && node.attribute("id") != Some(id.as_str())
        {
            return false;
        }
        if !self.classes.is_empty() {
            let Some(class_attr) = node.attribute("class") else {
                return false;
            };
            if !self
                .classes
                .iter()
                .all(|class| class_attr.split_whitespace().any(|item| item == class))
            {
                return false;
            }
        }
        true
    }
}
