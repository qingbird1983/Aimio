//! 大纲：按文档顺序收集标题（递归到引用块 / 列表等容器内部）。

use std::ops::Range;

use crate::parse::{Document, Node, NodeKind};

/// 一个可跳转的标题：层级、去掉 Markdown 标记的文本、原文范围。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub depth: u8,
    pub text: String,
    pub range: Range<usize>,
}

/// 收集整篇文档的标题，按出现顺序。
pub fn outline(doc: &Document) -> Vec<Heading> {
    let mut headings = Vec::new();
    for block in doc.blocks() {
        collect(block, doc, &mut headings);
    }
    headings
}

fn collect(node: &Node, doc: &Document, out: &mut Vec<Heading>) {
    if let NodeKind::Heading { depth } = node.kind() {
        out.push(Heading {
            depth: *depth,
            text: heading_text(node, doc),
            range: node.range(),
        });
        return;
    }
    for child in node.children() {
        collect(child, doc, out);
    }
}

/// 标题文本 = 文本叶子的拼接（去掉 `**` / `` ` `` 等标记）。
fn heading_text(node: &Node, doc: &Document) -> String {
    let mut text = String::new();
    collect_text(node, &mut text);
    let trimmed = text.trim();
    if !trimmed.is_empty() {
        return trimmed.to_owned();
    }
    // 没有文本叶子（例如只有图片）时退回源码，再去掉前导 #。
    doc.slice(node).trim_start_matches('#').trim().to_owned()
}

fn collect_text(node: &Node, out: &mut String) {
    match node.kind() {
        NodeKind::Text { value }
        | NodeKind::InlineCode { value }
        | NodeKind::InlineMath { value } => {
            out.push_str(value);
        }
        // 图片标题走 alt：setext 标题 `![alt](x)\n===` 的 fallback 会把下划线
        // 一并当源码拼进来（审计 18·19）。
        NodeKind::Image { alt, .. } | NodeKind::ImageReference { alt, .. } => {
            out.push_str(alt);
        }
        _ => {}
    }
    for child in node.children() {
        collect_text(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headings(source: &str) -> Vec<Heading> {
        let doc = Document::parse(source).expect("parse");
        outline(&doc)
    }

    #[test]
    fn collects_headings_in_document_order() {
        let items = headings("# 一\n\n正文\n\n## 二\n\n### 三\n");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].depth, 1);
        assert_eq!(items[1].depth, 2);
        assert_eq!(items[2].depth, 3);
        assert_eq!(items[1].text, "二");
    }

    #[test]
    fn strips_inline_markup_from_text() {
        let items = headings("## **粗体** 与 `代码`\n");
        assert_eq!(items[0].text, "粗体 与 代码");
    }

    #[test]
    fn finds_headings_inside_containers() {
        let items = headings("# 顶层\n\n> ## 引用里的标题\n");
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].text, "引用里的标题");
    }

    #[test]
    fn empty_heading_keeps_an_empty_text() {
        let items = headings("##\n\n正文\n");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "");
    }

    #[test]
    fn setext_image_heading_uses_the_alt_text() {
        // `![alt](x.png)` + setext `===` 下划线：fallback 会把下划线当源码拼进来，
        // 大纲文本应取 alt（审计 18·19）。
        let items = headings("![示意图](x.png)\n===\n");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].depth, 1);
        assert_eq!(items[0].text, "示意图");
    }
}
