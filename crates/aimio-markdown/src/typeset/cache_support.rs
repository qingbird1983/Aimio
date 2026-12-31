//! 块缓存条目的内存量级估计（审计 43·38：条数上限之外的字节高水位兜底）。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

use super::display::{MarkerTransient, SourceDisplay};
use super::layout::BlockEnv;
use super::style::RenderStyle;
use crate::ports::{Localizer, RasterCodec, TextEngine};
use crate::scene::Align;
use crate::typeset::types::{
    BlockChrome, DisplayOptions, LaidBlock, LaidLine, LeafBox, MediaSlot, ScrollRegion, Span,
};

/// 一次排版的输入（样式/端口/宽度/环境/共享显示状态）；界面交互瞬态与视口另行传入。
pub struct LayoutEnv<'a> {
    pub style: &'a RenderStyle,
    pub text: &'a dyn TextEngine,
    /// 位图字节解码端口（PNG/JPEG/WebP → 核心 RGBA）；公式/图表/图片缓存由 `LayoutCache` 持有。
    pub codec: &'a dyn RasterCodec,
    pub localizer: &'a dyn Localizer,
    pub width: f32,
    pub options: DisplayOptions,
    /// 文档会话级共享显示状态（展开源码块、固定标记显隐）。
    pub display: &'a SourceDisplay,
    /// 当前视图瞬态（光标接触 reveal）；不写入会话持久状态。
    pub transient: &'a MarkerTransient,
    pub base_path: Option<&'a Path>,
    pub scale_factor: f32,
}

pub(super) fn align_code(align: Align) -> u8 {
    match align {
        Align::Left => 0,
        Align::Center => 1,
        Align::Right => 2,
    }
}

pub(super) fn view_hash(display: &SourceDisplay, transient: &MarkerTransient) -> u64 {
    let mut hasher = DefaultHasher::new();
    // 展开态按块进入块缓存键（只让展开/收起的块失效），这里只哈希跨块的显示状态。
    display.marker_pins.hash(&mut hasher);
    transient.hash(&mut hasher);
    hasher.finish()
}

pub(super) fn env_hash(env: BlockEnv) -> u64 {
    let mut hasher = DefaultHasher::new();
    env.quote_depth.hash(&mut hasher);
    env.list_depth.hash(&mut hasher);
    env.task_done.hash(&mut hasher);
    env.first_doc.hash(&mut hasher);
    align_code(env.align).hash(&mut hasher);
    hasher.finish()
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
