//! 宫格卡片矢量缩略图专用模块（Phase-7 / ADR-0009 / Q-158）。
//!
//! 边界：缩略专用的一切都在本模块——缩放比例（[`scale`]）、状态/缓存/独立会话
//! （[`state`]）、固定骨架占位（[`skeleton`]）、当前目录按需加载（[`prefetch`]）、
//! 静态呈现（`base_render`）、占位卡。正文排版渲染能力（基座 `LayoutCache`/`Scene` +
//! `PaintBackend`）只作为被调用的渲染器，不持有缩略状态、不做缩略缓存，仅接收本模块传入的
//! `ReadingStyle`。
//!
//! Q-158 起缓存挂 `App.gallery_thumbs`（与转场快照共享同一 `Rc<RefCell<ThumbStore>>`），
//! 只保存当前激活宫格目录视图所需文档；切目录/离开宫格即原地清空全部缓存并取消在途任务；
//! 未就绪先画固定骨架，后台解析完成后按帧时钟淡入替换。

pub(crate) mod base_render;
pub(crate) mod image;
pub(crate) mod prefetch;
pub(crate) mod scale;
pub(crate) mod skeleton;
pub(crate) mod state;

pub(crate) use scale::ThumbParams;
pub(crate) use state::{ThumbStore, render_placeholder, render_placeholder_kind};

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
    /// 转场播放期间延迟缩略内容（只画骨架）：避免动画每帧重绘整页矢量缩略图掉帧。
    pub(crate) defer: bool,
    /// 共享远程图片会话（与阅读页/编辑页同一份 `App.remote_images`）：缩略首页远程徽标
    /// 读磁盘缓存/后台下载后注入本缩略文档缓存；转场快照不传（不发起远程加载）。
    pub(crate) remote: Option<&'a mut crate::md_base::remote::RemoteImages>,
}
