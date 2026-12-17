//! 宫格卡片矢量缩略图专用模块（Phase-7 / ADR-0009）。
//!
//! 边界：缩略专用的一切都在本模块——缩放比例（[`scale`]）、状态/缓存/独立会话
//! （[`state`]）、首屏裁剪与静态呈现（[`render`]）、占位卡。正文排版渲染能力
//! （`preview::md_view` 等）只作为被调用的渲染器，不持有缩略状态、不做缩略缓存，
//! 仅接收本模块传入的 `ReadingStyle`（缩放后的 `Typography` + 只读静态模式）。
//!
//! 缓存挂 `App.gallery_thumbs`（与转场快照共享同一 `Rc<RefCell<ThumbStore>>`）：
//! 按需后台预取 + 空闲 TTL / 字节与条数上限主动释放（Q-145）。

pub(crate) mod prefetch;
pub(crate) mod render;
pub(crate) mod scale;
pub(crate) mod state;

pub(crate) use scale::ThumbParams;
pub(crate) use state::{ThumbStore, render_placeholder};

/// 跨页面常驻、与转场快照共享的缩略状态句柄。
pub(crate) type SharedThumbStore = std::rc::Rc<std::cell::RefCell<ThumbStore>>;

/// 卡片缩略层：渲染状态 + 本帧参数（`card_view` 接收，快照/无缩略场景传 None）。
pub(crate) struct ThumbLayer<'a> {
    pub(crate) state: &'a mut ThumbStore,
    pub(crate) params: &'a ThumbParams,
}
