//! 引用式链接/图片定义与脚注定义的查找(按规范化标识符)。

use std::collections::HashMap;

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
    /// 原始标签均可。查找走解析落地时构建的索引([`collect_definitions`]),O(1)
    /// (审计 13·21:渲染每个引用式链接每帧查一次,全树递归会把查找变成 O(文档)。
    pub fn link_definition(&self, identifier: &str) -> Option<&LinkDefinition> {
        self.definitions.get(&normalize(identifier))
    }

    /// 按标识符查找脚注定义 `[^id]: ...` 的 AST 节点。
    pub fn footnote_definition(&self, identifier: &str) -> Option<&Node> {
        find_footnote(self.root(), &normalize(identifier))
    }
}

/// 遍历整棵树收集 `Definition` 节点,按规范化标识符建索引(同名取首个)。
pub(crate) fn collect_definitions(root: &Node) -> HashMap<String, LinkDefinition> {
    let mut map = HashMap::new();
    collect_into(root, &mut map);
    map
}

fn collect_into(node: &Node, map: &mut HashMap<String, LinkDefinition>) {
    if let NodeKind::Definition {
        identifier,
        label,
        url,
        title,
    } = node.kind()
    {
        let key = normalize(identifier);
        map.entry(key).or_insert_with(|| LinkDefinition {
            identifier: identifier.clone(),
            label: label.clone(),
            url: url.clone(),
            title: title.clone(),
        });
    }
    for child in node.children() {
        collect_into(child, map);
    }
}

fn normalize(identifier: &str) -> String {
    identifier
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_definition_wins_and_lookup_is_normalized() {
        let doc = Document::parse(
            "[ref]: https://first.example\n\n[see][REF]\n\n[ref]: https://second.example\n",
        )
        .expect("parses");
        let definition = doc.link_definition("REF ").expect("normalized hit");
        assert_eq!(definition.url, "https://first.example");
        assert_eq!(definition.identifier, "ref");
        assert!(doc.link_definition("missing").is_none());
    }

    #[test]
    fn empty_document_has_no_definitions() {
        let doc = Document::parse("普通正文").expect("parses");
        assert!(doc.link_definition("x").is_none());
    }
}
