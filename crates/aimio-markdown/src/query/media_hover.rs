//! 媒体块悬停命中（Phase-22）：块内媒体项序号、徽标逐项命中与链接按钮命中归属。

use crate::document::{BlockId, BlockKind, DocPos, RichDoc};
use crate::scene::{Point, Rect};
use crate::typeset::LaidDoc;
use crate::typeset::types::Item;

fn overlap_area(a: Rect, b: Rect) -> f32 {
    let w = (a.right().min(b.right()) - a.x.max(b.x)).max(0.0);
    let h = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
    w * h.max(0.0)
}

/// 媒体块悬停命中：返回 `(块 id, 块内媒体序号)`。
/// 块级公式 / 图表 / 图片（及单图段落）按整块行命中；段落内多个徽标按单个徽标 rect 命中。
pub fn media_hover_at(
    doc: &LaidDoc,
    rich: &RichDoc,
    point: Point,
    width: f32,
) -> Option<(BlockId, u32)> {
    if point.x < 0.0 || point.x > width || point.y < 0.0 {
        return None;
    }
    for (index, block) in doc.blocks.iter().enumerate() {
        let Some(&top) = doc.tops.get(index) else {
            continue;
        };
        if point.y < top || point.y > top + block.height {
            continue;
        }
        let mut media: Vec<(Rect, Option<DocPos>)> = Vec::new();
        for item in &block.items {
            match item {
                Item::Math { rect, .. } => media.push((*rect, None)),
                Item::Mermaid { x, y, vector, .. } => {
                    media.push((Rect::new(*x, *y, vector.width, vector.height), None))
                }
                Item::Image { rect, anchor, .. } | Item::A11yImage { rect, anchor, .. } => {
                    media.push((*rect, anchor.clone()))
                }
                _ => {}
            }
        }
        if media.is_empty() {
            continue;
        }
        let kind = doc
            .sources
            .get(index)
            .and_then(|&source| rich.blocks.get(source))
            .map(|block| &block.kind);
        let foldable = matches!(
            kind,
            Some(BlockKind::MathBlock { .. } | BlockKind::Image { .. })
        ) || matches!(
            kind,
            Some(BlockKind::CodeBlock { lang })
                if lang
                    .as_deref()
                    .is_some_and(|language| language.eq_ignore_ascii_case("mermaid"))
        );
        let block_row = media.len() == 1
            && (foldable
                || (matches!(kind, Some(BlockKind::Paragraph))
                    && block.text.trim().is_empty()
                    && block.spans.is_empty()));
        if block_row {
            return Some((block.id, 0));
        }
        let point_abs = Point::new(point.x, point.y - top);
        // 已显示的链接按钮命中归属其所属徽标（按对象锚点定位，保持悬停不闪）。
        for item in &block.items {
            if let Item::ImageLinkAction { rect, pos, .. } = item
                && rect.contains(point_abs)
            {
                if let Some(index) = media
                    .iter()
                    .position(|(_, anchor)| anchor.as_ref() == Some(pos))
                {
                    return Some((block.id, index as u32));
                }
                let cx = rect.x + rect.width * 0.5;
                let cy = rect.y + rect.height * 0.5;
                let mut best: Option<(usize, f32, f32)> = None;
                for (index, (media_rect, _)) in media.iter().enumerate() {
                    let overlap = overlap_area(*media_rect, *rect);
                    let mx = media_rect.x + media_rect.width * 0.5;
                    let my = media_rect.y + media_rect.height * 0.5;
                    let dist = (mx - cx).powi(2) + (my - cy).powi(2);
                    let better = match best {
                        None => true,
                        Some((_, bo, bd)) => {
                            overlap > bo + 0.5 || ((overlap - bo).abs() <= 0.5 && dist < bd)
                        }
                    };
                    if better {
                        best = Some((index, overlap, dist));
                    }
                }
                if let Some((index, _, _)) = best {
                    return Some((block.id, index as u32));
                }
            }
        }
        for (media_index, (rect, _)) in media.iter().enumerate() {
            let slack = 4.0;
            let hit = Rect::new(
                rect.x - slack,
                rect.y - slack,
                rect.width + slack * 2.0,
                rect.height + slack * 2.0,
            );
            if hit.contains(point_abs) {
                return Some((block.id, media_index as u32));
            }
        }
    }
    None
}
