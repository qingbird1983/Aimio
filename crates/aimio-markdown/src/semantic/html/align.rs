//! HTML `align` 跨顶层块传播状态栈（迁自 app `preview/html/align.rs`，改用自有 Align）。

use super::attrs::element_align;
use super::parse;

/// 跨 Markdown 顶层块的 HTML 对齐状态栈（`<div align="center">` 开、`</div>` 闭）。
///
/// 每遇到一个顶层 `Html` 块更新栈并返回当前生效的继承对齐（`None` 表示未指定）。
pub(crate) fn track_align(
    value: &str,
    stack: &mut Vec<(String, Option<crate::semantic::Align>)>,
) -> Option<crate::semantic::Align> {
    let mut index = 0;
    while let Some(relative) = value[index..].find('<') {
        let left = index + relative;
        let Some(end) = value[left + 1..].find('>').map(|end| left + 1 + end) else {
            break;
        };
        let raw = value[left + 1..end].trim();
        index = end + 1;
        if raw.is_empty() || raw.starts_with('!') || raw.starts_with('?') {
            continue;
        }
        if let Some(closing) = raw.strip_prefix('/') {
            let name = closing
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_end_matches('/')
                .to_ascii_lowercase();
            if let Some(position) = stack.iter().rposition(|(tag, _)| *tag == name) {
                stack.truncate(position);
            }
            continue;
        }
        if raw.ends_with('/') {
            continue;
        }
        let parsed = parse::parse(&format!("<{raw}>"));
        let Some(parse::Node::Element(element)) = parsed.first() else {
            continue;
        };
        let align = element_align(element);
        // 只跟踪块级容器；行内标签不进入栈，避免意外打断外层对齐。
        const BLOCKS: &[&str] = &[
            "div",
            "p",
            "center",
            "section",
            "article",
            "main",
            "header",
            "footer",
            "aside",
            "nav",
            "figure",
            "blockquote",
            "details",
        ];
        if BLOCKS.contains(&element.name.as_str())
            && (align.is_some() || stack.iter().any(|(_, a)| a.is_some()))
        {
            stack.push((element.name.clone(), align));
        }
    }
    stack.iter().rev().find_map(|(_, align)| *align)
}
