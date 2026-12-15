//! 引用式链接/图片定义与脚注定义的查找(按规范化标识符)。

use crate::{Document, Node, NodeKind};

/// 引用式链接/图片的定义目标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkDefinition {
    /// 解析库规范化后的标识符。
    pub identifier: String,
    /// 原文标签(缺省时 None)。
    pub label: Option<String>,
    /// 目标地址。
    pub url: String,
    /// 可选标题。
    pub title: Option<String>,
}

impl Document {
    /// 按标识符查找引用式链接/图片的 `[id]: url "title"` 定义(首个定义生效)。
    ///
    /// 标识符按「小写 + 空白折叠」比较,调用方传 `LinkReference` / `ImageReference` /
    /// 原始标签均可。
    pub fn link_definition(&self, identifier: &str) -> Option<LinkDefinition> {
        let node = find_definition(self.root(), &normalize(identifier))?;
        match node.kind() {
            NodeKind::Definition {
                identifier,
                label,
                url,
                title,
            } => Some(LinkDefinition {
                identifier: identifier.clone(),
                label: label.clone(),
                url: url.clone(),
                title: title.clone(),
            }),
            _ => None,
        }
    }

    /// 按标识符查找脚注定义 `[^id]: ...` 的 AST 节点。
    pub fn footnote_definition(&self, identifier: &str) -> Option<&Node> {
        find_footnote(self.root(), &normalize(identifier))
    }
}

fn normalize(identifier: &str) -> String {
    identifier
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn find_definition<'a>(node: &'a Node, wanted: &str) -> Option<&'a Node> {
    if let NodeKind::Definition { identifier, .. } = node.kind()
        && normalize(identifier) == wanted
    {
        return Some(node);
    }
    node.children()
        .iter()
        .find_map(|child| find_definition(child, wanted))
}

fn find_footnote<'a>(node: &'a Node, wanted: &str) -> Option<&'a Node> {
    if let NodeKind::FootnoteDefinition { identifier, .. } = node.kind()
        && normalize(identifier) == wanted
    {
        return Some(node);
    }
    node.children()
        .iter()
        .find_map(|child| find_footnote(child, wanted))
}
