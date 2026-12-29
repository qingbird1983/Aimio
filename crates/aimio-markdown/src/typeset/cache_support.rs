//! 块缓存条目的内存量级估计（审计 43·38：条数上限之外的字节高水位兜底）。

use std::path::Path;

use super::style::RenderStyle;
use crate::ports::{Localizer, RasterCodec, TextEngine};
use crate::typeset::types::{
    BlockChrome, DisplayOptions, LaidBlock, LaidLine, LeafBox, MediaSlot, ScrollRegion, Span,
};

/// 一次排版的输入（样式/端口/宽度/环境）；覆盖层交互状态与视口另行传入。
pub struct LayoutEnv<'a> {
    pub style: &'a RenderStyle,
    pub text: &'a dyn TextEngine,
    /// 位图字节解码端口（PNG/JPEG/WebP → 核心 RGBA）；公式/图表/图片缓存由 `LayoutCache` 持有。
    pub codec: &'a dyn RasterCodec,
    pub localizer: &'a dyn Localizer,
    pub width: f32,
    pub options: DisplayOptions,
    pub base_path: Option<&'a Path>,
    pub scale_factor: f32,
}

/// 单块缓存条目的近似内存占用（字节）：文本 + 行/span/绘制项/叶框等列表的
/// 线性估计（审计 43·38）。不求精确，只求给「超大块」一个可比较的量级。
pub(super) fn cached_block_bytes(block: &LaidBlock) -> usize {
    block.text.len()
        + block.items.len() * std::mem::size_of_val(&block.items)
        + block.spans.len() * std::mem::size_of::<Span>()
        + block.lines.len() * std::mem::size_of::<LaidLine>()
        + block.leaves.len() * std::mem::size_of::<LeafBox>()
        + block.media.len() * std::mem::size_of::<MediaSlot>()
        + block.chrome.len() * std::mem::size_of::<BlockChrome>()
        + block
            .anchors
            .iter()
            .map(|(text, _)| text.len() + 8)
            .sum::<usize>()
        + block.scrolls.len() * std::mem::size_of::<ScrollRegion>()
        + block.media_requests.len() * std::mem::size_of::<crate::semantic::MediaRequest>()
}
