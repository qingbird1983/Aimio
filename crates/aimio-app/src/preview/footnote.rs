//! 脚注环节：编号索引（编号、定义/各次引用所在顶层块）。
//!
//! 编号按正文引用首次出现顺序分配；未被引用的定义按定义顺序续号。
//! 点击跳转走内部链接（`aimio://footnote/def/<number>` /
//! `aimio://footnote/ref/<number>/<index>`），由阅读覆盖层解析成顶层块索引。

use aimio_md::{Document, Node, NodeKind};

#[cfg(test)]
pub(crate) use aimio_markdown::typeset::footnote::superscript;
pub(crate) use aimio_markdown::typeset::footnote::{FOOTNOTE_DEF_PREFIX, FOOTNOTE_REF_PREFIX};

struct Entry {
    /// 规范化后的标识符（小写 + 空白折叠）：查询时只 normalize 查询词一次，不再对
    /// 每个 Entry 现场分配（审计 13·25）。
    key: String,
    number: u32,
    def_block: Option<usize>,
    /// 每次引用所在顶层块索引（按出现顺序，重复引用保留重复项）。
    ref_blocks: Vec<usize>,
}

/// 文档脚注索引（编号、定义/各次引用所在顶层块）。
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
                if let Some(entry) = index.entries.iter_mut().find(|entry| entry.key == key) {
                    if entry.def_block.is_none() {
                        entry.def_block = Some(block_index);
                    }
                } else {
                    let number = index.entries.len() as u32 + 1;
                    index.entries.push(Entry {
                        key,
                        number,
                        def_block: Some(block_index),
                        ref_blocks: Vec::new(),
                    });
                }
            }
        }
        index
    }

    /// 标识符对应的脚注编号（无定义/未出现均返回 `None`；测试辅助）。
    #[cfg(test)]
    pub(crate) fn number(&self, identifier: &str) -> Option<u32> {
        let key = normalize(identifier);
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| entry.number)
    }

    /// 定义行用：(编号, 引用次数)（测试辅助）。
    #[cfg(test)]
    pub(crate) fn definition_info(&self, identifier: &str) -> Option<(u32, usize)> {
        let key = normalize(identifier);
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| (entry.number, entry.ref_blocks.len()))
    }

    /// 编号对应的脚注定义所在顶层块索引。
    pub(crate) fn def_block(&self, number: u32) -> Option<usize> {
        self.entry(number).and_then(|entry| entry.def_block)
    }

    /// 编号对应的全部引用所在顶层块索引（按出现顺序）。
    #[cfg(test)]
    pub(crate) fn ref_blocks(&self, number: u32) -> &[usize] {
        self.entry(number)
            .map_or(&[], |entry| entry.ref_blocks.as_slice())
    }

    /// 编号对应的第 `index` 次引用所在顶层块索引（`index` 从 0 起）。
    pub(crate) fn ref_block(&self, number: u32, index: usize) -> Option<usize> {
        self.entry(number)
            .and_then(|entry| entry.ref_blocks.get(index).copied())
    }

    fn entry(&self, number: u32) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.number == number)
    }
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
        if let Some(entry) = index.entries.iter_mut().find(|entry| entry.key == key) {
            entry.ref_blocks.push(block_index);
        } else {
            let number = index.entries.len() as u32 + 1;
            index.entries.push(Entry {
                key,
                number,
                def_block: None,
                ref_blocks: vec![block_index],
            });
        }
    }
    for child in node.children() {
        collect_refs(child, block_index, index);
    }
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
        assert_eq!(index.definition_info("a"), Some((2, 1)));
        assert_eq!(index.definition_info("unused"), Some((3, 0)));
        assert_eq!(superscript(12), "¹²");
        // 引用在块 0（b 在块内引用两次）；定义块按文档顺序：a=1, unused=2, b=3。
        assert_eq!(index.ref_blocks(1), &[0, 0]);
        assert_eq!(index.ref_block(1, 0), Some(0));
        assert_eq!(index.ref_block(1, 1), Some(0));
        assert_eq!(index.def_block(2), Some(1));
        assert_eq!(index.def_block(1), Some(3));
    }

    #[test]
    fn repeated_references_record_every_block_in_order() {
        let doc =
            Document::parse("一[^n]\n\n二\n\n三[^n]\n\n四[^n]\n\n[^n]: 定义\n").expect("parses");
        let index = FootnoteIndex::build(&doc);
        assert_eq!(index.number("n"), Some(1));
        assert_eq!(index.definition_info("n"), Some((1, 3)));
        assert_eq!(index.ref_blocks(1), &[0, 2, 3]);
        assert_eq!(index.ref_block(1, 0), Some(0));
        assert_eq!(index.ref_block(1, 1), Some(2));
        assert_eq!(index.ref_block(1, 2), Some(3));
        assert_eq!(index.ref_block(1, 3), None);
    }

    #[test]
    fn documents_without_footnotes_build_empty_index() {
        let doc = Document::parse("普通正文").expect("parses");
        assert!(FootnoteIndex::build(&doc).entries.is_empty());
    }
}
