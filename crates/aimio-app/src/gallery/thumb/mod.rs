//! 宫格卡片缩略图统一部门（Q-244；Phase-7 / ADR-0009 / Q-158 演进）。
//!
//! 所有卡片缩略内容（文档/文件夹前纸、PNG/JPEG/WebP/SVG/GIF）都经本模块压成**固定低清位图**
//! （文档 256×288、图片宽 256、GIF 首帧）并进统一缓存（预算/ LRU/ 生命周期）；卡片渲染只贴位图
//! （+ 骨架/占位）。窗口/侧栏缩放只缩放位图，不重解码/不重排版。
//!
//! 边界：缩略专用的一切都在本模块——固定低清档（[`scale`]）、统一缓存与状态机（[`state`]）、
//! 文档前缀解析（[`parse`]）、离屏栅格化（[`raster`] + [`base_render`]）、后台预取
//! （[`prefetch`]）、固定骨架占位（[`skeleton`]）。

pub(crate) mod base_render;
mod draw;
mod image;
pub(crate) mod parse;
pub(crate) mod prefetch;
pub(crate) mod raster;
pub(crate) mod scale;
pub(crate) mod skeleton;
pub(crate) mod state;

pub(crate) use draw::{render_placeholder, render_placeholder_kind};
pub(crate) use scale::{FontsKey, ThumbParams};
pub(crate) use state::ThumbStore;

/// 跨页面常驻、与转场快照共享的缩略状态句柄。
pub(crate) type SharedThumbStore = std::rc::Rc<std::cell::RefCell<ThumbStore>>;

/// 卡片缩略层：渲染状态 + 本帧参数（`card_view` 接收，快照/无缩略场景传 None）。
pub(crate) struct ThumbLayer<'a> {
    pub(crate) state: &'a mut ThumbStore,
    pub(crate) params: &'a ThumbParams,
    /// 帧时钟（真实页 `ui.elapsed`；快照沿用主画面时钟）。
    pub(crate) now: std::time::Duration,
    /// 是否播放就绪淡入（`reduce_motion` 时直接显示）。
    pub(crate) animate: bool,
    /// 转场播放期间延迟缩略内容（只画骨架）：避免动画每帧重绘缩略图掉帧。
    pub(crate) defer: bool,
    /// 是否允许渲染时触发文档离屏栅格化（转场快照只贴已有位图/骨架，不触发）。
    pub(crate) allow_raster: bool,
    /// 共享远程图片会话（与阅读页/编辑页同一份 `App.remote_images`）：缩略首页远程徽标
    /// 读磁盘缓存/后台下载后注入本缩略栅格化；转场快照不传。
    pub(crate) remote: Option<&'a mut crate::md_base::remote::RemoteImages>,
}
