//! 媒体悬停命中（Phase-22 统一媒体域）：所有媒体项都来自 `LaidBlock.media` 槽，
//! 不再按语法 / Item 类型逐个识别；指针移动直接读已缓存排版几何，不触发布局重排。

use crate::document::{BlockId, BlockKind, RichDoc};
use crate::scene::Point;
use crate::typeset::LaidDoc;

/// 媒体悬停命中：返回 `(块 id, 块内媒体序号)`。
/// 公式 / 图表 / 独立图片块按整块行命中；行内图片 / 徽标 / HTML 图片 / 表格图片按槽几何命中。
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
        if point.y < top || point.y > top + block.height || block.media.is_empty() {
            continue;
        }
        let kind = doc
            .sources
            .get(index)
            .and_then(|&source| rich.blocks.get(source))
            .map(|block| &block.kind);
        // Mermaid 归代码家族卡片：悬停走块级命中（顶栏 chrome / 焦点环），不经媒体槽按钮。
        if matches!(
            kind,
            Some(BlockKind::CodeBlock { lang })
                if lang
                    .as_deref()
                    .is_some_and(|language| language.eq_ignore_ascii_case("mermaid"))
        ) {
            continue;
        }
        let foldable = matches!(
            kind,
            Some(BlockKind::MathBlock { .. } | BlockKind::Image { .. })
        );
        if foldable && block.media.len() == 1 {
            return Some((block.id, 0));
        }
        let point_abs = Point::new(point.x, point.y - top);
        // 1) 媒体本体优先（相邻小徽标中心不被邻槽按钮几何抢走）。
        for (media_index, slot) in block.media.iter().enumerate() {
            let slack = 2.0;
            let body = crate::scene::Rect::new(
                slot.rect.x - slack,
                slot.rect.y - slack,
                slot.rect.width + slack * 2.0,
                slot.rect.height + slack * 2.0,
            );
            if body.contains(point_abs) {
                return Some((block.id, media_index as u32));
            }
        }
        // 2) chrome 按钮（指针从本体移到按钮上不丢槽）。
        for (media_index, slot) in block.media.iter().enumerate() {
            if slot
                .buttons
                .iter()
                .any(|button| button.rect.contains(point_abs))
            {
                return Some((block.id, media_index as u32));
            }
        }
        // 3) 焦点环区域（图片 / 徽标贴合本体，公式 / 图表上下 8z 容差；不取与源码卡合并后的
        //    bounding box：HTML 图片源码卡展开后整列卡区域仍应算块行悬停，块级源码按钮才能
        //    在卡片上出现/切回块级 raw）。
        for (media_index, slot) in block.media.iter().enumerate() {
            if slot.ring_rect.contains(point_abs) {
                return Some((block.id, media_index as u32));
            }
        }
    }
    None
}
