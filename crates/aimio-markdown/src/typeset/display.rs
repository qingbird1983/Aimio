//! 共享显示状态（Phase-29 M1 骨架）：决定源码展开与固定标记显隐的布局输入。
//!
//! 与 `editing` 视图瞬态分离：`SourceDisplay` 是文档会话级 UI 状态（不写入配置/撤销，
//! 切文档清空），`MarkerTransient` 只影响当前视图的标记 reveal。

use std::ops::Range;

use crate::document::BlockId;

/// 同一文档在预览/编辑/分栏之间共享的显示状态。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SourceDisplay {
    /// 当前展开源码的顶层块（编辑页同一时刻至多一个，`None` 即全部折叠）。
    pub expanded: Option<BlockId>,
    /// 手动固定显示语法标记的源码字节区间。
    pub marker_pins: Vec<Range<usize>>,
}

impl SourceDisplay {
    pub fn is_expanded(&self, block: BlockId) -> bool {
        self.expanded == Some(block)
    }

    /// 展开指定块（单开：自动替换此前展开的块）。
    pub fn expand(&mut self, block: BlockId) {
        self.expanded = Some(block);
    }

    /// 双击切换：同一块收起，其它块替换展开。
    pub fn toggle_expanded(&mut self, block: BlockId) {
        if self.expanded == Some(block) {
            self.expanded = None;
        } else {
            self.expanded = Some(block);
        }
    }

    pub fn collapse(&mut self) {
        self.expanded = None;
    }

    /// 文档切换/清空会话显示状态。
    pub fn clear(&mut self) {
        self.expanded = None;
        self.marker_pins.clear();
    }

    /// 块被删除/合并后丢弃指向不存在块的展开状态。
    pub fn retain_blocks(&mut self, exists: impl Fn(BlockId) -> bool) {
        if self.expanded.is_some_and(|block| !exists(block)) {
            self.expanded = None;
        }
    }

    /// 编辑替换 `edited` 区间为 `replacement_len` 字节后平移/丢弃标记固定区间。
    pub fn shift_edits(&mut self, edited: Range<usize>, replacement_len: usize) {
        let replaced = edited.end.saturating_sub(edited.start);
        let delta = replacement_len as isize - replaced as isize;
        let shift = |value: usize| {
            if delta >= 0 {
                value.saturating_add(delta as usize)
            } else {
                value.saturating_sub(delta.unsigned_abs())
            }
        };
        let pins = std::mem::take(&mut self.marker_pins);
        self.marker_pins = pins
            .into_iter()
            .filter_map(|mut pin| {
                if pin.end <= edited.start {
                    Some(pin)
                } else if pin.start >= edited.end {
                    pin.start = shift(pin.start);
                    pin.end = shift(pin.end);
                    Some(pin)
                } else {
                    // 与编辑区间相交的标记区间失效，直接丢弃。
                    None
                }
            })
            .collect();
    }
}

/// 视图瞬态：光标接触 reveal 等只在当前视图生效的标记显示区间。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct MarkerTransient {
    pub reveal_ranges: Vec<Range<usize>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_is_single_open_and_toggles() {
        let mut display = SourceDisplay::default();
        assert!(!display.is_expanded(1));
        display.expand(1);
        assert!(display.is_expanded(1));
        display.expand(2);
        assert_eq!(display.expanded, Some(2));
        display.toggle_expanded(2);
        assert_eq!(display.expanded, None);
        display.toggle_expanded(3);
        assert_eq!(display.expanded, Some(3));
        display.retain_blocks(|block| block != 3);
        assert_eq!(display.expanded, None);
    }

    #[test]
    fn marker_pins_shift_or_drop_on_edits_and_clear() {
        let mut display = SourceDisplay {
            expanded: Some(1),
            marker_pins: vec![0..2, 5..8, 10..12],
        };
        display.shift_edits(4..6, 4);
        assert_eq!(display.marker_pins, vec![0..2, 12..14]);
        display.shift_edits(5..5, 2);
        assert_eq!(display.marker_pins, vec![0..2, 14..16]);
        display.shift_edits(0..1, 0);
        assert_eq!(display.marker_pins, vec![13..15]);
        display.clear();
        assert_eq!((display.expanded, display.marker_pins.len()), (None, 0));
    }
}
