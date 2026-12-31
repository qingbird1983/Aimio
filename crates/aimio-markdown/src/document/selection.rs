//! 规范选区/光标坐标（Phase-29 M1/D2）：源字节偏移 `SourceSelection` 与 `DocSelection` 互转。
//!
//! 会话与页面共享的唯一选区表示是 `SourceSelection`（整篇源码字节，UTF-8 字符边界）；
//! `DocPos`/`DocSelection` 只作为模型与单次命中/绘制的局部坐标。

use std::ops::Range;

use crate::document::model::{DocSelection, RichDoc};
use crate::document::source_map::SourceMap;

/// 整篇源码字节选区/光标（anchor/caret 保留方向；相等即折叠光标）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SourceSelection {
    pub anchor: usize,
    pub caret: usize,
}

impl SourceSelection {
    pub fn caret(byte: usize) -> Self {
        Self {
            anchor: byte,
            caret: byte,
        }
    }

    pub fn new(anchor: usize, caret: usize) -> Self {
        Self { anchor, caret }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.caret
    }

    /// 无序覆盖范围（含折叠空范围）。
    pub fn range(&self) -> Range<usize> {
        let (start, end) = if self.anchor <= self.caret {
            (self.anchor, self.caret)
        } else {
            (self.caret, self.anchor)
        };
        start..end
    }

    /// 钳制到文本长度并吸附到 UTF-8 字符边界（向字符起点）。
    pub fn snapped(self, text: &str) -> Self {
        fn snap(text: &str, mut byte: usize) -> usize {
            byte = byte.min(text.len());
            while byte > 0 && !text.is_char_boundary(byte) {
                byte -= 1;
            }
            byte
        }
        Self {
            anchor: snap(text, self.anchor),
            caret: snap(text, self.caret),
        }
    }
}

impl SourceMap {
    /// 模型选区 → 源字节选区（经 `SourceMap` 映射）。
    pub fn doc_selection_to_source(
        &self,
        doc: &RichDoc,
        selection: &DocSelection,
    ) -> SourceSelection {
        SourceSelection {
            anchor: self.to_source(doc, &selection.anchor),
            caret: self.to_source(doc, &selection.caret),
        }
    }

    /// 源字节选区 → 模型选区（吸附规则见设计稿 §映射吸附规则）。
    pub fn source_selection_to_doc(
        &self,
        doc: &RichDoc,
        selection: SourceSelection,
    ) -> DocSelection {
        DocSelection {
            anchor: self.from_source(doc, selection.anchor),
            caret: self.from_source(doc, selection.caret),
        }
    }
}

impl RichDoc {
    pub fn source_selection(&self, selection: &DocSelection) -> SourceSelection {
        self.source_map().doc_selection_to_source(self, selection)
    }

    pub fn doc_selection(&self, selection: SourceSelection) -> DocSelection {
        self.source_map().source_selection_to_doc(self, selection)
    }
}
