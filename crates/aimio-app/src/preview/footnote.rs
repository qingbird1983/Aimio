//! 脚注环节：编号索引、上标编号、定义行（编号 + 内容 + `↩` 回链）。
//!
//! 编号按正文引用首次出现顺序分配；未被引用的定义按定义顺序续号。
//! 点击跳转走内部链接（`aimio://footnote/def|ref/<number>`），由 `md_view` 解析成顶层块索引。

use aimio_md::{Document, Node, NodeKind};

use crate::preview::document_theme::{DocumentColors, TYPOGRAPHY};
use crate::preview::md_inline;
use crate::preview::md_view::{LinkClick, click_link};

/// 正文引用点击 → 跳脚注定义的内部 URL 前缀。
pub(crate) const FOOTNOTE_DEF_PREFIX: &str = "aimio://footnote/def/";
/// 脚注 `↩` 回链点击 → 跳首次引用处的内部 URL 前缀。
pub(crate) const FOOTNOTE_REF_PREFIX: &str = "aimio://footnote/ref/";

struct Entry {
    identifier: String,
    number: u32,
    def_block: Option<usize>,
    ref_block: Option<usize>,
}

/// 文档脚注索引（编号、定义/首次引用所在顶层块）。
#[derive(Default)]
pub(crate) struct FootnoteIndex {
    entries: Vec<Entry>,
}

impl FootnoteIndex {
    /// 扫描文档构建索引；不含 `[^` 的文档直接返回空索引（10 万字长文零成本）。
    pub(crate) fn build(doc: &Document) -> Self {
        if !doc.source().contains("[^") {
            return Self::default();
        }
        let mut index = Self::default();
        for (block_index, block) in doc.blocks().iter().enumerate() {
            collect_refs(block, block_index, &mut index);
        }
        for (block_index, block) in doc.blocks().iter().enumerate() {
            if let NodeKind::FootnoteDefinition { identifier, .. } = block.kind() {
                let key = normalize(identifier);
                if let Some(entry) = index
                    .entries
                    .iter_mut()
                    .find(|entry| normalize(&entry.identifier) == key)
                {
                    if entry.def_block.is_none() {
                        entry.def_block = Some(block_index);
                    }
                } else {
                    let number = index.entries.len() as u32 + 1;
                    index.entries.push(Entry {
                        identifier: identifier.clone(),
                        number,
                        def_block: Some(block_index),
                        ref_block: None,
                    });
                }
            }
        }
        index
    }

    /// 标识符对应的脚注编号（无定义/未出现均返回 `None`）。
    pub(crate) fn number(&self, identifier: &str) -> Option<u32> {
        let key = normalize(identifier);
        self.entries
            .iter()
            .find(|entry| normalize(&entry.identifier) == key)
            .map(|entry| entry.number)
    }

    /// 定义行用：(编号, 是否被引用过)。
    pub(crate) fn definition_info(&self, identifier: &str) -> Option<(u32, bool)> {
        let key = normalize(identifier);
        self.entries
            .iter()
            .find(|entry| normalize(&entry.identifier) == key)
            .map(|entry| (entry.number, entry.ref_block.is_some()))
    }

    /// 编号对应的脚注定义所在顶层块索引。
    pub(crate) fn def_block(&self, number: u32) -> Option<usize> {
        self.entry(number).and_then(|entry| entry.def_block)
    }

    /// 编号对应的首次引用所在顶层块索引。
    pub(crate) fn ref_block(&self, number: u32) -> Option<usize> {
        self.entry(number).and_then(|entry| entry.ref_block)
    }

    fn entry(&self, number: u32) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.number == number)
    }
}

/// 上标数字（Unicode 上标字符拼接，支持多位数）。
pub(crate) fn superscript(number: u32) -> String {
    const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    number
        .to_string()
        .chars()
        .map(|ch| DIGITS[ch.to_digit(10).unwrap_or(0) as usize])
        .collect()
}

fn normalize(identifier: &str) -> String {
    identifier
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn collect_refs(node: &Node, block_index: usize, index: &mut FootnoteIndex) {
    if let NodeKind::FootnoteReference { identifier, .. } = node.kind() {
        let key = normalize(identifier);
        if !index
            .entries
            .iter()
            .any(|entry| normalize(&entry.identifier) == key)
        {
            let number = index.entries.len() as u32 + 1;
            index.entries.push(Entry {
                identifier: identifier.clone(),
                number,
                def_block: None,
                ref_block: Some(block_index),
            });
        }
    }
    for child in node.children() {
        collect_refs(child, block_index, index);
    }
}

/// 渲染 `FootnoteDefinition` 块：编号 + 正文行内 runs + `↩` 回链。
pub(crate) fn render_definition(
    ui: &mut cpui::Ui<'_>,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    links: &mut Option<LinkClick>,
    footnotes: &FootnoteIndex,
) {
    let identifier = match node.kind() {
        NodeKind::FootnoteDefinition { identifier, .. } => identifier.as_str(),
        _ => return,
    };
    let info = footnotes.definition_info(identifier);
    ui.row().w_fill().gap(6).children(|ui| {
        if let Some((number, _)) = info {
            ui.text(format!("{number}.")).text_color(colors.caption);
        }
        ui.column().w_fill().children(|ui| {
            let element = ui
                .rich_text::<String>(|t| {
                    md_inline::render_children(t, doc, node.children(), colors, footnotes);
                    if let Some((number, true)) = info {
                        t.link(" ↩", format!("{FOOTNOTE_REF_PREFIX}{number}"));
                    }
                })
                .line_height(TYPOGRAPHY.body.line_height)
                .text_size(TYPOGRAPHY.body.size);
            if let Some(url) = element.selectable().clicked_key() {
                click_link(&url, links);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_first_reference_and_unreferenced_definitions() {
        let doc = Document::parse("甲[^b] 乙[^a] 丙[^b]\n\n[^a]: A\n\n[^unused]: U\n\n[^b]: B\n")
            .expect("parses");
        let index = FootnoteIndex::build(&doc);
        assert_eq!(index.number("b"), Some(1));
        assert_eq!(index.number("a"), Some(2));
        assert_eq!(index.number("unused"), Some(3));
        assert_eq!(index.number("missing"), None);
        assert_eq!(index.definition_info("a"), Some((2, true)));
        assert_eq!(index.definition_info("unused"), Some((3, false)));
        assert_eq!(superscript(12), "¹²");
        // 引用在块 0；定义块按文档顺序：a=1, unused=2, b=3。
        assert_eq!(index.ref_block(1), Some(0));
        assert_eq!(index.def_block(2), Some(1));
        assert_eq!(index.def_block(1), Some(3));
    }

    #[test]
    fn documents_without_footnotes_build_empty_index() {
        let doc = Document::parse("普通正文").expect("parses");
        assert!(FootnoteIndex::build(&doc).entries.is_empty());
    }
}
