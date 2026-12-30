//! Markdown 阅读与预览支撑：阅读主题/排版/字体、高亮与 lightbox
//! （统一基座 `md_base/` 的共享适配层）。公式/图表/图片引擎与缓存已下沉后端 `media`。

pub(crate) mod document_theme;
pub(crate) mod fonts;
pub(crate) mod highlight;
pub(crate) mod image_actions;
pub(crate) mod lightbox;
pub(crate) mod media_chrome;
pub(crate) mod typography;
