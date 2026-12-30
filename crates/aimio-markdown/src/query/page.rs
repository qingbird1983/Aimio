//! 块命中、交互块、大纲/滚动锚点与命中区判定（自 `query/mod.rs` 外移控体量）。

use super::*;

/// 内容坐标点所在可见块索引。
pub fn block_at(doc: &LaidDoc, point: Point) -> Option<usize> {
    // `tops` 随可见块递增：二分定位最后一个顶 ≤ point.y 的块，再核对落在其高度内
    // （大文档每帧悬停查询避免线性扫描；块间空隙返回 None）。
    let count = doc.blocks.len().min(doc.tops.len());
    let end = doc.tops[..count].partition_point(|&top| top <= point.y);
    let index = end.checked_sub(1)?;
    let top = doc.tops[index];
    let block = doc.blocks.get(index)?;
    (point.y <= top + block.height).then_some(index)
}

fn interactive_kind(kind: Option<&BlockKind>, html: bool) -> bool {
    matches!(
        kind,
        Some(BlockKind::CodeBlock { .. } | BlockKind::Table { .. })
    ) || (html && matches!(kind, Some(BlockKind::HtmlBlock { .. })))
}

fn interactive_block_at_inner(
    doc: &LaidDoc,
    rich: &RichDoc,
    point: Point,
    width: f32,
    html: bool,
) -> Option<BlockId> {
    if point.x < 0.0 || point.y < 0.0 {
        return None;
    }
    for (index, block) in doc.blocks.iter().enumerate() {
        let top = *doc.tops.get(index)?;
        let point_abs = Point::new(point.x, point.y - top);
        let in_block = point.y >= top && point.y <= top + block.height;
        let chrome_hit = block
            .chrome
            .iter()
            .any(|chrome| chrome.rect.contains(point_abs));
        if !in_block && !chrome_hit {
            continue;
        }
        let source = *doc.sources.get(index)?;
        let kind = rich.blocks.get(source).map(|b| &b.kind);
        let interactive = interactive_kind(kind, html) || !block.chrome.is_empty();
        if !interactive {
            return None;
        }
        // 表格复制/源码图标在内容列右侧外；悬停容差覆盖到 chrome 最右缘（含表外按钮列）。
        let chrome_right = block
            .chrome
            .iter()
            .map(|chrome| chrome.rect.x + chrome.rect.width)
            .fold(0.0f32, f32::max);
        return (point.x <= width.max(chrome_right)).then_some(block.id);
    }
    None
}

/// 上一帧排版中的悬停交互块（代码/表格；阅读覆盖层胶囊显示口径）。
pub fn interactive_block_at(
    doc: &LaidDoc,
    rich: &RichDoc,
    point: Point,
    width: f32,
) -> Option<BlockId> {
    interactive_block_at_inner(doc, rich, point, width, false)
}

/// 编辑页悬停交互块：代码 / 表格 + HTML 块（HTML 块行空白出块级源码按钮，阅读页不生效）。
pub fn interactive_block_at_editing(
    doc: &LaidDoc,
    rich: &RichDoc,
    point: Point,
    width: f32,
) -> Option<BlockId> {
    interactive_block_at_inner(doc, rich, point, width, true)
}

/// 大纲锚点：可见块中标题块的 `(源块索引, 内容坐标 y)`。
pub fn outline_tops(doc: &LaidDoc, rich: &RichDoc) -> Vec<(usize, f32)> {
    let mut tops = Vec::new();
    for (visible_index, &source) in doc.sources.iter().enumerate() {
        if matches!(
            rich.blocks.get(source).map(|b| &b.kind),
            Some(BlockKind::Heading { .. })
        ) {
            tops.push((source, doc.tops[visible_index]));
        }
    }
    tops
}

/// 跳转目标几何：源块对应的内容坐标顶与是否已实排（非估算占位）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JumpGeometry {
    pub top: f32,
    pub rendered: bool,
}

pub fn jump_geometry(doc: &LaidDoc, target: usize) -> Option<JumpGeometry> {
    let visible_index = doc.sources.iter().position(|&source| source == target)?;
    let top = *doc.tops.get(visible_index)?;
    let rendered = !doc.estimated.get(visible_index).copied().unwrap_or(false);
    Some(JumpGeometry { top, rendered })
}

/// 滚动锚点：视口顶（内容坐标）所在块与块内偏移。
/// 切换阅读/编辑等复用同一文档的滚动容器时用它重建偏移，避免两边块缓存
/// 估计/实排状态不同导致内容错位。
pub fn scroll_anchor(doc: &LaidDoc, viewport_top: f32) -> Option<(BlockId, f32)> {
    let mut anchor = None;
    for (index, block) in doc.blocks.iter().enumerate() {
        let Some(&top) = doc.tops.get(index) else {
            continue;
        };
        if top <= viewport_top {
            anchor = Some((block.id, viewport_top - top));
        } else {
            break;
        }
    }
    anchor.or_else(|| doc.blocks.first().map(|block| (block.id, viewport_top)))
}

/// 滚动锚点 → 内容坐标偏移（块顶 + 块内偏移）。
pub fn scroll_offset_for(doc: &LaidDoc, block: BlockId, within: f32) -> Option<f32> {
    let index = doc.blocks.iter().position(|b| b.id == block)?;
    Some(doc.tops.get(index)? + within)
}

/// 代码块 / Mermaid 卡片语言名胶囊悬停命中（仅悬停底色，不产点击动作）。
pub fn language_hover_at(doc: &LaidDoc, point: Point) -> Option<BlockId> {
    if point.x < 0.0 || point.y < 0.0 {
        return None;
    }
    for (index, block) in doc.blocks.iter().enumerate() {
        let Some(&top) = doc.tops.get(index) else {
            continue;
        };
        let point_abs = Point::new(point.x, point.y - top);
        if block.chrome.iter().any(|chrome| {
            chrome.kind == crate::scene::ActionKind::CodeLanguage && chrome.rect.contains(point_abs)
        }) {
            return Some(block.id);
        }
    }
    None
}

/// 内容坐标点命中的场景交互区（用于覆盖层转发动作/测试）。
pub fn hit_region_at(scene: &Scene, point: Point) -> Option<&HitRegion> {
    scene.hits.iter().find(|hit| hit.rect.contains(point))
}

/// 内容坐标点是否落在链接/任务/操作类交互控件上（覆盖层开始选区时跳过控件）。
pub fn hit_is_control(hit: &HitRegion) -> bool {
    matches!(
        hit.payload,
        HitPayload::Link { .. }
            | HitPayload::Task { .. }
            | HitPayload::Action { .. }
            | HitPayload::ImageLightbox { .. }
            | HitPayload::ImageLinkOpen { .. }
    )
}
