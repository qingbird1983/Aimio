//! 块切分：把文档切成翻译单元（可翻译叶子块 + 原样保留块）。

use std::ops::Range;

use aimio_markdown::parse::{Document, Node, NodeKind};

use crate::key::content_key;

/// 翻译单元种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    Paragraph,
    Heading,
    /// 整张表格：按单元格切分会让对照视图与导出无法拼回合法表格（管道符与对齐行会断）。
    Table,
    /// 原样保留、不送译（代码块 / 数学 / HTML / 分隔线 / 链接定义）。
    Verbatim,
}

impl UnitKind {
    /// 是否需要翻译。
    pub fn is_translatable(self) -> bool {
        !matches!(self, UnitKind::Verbatim)
    }
}

/// 一个翻译单元：原文切片 + 内容哈希键 + 原文范围。
///
/// 单元按原文顺序排列，覆盖文档里除块间空行外的全部内容——渲染对照视图与导出译文时
/// 按顺序拼接即可重建文档。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationUnit {
    kind: UnitKind,
    range: Range<usize>,
    source: String,
    key: String,
}

impl TranslationUnit {
    /// 单元种类。
    pub fn kind(&self) -> UnitKind {
        self.kind
    }

    /// 单元在原文中的字节范围（左闭右开）。
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// 原文切片（块级源码，含 Markdown 标记）。
    pub fn source(&self) -> &str {
        &self.source
    }

    /// 内容哈希键——译文缓存的键。
    pub fn key(&self) -> &str {
        &self.key
    }

    /// 是否需要翻译。
    pub fn is_translatable(&self) -> bool {
        self.kind.is_translatable()
    }
}

/// 把文档切成翻译单元，按原文顺序。
pub fn split_units(doc: &Document) -> Vec<TranslationUnit> {
    let mut units = Vec::new();
    for block in doc.blocks() {
        collect(block, doc, &mut units);
    }
    units
}

fn collect(node: &Node, doc: &Document, out: &mut Vec<TranslationUnit>) {
    let kind = match node.kind() {
        NodeKind::Paragraph => Some(UnitKind::Paragraph),
        NodeKind::Heading { .. } => Some(UnitKind::Heading),
        NodeKind::Table { .. } => Some(UnitKind::Table),
        // 容器：递归到叶子块。
        NodeKind::Root
        | NodeKind::Blockquote
        | NodeKind::List { .. }
        | NodeKind::ListItem { .. }
        | NodeKind::FootnoteDefinition { .. } => {
            for child in node.children() {
                collect(child, doc, out);
            }
            None
        }
        // 原样保留：代码、公式、HTML、分隔线、链接定义、文首元数据都不能被翻译改写。
        NodeKind::Code { .. }
        | NodeKind::Yaml { .. }
        | NodeKind::Math { .. }
        | NodeKind::Html { .. }
        | NodeKind::ThematicBreak
        | NodeKind::Definition { .. }
        | NodeKind::Other => Some(UnitKind::Verbatim),
        // 行内节点与表格内部节点（行 / 单元格）不单独成单元：表格整体是一个单元。
        _ => None,
    };
    if let Some(kind) = kind {
        let source = doc.slice(node).to_owned();
        let key = content_key(&source);
        out.push(TranslationUnit {
            kind,
            range: node.range(),
            source,
            key,
        });
    }
}
