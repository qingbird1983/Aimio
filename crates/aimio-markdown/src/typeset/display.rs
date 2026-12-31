//! 共享显示状态（Phase-29 M1 骨架）：决定源码展开与固定标记显隐的布局输入。
//!
//! 与 `editing` 视图瞬态分离：`SourceDisplay` 是文档会话级 UI 状态（不写入配置/撤销，
//! 切文档清空），`MarkerTransient` 只影响当前视图的标记 reveal。

use std::ops::Range;

use super::style::RenderStyle;
use crate::document::BlockId;

/// 源码标记显隐：显示参数，不是编辑资格（整页所有块始终可编辑）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkVisibility {
    /// 默认：外观=渲染结果（标记不占排版位置）；仅 `SourceDisplay.marker_pins` 固定区间显示。
    #[default]
    Hidden,
    /// 显式全显：标记以次要色排入（核心测试/特殊场景；编辑设置走 `Smart`）。
    Shown,
    /// 智能识别：默认按渲染外观，仅 `MarkerTransient.reveal_ranges`（及手动 pin）覆盖的元素显示标记。
    Smart,
}

/// 模式相关的显示参数（加入排版缓存键）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DisplayOptions {
    pub mark_visibility: MarkVisibility,
    /// 编辑覆盖层激活：复杂块沿用现有编辑显示态（源码框+预览等）。
    pub editing: bool,
    /// 缩略首屏行数预算（审计 16·8）：代码块/表格行上限；正文为 `None`。
    pub max_code_lines: Option<usize>,
    pub max_table_rows: Option<usize>,
}

/// 排版条件键：任一项变化都需按块/整篇重排。
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayKey {
    pub width: f32,
    pub dark: bool,
    pub body_size_bits: u32,
    pub line_height_bits: u32,
    /// 段落（块）间距（Phase-27）：影响块间 `before/after` 距离与整篇 tops。
    pub paragraph_gap_bits: u32,
    pub still: bool,
    pub strike: bool,
    pub options: DisplayOptions,
    pub display: SourceDisplay,
    pub transient: MarkerTransient,
}

impl DisplayKey {
    pub fn new(
        width: f32,
        style: &RenderStyle,
        options: DisplayOptions,
        display: SourceDisplay,
        transient: MarkerTransient,
    ) -> Self {
        Self {
            width,
            dark: style.colors.is_dark,
            body_size_bits: style.typo.body.size.to_bits(),
            line_height_bits: style.typo.body.line_height.to_bits(),
            paragraph_gap_bits: style.typo.block_gap.to_bits(),
            still: style.still,
            strike: style.strike,
            options,
            display,
            transient,
        }
    }
}

/// 同一文档在预览/编辑/分栏之间共享的显示状态。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SourceDisplay {
    /// 当前展开源码的顶层块（编辑页同一时刻至多一个，`None` 即全部折叠）。
    pub expanded: Option<BlockId>,
    /// 手动固定显示语法标记的源码字节区间。
    pub marker_pins: Vec<Range<usize>>,
}

impl SourceDisplay {
    pub const EMPTY: Self = Self {
        expanded: None,
        marker_pins: Vec::new(),
    };

    /// 便于 `LayoutEnv` 借用默认空状态的静态引用。
    pub fn empty() -> &'static Self {
        static EMPTY: SourceDisplay = SourceDisplay {
            expanded: None,
            marker_pins: Vec::new(),
        };
        &EMPTY
    }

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

    /// 候选源区间是否已有手动固定（相交/端点相接）。
    pub fn has_pin_for(&self, ranges: &[Range<usize>]) -> bool {
        self.marker_pins.iter().any(|pin| {
            !pin.is_empty()
                && ranges.iter().any(|range| {
                    !range.is_empty() && pin.start <= range.end && range.start <= pin.end
                })
        })
    }

    /// 手动固定标记：追加源区间（去重，空区间忽略）。
    pub fn pin_reveal_ranges(&mut self, ranges: &[Range<usize>]) {
        for range in ranges {
            if !range.is_empty() && !self.marker_pins.contains(range) {
                self.marker_pins.push(range.clone());
            }
        }
    }

    /// 取消手动固定：移除与给定区间相交/端点相接的固定区间。
    pub fn unpin_reveal_ranges(&mut self, ranges: &[Range<usize>]) {
        self.marker_pins.retain(|pin| {
            pin.is_empty()
                || !ranges.iter().any(|range| {
                    !range.is_empty() && pin.start <= range.end && range.start <= pin.end
                })
        });
    }
}

/// 视图瞬态：光标接触 reveal 等只在当前视图生效的标记显示区间。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct MarkerTransient {
    pub reveal_ranges: Vec<Range<usize>>,
}

impl MarkerTransient {
    pub const EMPTY: Self = Self {
        reveal_ranges: Vec::new(),
    };

    pub fn empty() -> &'static Self {
        static EMPTY: MarkerTransient = MarkerTransient {
            reveal_ranges: Vec::new(),
        };
        &EMPTY
    }
}

/// 元素源区间是否被手动固定或瞬态 reveal 覆盖（端点相接也算；空区间不显示）。
pub(super) fn marker_range_visible(
    pins: &[Range<usize>],
    reveal: &[Range<usize>],
    range: &Range<usize>,
) -> bool {
    if range.is_empty() {
        return false;
    }
    let hit = |visible: &Range<usize>| {
        !visible.is_empty() && visible.start <= range.end && range.start <= visible.end
    };
    pins.iter().any(hit) || reveal.iter().any(hit)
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
    fn marker_pins_toggle_and_match_by_overlap() {
        let mut display = SourceDisplay::default();
        let bold = 6..10;
        let heading = 0..2;
        let overlap = 6..7;
        let other = 3..5;
        assert!(!display.has_pin_for(std::slice::from_ref(&bold)));
        display.pin_reveal_ranges(&[bold.clone(), heading.clone()]);
        display.pin_reveal_ranges(std::slice::from_ref(&bold));
        assert_eq!(display.marker_pins, vec![bold.clone(), heading.clone()]);
        assert!(display.has_pin_for(std::slice::from_ref(&bold)));
        assert!(display.has_pin_for(std::slice::from_ref(&overlap)));
        assert!(!display.has_pin_for(std::slice::from_ref(&other)));
        display.unpin_reveal_ranges(std::slice::from_ref(&overlap));
        assert_eq!(display.marker_pins, vec![heading]);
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
