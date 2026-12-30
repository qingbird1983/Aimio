//! 文档内可放大图片图集（Q-245）：打开查看器时按文档顺序列出图片，供「上一张/下一张」与
//! 顶部信息使用。与排版同源（`normalize_layout`），覆盖块图、行内图、引用图、HTML 图、
//! 表格单元格图与包裹链接；只读语义层，零 UI/零 IO。

use std::path::{Path, PathBuf};

use crate::document::RichDoc;
use crate::document::meta::DocMeta;

use super::image::{ImageNode, ImageOrigin};
use super::{InlineNode, LayoutBlock, LayoutFamily, LinkTarget, normalize_layout};

/// 图集里的一张图片（文档顺序）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageGalleryItem {
    /// 原始 URL（相对/绝对路径、data URL 或 http(s)）。
    pub url: String,
    /// 原始 alt（可为空；不取无障碍回退名）。
    pub alt: String,
    pub title: Option<String>,
    /// 包裹图片的链接（`[![alt](src)](url)` / HTML `<a><img></a>`）。
    pub link: Option<String>,
    /// 本地源文件路径（相对 `base` 解析；远程/data URL 为 `None`）。
    pub source: Option<PathBuf>,
}

/// 收集整篇文档的可放大图片（按文档顺序；跳过未解析/空源占位）。
/// `dark` 与排版一致决定 `<picture>` 明暗源选择。
pub fn image_gallery(
    doc: &RichDoc,
    meta: &DocMeta,
    base: Option<&Path>,
    dark: bool,
) -> Vec<ImageGalleryItem> {
    let groups = normalize_layout(doc, meta, dark);
    let mut out = Vec::new();
    for group in &groups {
        for block in &group.blocks {
            collect_block(block, base, &mut out);
        }
    }
    out
}

/// 定位当前图片在图集中的序号：先 `url + alt` 精确匹配，再退回同 `url` 首个。
pub fn gallery_index(items: &[ImageGalleryItem], url: &str, alt: &str) -> Option<usize> {
    let url = url.trim();
    items
        .iter()
        .position(|item| item.url.trim() == url && item.alt == alt)
        .or_else(|| items.iter().position(|item| item.url.trim() == url))
}

fn collect_block(block: &LayoutBlock, base: Option<&Path>, out: &mut Vec<ImageGalleryItem>) {
    match &block.family {
        LayoutFamily::ImageBlock(image) => push_image(image, None, base, out),
        LayoutFamily::Table(table) => {
            for row in &table.rows {
                for cell in &row.cells {
                    for inline in &cell.inlines {
                        collect_inline(&inline.node, None, base, out);
                    }
                }
            }
        }
        _ => {}
    }
    for inline in &block.inlines {
        collect_inline(&inline.node, None, base, out);
    }
    for child in &block.children {
        collect_block(child, base, out);
    }
}

fn collect_inline(
    node: &InlineNode,
    outer_link: Option<&str>,
    base: Option<&Path>,
    out: &mut Vec<ImageGalleryItem>,
) {
    match node {
        InlineNode::Image(image) => push_image(image, outer_link, base, out),
        InlineNode::Link {
            target, children, ..
        } => {
            let link = match target {
                LinkTarget::Url { url, .. } if !url.trim().is_empty() => {
                    Some(url.trim()).or(outer_link)
                }
                _ => outer_link,
            };
            for child in children {
                collect_inline(child, link, base, out);
            }
        }
        InlineNode::Kbd { children }
        | InlineNode::Sub { children }
        | InlineNode::Sup { children } => {
            for child in children {
                collect_inline(child, outer_link, base, out);
            }
        }
        _ => {}
    }
}

fn push_image(
    image: &ImageNode,
    outer_link: Option<&str>,
    base: Option<&Path>,
    out: &mut Vec<ImageGalleryItem>,
) {
    let url = image.source.trim();
    if url.is_empty()
        || matches!(image.origin, ImageOrigin::Unresolved)
        || matches!(
            image.state,
            super::MediaState::Missing | super::MediaState::UnresolvedRef
        )
    {
        return;
    }
    let own_link = match &image.link {
        Some(LinkTarget::Url { url, .. }) if !url.trim().is_empty() => Some(url.trim()),
        _ => None,
    };
    let link = outer_link.or(own_link).map(str::to_owned);
    let source = match image.origin {
        ImageOrigin::Remote | ImageOrigin::DataUrl | ImageOrigin::Unresolved => None,
        ImageOrigin::LocalRelative | ImageOrigin::LocalAbsolute => base.map(|base| {
            let path = PathBuf::from(url);
            if path.is_absolute() {
                path
            } else {
                base.join(path)
            }
        }),
    };
    out.push(ImageGalleryItem {
        url: url.to_owned(),
        alt: image.alt.clone(),
        title: image.title.clone(),
        link,
        source,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::import;

    #[test]
    fn gallery_lists_markdown_reference_html_and_table_images_in_order() {
        let md = "![A](assets/a.png \"标题\")\n\n段落 ![B](b.png) 与 [![C](https://x/c.png)](https://e.com)\n\n\
                  <div><img src=\"html.png\" alt=\"HTML图\"></div>\n\n\
                  | 列 |\n|---|\n| ![T](t.png) |\n\n\
                  ![缺][nope]\n";
        let doc = import(md).unwrap();
        let meta = crate::document::meta::doc_meta(&doc);
        let base = Path::new("/docs/note");
        let items = image_gallery(&doc, &meta, Some(base), false);
        let urls: Vec<&str> = items.iter().map(|item| item.url.as_str()).collect();
        assert_eq!(
            urls,
            vec![
                "assets/a.png",
                "b.png",
                "https://x/c.png",
                "html.png",
                "t.png"
            ]
        );
        assert_eq!(items[0].alt, "A");
        assert_eq!(items[0].title.as_deref(), Some("标题"));
        assert_eq!(
            items[0].source.as_deref(),
            Some(Path::new("/docs/note/assets/a.png"))
        );
        assert_eq!(items[2].link.as_deref(), Some("https://e.com"));
        assert_eq!(items[2].source, None);
        assert_eq!(items[3].alt, "HTML图");
        assert_eq!(gallery_index(&items, "b.png", "B"), Some(1));
        assert_eq!(gallery_index(&items, "b.png", "别的alt"), Some(1));
        assert_eq!(gallery_index(&items, "nope.png", ""), None);
    }

    #[test]
    fn image_markdown_escapes_alt_url_and_title() {
        assert_eq!(
            crate::document::image_markdown("图 [1]", "a b.png", Some("t\"x")),
            "![图 \\[1\\]](<a b.png> \"t\\\"x\")"
        );
        assert_eq!(
            crate::document::image_markdown("A", "a.png", None),
            "![A](a.png)"
        );
    }
}
