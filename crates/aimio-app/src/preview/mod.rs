//! Markdown 阅读与预览支撑：阅读主题/排版/字体、图片解码与远程加载、公式/图表布局缓存、
//! 脚注索引、高亮与 lightbox（统一基座 `md_base/` 的共享适配层）。

pub(crate) mod body_width;
pub(crate) mod diagram_theme;
pub(crate) mod document_theme;
pub(crate) mod fonts;
pub(crate) mod footnote;
pub(crate) mod highlight;
pub(crate) mod lightbox;
pub(crate) mod math;
pub(crate) mod md_image;
pub(crate) mod mermaid;
pub(crate) mod typography;
