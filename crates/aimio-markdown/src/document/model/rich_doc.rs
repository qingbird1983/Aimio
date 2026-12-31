//! `RichDoc` 查询与导航方法（自 `model.rs` 外移控体量）。

use super::*;

impl RichDoc {
    pub(crate) fn new(blocks: Vec<Block>, source: String) -> Self {
        fn max_id(blocks: &[Block]) -> BlockId {
            let mut max = 0;
            for block in blocks {
                max = max.max(block.id).max(max_id(&block.children));
            }
            max
        }
        let max_id = max_id(&blocks);
        Self {
            blocks,
            eol: Eol::detect(&source),
            source,
            next_id: max_id + 1,
            source_map: super::super::source_map::SourceMap::default(),
        }
    }

    /// 解析期生成的叶子文本 ↔ 源码映射（Phase-29 M1）。
    pub fn source_map(&self) -> &super::super::source_map::SourceMap {
        &self.source_map
    }

    pub(crate) fn set_source_map(&mut self, map: super::super::source_map::SourceMap) {
        self.source_map = map;
    }

    pub(crate) fn alloc_id(&mut self) -> BlockId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// 分配新 id 构造一个块（嵌套子块 id 仍由调用方分配）。
    pub fn new_block(&mut self, kind: BlockKind, text: RichText, children: Vec<Block>) -> Block {
        let id = self.alloc_id();
        let mut block = Block::new(kind, text, children);
        block.id = id;
        block
    }

    /// 整篇文档的语义哈希（不含 source/id/range；空段落无投影表示，不参与哈希）。
    pub fn semantic_hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        let blocks: Vec<&Block> = self
            .blocks
            .iter()
            .filter(|block| !block.is_blank_paragraph())
            .collect();
        blocks.len().hash(&mut hasher);
        for block in blocks {
            hash_block(block, &mut hasher);
        }
        hasher.finish()
    }

    /// 顶层块下标。
    pub fn top_index(&self, id: BlockId) -> Option<usize> {
        self.blocks.iter().position(|block| block.id == id)
    }

    /// 按 BlockId 查找顶层或嵌套块。
    pub fn find_block(&self, id: BlockId) -> Option<&Block> {
        fn search(blocks: &[Block], id: BlockId) -> Option<&Block> {
            for block in blocks {
                if block.id == id {
                    return Some(block);
                }
                if let Some(found) = search(&block.children, id) {
                    return Some(found);
                }
            }
            None
        }
        search(&self.blocks, id)
    }

    /// 按 BlockId 可变查找顶层或嵌套块。
    pub fn find_block_mut(&mut self, id: BlockId) -> Option<&mut Block> {
        fn search(blocks: &mut [Block], id: BlockId) -> Option<&mut Block> {
            for block in blocks {
                if block.id == id {
                    return Some(block);
                }
                if let Some(found) = search(&mut block.children, id) {
                    return Some(found);
                }
            }
            None
        }
        search(&mut self.blocks, id)
    }

    /// 解析位置的文本引用（仅可编辑叶位置）。
    pub fn text_at(&self, pos: &DocPos) -> Option<&RichText> {
        let top = self.find_block(pos.block)?;
        resolve_text_in_block(top, &pos.path)
    }

    /// 解析位置的可变文本引用（仅可编辑叶位置）。
    pub fn text_at_mut(&mut self, pos: &DocPos) -> Option<&mut RichText> {
        let top = self.find_block_mut(pos.block)?;
        resolve_text_in_block_mut(top, &pos.path)
    }

    /// 文档首个可编辑位置（空文档返回占位 `DocPos::start()`）。
    pub fn start_pos(&self) -> DocPos {
        for block in &self.blocks {
            let mut indices = Vec::new();
            if let Some(pos) = first_pos_in_block(block, block.id, &mut indices) {
                return pos;
            }
        }
        DocPos::start()
    }

    /// 文档末尾可编辑位置（空文档返回占位 `DocPos::start()`）。
    pub fn end_pos(&self) -> DocPos {
        for block in self.blocks.iter().rev() {
            let mut indices = Vec::new();
            if let Some(pos) = last_pos_in_block(block, block.id, &mut indices) {
                return pos;
            }
        }
        DocPos::start()
    }

    /// 按文档序比较两个位置（位置应已校验；无效位置给出确定性结果）。
    pub fn cmp_pos(&self, a: &DocPos, b: &DocPos) -> Ordering {
        if a.block == b.block {
            return path_cmp(&a.path, &b.path).then_with(|| a.offset.cmp(&b.offset));
        }
        let ai = self.top_index(a.block);
        let bi = self.top_index(b.block);
        match (ai, bi) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => a.block.cmp(&b.block),
        }
    }

    /// 选区按文档序归一化：`(start, end)`。
    pub fn ordered_selection(&self, selection: &DocSelection) -> (DocPos, DocPos) {
        if self.cmp_pos(&selection.anchor, &selection.caret) == Ordering::Greater {
            (selection.caret.clone(), selection.anchor.clone())
        } else {
            (selection.anchor.clone(), selection.caret.clone())
        }
    }

    /// 文档内全部可编辑叶位置的起止列表（按文档序；用于选区收拢/导航）。
    pub fn editable_leaves(&self) -> Vec<(DocPos, DocPos)> {
        let mut out = Vec::new();
        for block in &self.blocks {
            let mut indices = Vec::new();
            collect_leaves(block, block.id, &mut indices, &mut out);
        }
        out
    }
}
