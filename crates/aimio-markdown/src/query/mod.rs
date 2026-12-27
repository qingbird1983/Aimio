//! L4 查询（零 UI）：命中、字符↔模型/源位置、选区/光标、词/叶范围、锚点/大纲/跳转与命中区。
//!
//! 输入核心 `LaidDoc`/`Scene` 与 `TextEngine`；几何统一用核心 `scene::{Point, Rect}`。
//! 覆盖层只消费这些结果，不自行计算行盒/折行/块高。

use std::ops::Range;

use crate::document::{BlockId, BlockKind, DocPos, DocSelection, RichDoc};
use crate::ports::TextEngine;
use crate::scene::{HitPayload, HitRegion, Point, Rect, Scene};
use crate::typeset::inline::{self, InlineLine};
use crate::typeset::inline_query;
use crate::typeset::text::TextEngineExt;
use crate::typeset::types::{Item, LaidDoc, LaidLine};

pub use crate::typeset::types::Hit;

pub mod caret;
mod media_hover;
pub use media_hover::media_hover_at;
fn as_inline_line(line: &LaidLine) -> InlineLine {
    InlineLine {
        range: line.range.clone(),
        x: 0.0,
        top: 0.0,
    }
}

/// 命中探测：内容坐标点 →（块、块内文字偏移、模型位置）。
pub fn hit_test(doc: &LaidDoc, engine: &dyn TextEngine, point: Point) -> Option<Hit> {
    // 预览基准下空段落/空单元格块高为 0，但编辑覆盖层仍需凭锚点行命中：
    // 先按真实块高命中正文块；落空时再把带锚点行的零高块按行高作为命中区。
    let mut found: Option<usize> = doc.blocks.iter().enumerate().find_map(|(index, block)| {
        let top = *doc.tops.get(index)?;
        (point.y >= top && point.y <= top + block.height).then_some(index)
    });
    if found.is_none() {
        found = doc.blocks.iter().enumerate().find_map(|(index, block)| {
            if block.height > 0.001 || block.lines.is_empty() {
                return None;
            }
            let top = *doc.tops.get(index)?;
            let bottom = block
                .lines
                .iter()
                .map(|line| top + line.top + line.line_h)
                .fold(top, f32::max);
            (point.y >= top && point.y <= bottom + 0.5).then_some(index)
        });
    }
    let index = found?;
    let block = &doc.blocks[index];
    if block.lines.is_empty() {
        return Some(Hit {
            block: index,
            text_offset: None,
            model: None,
        });
    }
    let block_y = point.y - doc.tops[index];
    let measure = |font, s: &str| engine.width(font, s);
    let line_x_distance = |line: &LaidLine| -> f32 {
        let right = line.left
            + inline::measure_range(&measure, &block.spans, &block.text, line.range.clone());
        if point.x >= line.left && point.x <= right {
            0.0
        } else {
            (line.left - point.x).abs().min((point.x - right).abs())
        }
    };
    let candidates: Vec<&LaidLine> = block
        .lines
        .iter()
        .filter(|line| block_y >= line.top - 0.5 && block_y <= line.top + line.line_h + 0.5)
        .collect();
    let line = if candidates.is_empty() {
        block.lines.iter().min_by(|a, b| {
            let da = (block_y - (a.top + a.line_h * 0.5)).abs();
            let db = (block_y - (b.top + b.line_h * 0.5)).abs();
            da.total_cmp(&db)
        })?
    } else {
        candidates
            .into_iter()
            .min_by(|a, b| line_x_distance(a).total_cmp(&line_x_distance(b)))?
    };
    let local_x = (point.x - line.left).max(0.0);
    let offset = match block.text.get(line.range.clone()) {
        Some(slice) if !slice.is_empty() => inline_query::hit_line(
            engine,
            &block.text,
            &block.spans,
            &as_inline_line(line),
            local_x,
        ),
        _ => line.range.start,
    };
    let model = inline_query::model_at(&block.spans, block.text.len(), offset);
    Some(Hit {
        block: index,
        text_offset: Some(offset),
        model,
    })
}

/// 模型位置 → 内容坐标中的光标矩形（宽 2，高为该行行高）。
pub fn caret_rect(doc: &LaidDoc, engine: &dyn TextEngine, pos: &DocPos) -> Option<Rect> {
    let (index, offset) = locate(doc, pos)?;
    let block = doc.blocks.get(index)?;
    let top = *doc.tops.get(index)?;
    let measure = |font, s: &str| engine.width(font, s);
    let line = block
        .lines
        .iter()
        .find(|line| offset <= line.range.end)
        .or_else(|| block.lines.last())?;
    let clamped = offset.clamp(line.range.start, line.range.end);
    let x = line.left
        + inline::measure_range(
            &measure,
            &block.spans,
            &block.text,
            line.range.start..clamped,
        );
    Some(Rect::new(x, top + line.top, 2.0, line.line_h))
}

/// 光标落点处的文字字号（取落点所在行内 span 的 `font.size`，供覆盖层按标题/正文/代码等
/// 不同字号调整光标竖条高度；空行回退该行/块相关 span，没有 span 时返回 None）。
pub fn caret_font_size(doc: &LaidDoc, pos: &DocPos) -> Option<f32> {
    let (index, offset) = locate(doc, pos)?;
    let block = doc.blocks.get(index)?;
    let line = block
        .lines
        .iter()
        .find(|line| offset <= line.range.end)
        .or_else(|| block.lines.last())?;
    let clamped = offset.clamp(line.range.start, line.range.end);
    let probe = if clamped < line.range.end {
        clamped
    } else if clamped > line.range.start {
        clamped - 1
    } else {
        clamped
    };
    let covering = block
        .spans
        .iter()
        .rev()
        .find(|span| span.range.start <= probe && probe < span.range.end);
    covering
        .or_else(|| {
            block
                .spans
                .iter()
                .find(|span| span.range.start < line.range.end && span.range.end > line.range.start)
        })
        .or_else(|| block.spans.last())
        .map(|span| span.font.size)
}

/// 选区 → 内容坐标中的矩形列表（按行；可跨块）。
pub fn selection_rects(
    doc: &LaidDoc,
    engine: &dyn TextEngine,
    selection: &DocSelection,
) -> Vec<Rect> {
    let (Some(a), Some(a_before)) = (
        locate(doc, &selection.anchor),
        locate_before(doc, &selection.anchor),
    ) else {
        return Vec::new();
    };
    let (Some(b), Some(b_before)) = (
        locate(doc, &selection.caret),
        locate_before(doc, &selection.caret),
    ) else {
        return Vec::new();
    };
    // 起点越过开标记、终点不越过闭标记（显示 Markdown 标记时选区只覆盖正文）。
    let (start, end) = if a <= b { (a, b_before) } else { (b, a_before) };
    let mut rects = Vec::new();
    for index in start.0..=end.0.min(doc.blocks.len().saturating_sub(1)) {
        let Some(block) = doc.blocks.get(index) else {
            continue;
        };
        let from = if index == start.0 { start.1 } else { 0 };
        let to = if index == end.0 {
            end.1
        } else {
            block.text.len()
        };
        if to < from {
            continue;
        }
        rects.extend(lines_between(doc, engine, index, from, to, None));
    }
    rects
}

fn locate(doc: &LaidDoc, pos: &DocPos) -> Option<(usize, usize)> {
    let index = doc.blocks.iter().position(|block| block.id == pos.block)?;
    let block = &doc.blocks[index];
    let offset = inline_query::offset_for_model(&block.spans, pos)?;
    Some((index, offset))
}

fn locate_before(doc: &LaidDoc, pos: &DocPos) -> Option<(usize, usize)> {
    let index = doc.blocks.iter().position(|block| block.id == pos.block)?;
    let block = &doc.blocks[index];
    let offset = inline_query::offset_for_model_before(&block.spans, pos)?;
    Some((index, offset))
}

fn lines_between(
    doc: &LaidDoc,
    engine: &dyn TextEngine,
    index: usize,
    from: usize,
    to: usize,
    viewport: Option<(f32, f32)>,
) -> Vec<Rect> {
    let Some(block) = doc.blocks.get(index) else {
        return Vec::new();
    };
    let Some(top) = doc.tops.get(index).copied() else {
        return Vec::new();
    };
    let measure = |font, s: &str| engine.width(font, s);
    let mut rects = Vec::new();
    for line in &block.lines {
        let line_top = top + line.top;
        if let Some((v0, v1)) = viewport {
            // 行盒与视口不相交：跳过测量（审计 27·4）
            if line_top + line.line_h < v0 || line_top > v1 {
                continue;
            }
        }
        let lo = from.max(line.range.start).min(line.range.end);
        let hi = to.min(line.range.end).max(line.range.start);
        if lo >= hi {
            continue;
        }
        let x1 = line.left
            + inline::measure_range(&measure, &block.spans, &block.text, line.range.start..lo);
        let x2 = line.left
            + inline::measure_range(&measure, &block.spans, &block.text, line.range.start..hi);
        rects.push(Rect::new(x1, line_top, (x2 - x1).max(1.0), line.line_h));
    }
    rects
}

/// 块内可选中文字（测试与复制口径）。
pub fn block_text(doc: &LaidDoc, index: usize) -> Option<&str> {
    doc.blocks.get(index).map(|block| block.text.as_str())
}

fn locate_text(doc: &LaidDoc, pos: (BlockId, usize)) -> Option<(usize, usize)> {
    let index = doc.blocks.iter().position(|block| block.id == pos.0)?;
    let block = &doc.blocks[index];
    let mut offset = pos.1.min(block.text.len());
    while offset > 0 && !block.text.is_char_boundary(offset) {
        offset -= 1;
    }
    Some((index, offset))
}

fn ordered_span(a: (usize, usize), b: (usize, usize)) -> ((usize, usize), (usize, usize)) {
    if a <= b { (a, b) } else { (b, a) }
}

/// 阅读选择（块 ID + 块内文字字节偏移）→ 内容坐标选区矩形（按行；可跨块）。
///
/// `viewport` 为内容坐标纵窗 `(top, bottom)`：审计 27·4 视口过滤下推，
/// 视口外的块/行直接跳过，不做逐行测量（全选大文档不再每帧全量计算）。
pub fn text_selection_rects(
    doc: &LaidDoc,
    engine: &dyn TextEngine,
    anchor: (BlockId, usize),
    caret: (BlockId, usize),
    viewport: Option<(f32, f32)>,
) -> Vec<Rect> {
    let Some(a) = locate_text(doc, anchor) else {
        return Vec::new();
    };
    let Some(b) = locate_text(doc, caret) else {
        return Vec::new();
    };
    let (start, end) = ordered_span(a, b);
    let mut rects = Vec::new();
    for index in start.0..=end.0.min(doc.blocks.len().saturating_sub(1)) {
        let Some(block) = doc.blocks.get(index) else {
            continue;
        };
        let top = doc.tops.get(index).copied().unwrap_or(0.0);
        if let Some((v0, v1)) = viewport {
            // 块整体在视口外：整块跳过（含测量）
            if top + block.height < v0 || top > v1 {
                continue;
            }
        }
        let from = if index == start.0 { start.1 } else { 0 };
        let to = if index == end.0 {
            end.1
        } else {
            block.text.len()
        };
        if to < from {
            continue;
        }
        rects.extend(lines_between(doc, engine, index, from, to, viewport));
    }
    rects
}

/// 阅读选择（块 ID + 块内文字字节偏移）→ 纯文本（跨块以换行衔接）。
pub fn selection_text(doc: &LaidDoc, anchor: (BlockId, usize), caret: (BlockId, usize)) -> String {
    let Some(a) = locate_text(doc, anchor) else {
        return String::new();
    };
    let Some(b) = locate_text(doc, caret) else {
        return String::new();
    };
    let (start, end) = ordered_span(a, b);
    let mut out = String::new();
    for index in start.0..=end.0.min(doc.blocks.len().saturating_sub(1)) {
        let Some(block) = doc.blocks.get(index) else {
            continue;
        };
        let from = if index == start.0 { start.1 } else { 0 };
        let to = if index == end.0 {
            end.1
        } else {
            block.text.len()
        };
        if to < from {
            continue;
        }
        if !out.is_empty() && index > start.0 {
            out.push('\n');
        }
        if let Some(slice) = block.text.get(from..to) {
            out.push_str(slice);
        }
    }
    out
}

/// 内容坐标点命中的链接 URL（块内绘制项的矩形 + 块上缘 top 还原到内容坐标）。
pub fn link_at(doc: &LaidDoc, point: Point) -> Option<&str> {
    for (index, block) in doc.blocks.iter().enumerate() {
        let top = *doc.tops.get(index)?;
        for item in &block.items {
            if let Item::Link { rect, url, .. } = item {
                let abs = Rect::new(rect.x, top + rect.y, rect.width, rect.height);
                if abs.contains(point) {
                    return Some(url.as_str());
                }
            }
        }
    }
    None
}

/// 内容坐标点命中的任务勾选框：(块 ID, 当前勾选态)。
pub fn task_at(doc: &LaidDoc, point: Point) -> Option<(BlockId, bool)> {
    for (index, block) in doc.blocks.iter().enumerate() {
        let top = *doc.tops.get(index)?;
        for item in &block.items {
            if let Item::Task {
                rect,
                checked,
                block,
                ..
            } = item
            {
                let abs = Rect::new(rect.x, top + rect.y, rect.width, rect.height);
                if abs.contains(point) {
                    return Some((*block, *checked));
                }
            }
        }
    }
    None
}

/// 覆盖层拖选/双击命中的词范围（块模型叶内按空白/词/符号分类）。
pub fn word_range(text: &str, pos: usize) -> Range<usize> {
    fn class(ch: char) -> u8 {
        if ch.is_whitespace() {
            0
        } else if ch.is_alphanumeric() || ch == '_' {
            1
        } else {
            2
        }
    }
    let pos = pos.min(text.len());
    let before = text[..pos].chars().next_back();
    let after = text[pos..].chars().next();
    let kind = match before.map(class) {
        Some(0) | None => match after.map(class) {
            Some(c) if c != 0 => c,
            Some(_) => 0,
            None => return pos..pos,
        },
        Some(c) => c,
    };
    let (mut start, mut end) = (pos, pos);
    while let Some(ch) = text[..start].chars().next_back() {
        if class(ch) != kind {
            break;
        }
        start -= ch.len_utf8();
    }
    while let Some(ch) = text[end..].chars().next() {
        if class(ch) != kind {
            break;
        }
        end += ch.len_utf8();
    }
    start..end
}

/// 双击选词：选择点所在模型叶内的词范围。
pub fn word_range_hit(doc: &LaidDoc, at: (BlockId, usize)) -> Option<(BlockId, usize, usize)> {
    let index = doc.blocks.iter().position(|b| b.id == at.0)?;
    let block = &doc.blocks[index];
    for leaf in &block.leaves {
        if at.1 >= leaf.range.start && at.1 <= leaf.range.end {
            let local = at.1 - leaf.range.start;
            let range = word_range(&leaf.text, local);
            return Some((
                at.0,
                leaf.range.start + range.start,
                leaf.range.start + range.end,
            ));
        }
    }
    None
}

/// 三击/Ctrl+A 选叶：选择点所在模型叶的完整范围。
pub fn leaf_range_hit(doc: &LaidDoc, at: (BlockId, usize)) -> Option<(BlockId, usize, usize)> {
    let index = doc.blocks.iter().position(|b| b.id == at.0)?;
    let block = &doc.blocks[index];
    for leaf in &block.leaves {
        if at.1 >= leaf.range.start && at.1 <= leaf.range.end {
            return Some((at.0, leaf.range.start, leaf.range.end));
        }
    }
    None
}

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

/// 内容坐标点命中的场景交互区（用于覆盖层转发动作/测试）。
pub fn hit_region_at(scene: &Scene, point: Point) -> Option<&HitRegion> {
    scene.hits.iter().find(|hit| hit.rect.contains(point))
}

/// 内容坐标点是否落在链接/任务/操作类交互控件上（覆盖层开始选区时跳过控件）。
pub fn hit_is_control(hit: &HitRegion) -> bool {
    matches!(
        hit.payload,
        HitPayload::Link { .. } | HitPayload::Task { .. } | HitPayload::Action { .. }
    )
}
