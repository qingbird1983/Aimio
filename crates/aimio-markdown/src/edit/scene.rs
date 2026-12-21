//! 编辑页场景生成（Phase-12 M4b）：`EditLayout` → 核心 `Scene`（`DrawOp` + 媒体资产）。
//! 绘制项坐标（x 相对正文列左、y 相对块顶）在此平移为内容坐标；表格单元格按横向偏移/视口裁剪。
//! 选区/查找高亮由核心按同一行内度量生成在文本之下；app 只传范围/颜色并画光标/IME 覆盖层。

use std::ops::Range;

use crate::ports::MediaHandle;
use crate::scene::{BorderSpec, Color, Corners, DrawOp, IconOp, Rect, RectOp, Scene};
use crate::semantic::image::AssetId;
use crate::typeset::text::TextEngineExt;

use super::display::DisplayBlock;
use super::inline::measure_range;
use super::markup;
use super::scene_items::{push_item, push_table_grid};
use super::{EditEnv, EditLayout};

/// 一叶的查找命中（颜色由 app 按当前/非当前命中计算）。
#[derive(Clone)]
pub struct SearchMark {
    pub range: Range<usize>,
    pub color: Color,
}

/// 一叶的交互覆盖输入（选区字节范围 + 查找命中）。
#[derive(Default)]
pub struct BlockOverlays {
    pub selection: Option<Range<usize>>,
    pub marks: Vec<SearchMark>,
}

pub(super) fn media_asset(assets: &mut Vec<MediaHandle>, handle: &MediaHandle) -> AssetId {
    if let Some(index) = assets.iter().position(|existing| existing == handle) {
        return AssetId(index as u64);
    }
    let id = AssetId(assets.len() as u64);
    assets.push(handle.clone());
    id
}

pub(super) fn clip_x(rect: Rect, clip: Option<(f32, f32)>) -> Option<Rect> {
    let Some((left, right)) = clip else {
        return Some(rect);
    };
    let x1 = rect.x.max(left);
    let x2 = (rect.x + rect.width).min(right);
    (x2 > x1).then(|| Rect::new(x1, rect.y, x2 - x1, rect.height))
}

/// 构建当前帧编辑场景。
pub fn build(
    layout: &EditLayout,
    env: &EditEnv<'_>,
    viewport: (f32, f32),
    selection_color: Color,
    overlays: &dyn Fn(usize, &DisplayBlock) -> BlockOverlays,
) -> Scene {
    let mut scene = Scene::default();
    let colors = env.colors();
    let typo = env.typo();
    let col_x = env.col_x;
    let (visible_top, visible_bottom) = viewport;
    let z = typo.body.size / 16.0;

    // 1) Callout 卡片底/描边/图标；2) 普通引用竖线；3) 表格网格与横向滚动条（均在文本之下）。
    for callout in &layout.callouts {
        if callout.y + callout.h < visible_top || callout.y > visible_bottom {
            continue;
        }
        let tone = crate::render::colors::callout_tone(callout.kind, colors.is_dark);
        let x = col_x + callout.x;
        let rect = Rect::new(x, callout.y, callout.w, callout.h);
        let radius = 8.0 * z;
        scene.ops.push(DrawOp::Rect(RectOp {
            rect,
            fill: Some(tone.fill),
            border: None,
            corners: Corners::all(radius),
        }));
        scene.ops.push(DrawOp::Rect(RectOp {
            rect,
            fill: None,
            border: Some(BorderSpec {
                color: tone.border,
                width: 1.0,
                round: false,
            }),
            corners: Corners::all(radius),
        }));
        scene.ops.push(DrawOp::Icon(IconOp {
            rect: Rect::new(
                x + 16.0 * z + 3.0 * z,
                callout.y + 16.0 * z + 3.0 * z,
                18.0 * z,
                18.0 * z,
            ),
            name: crate::typeset::callout::icon(callout.kind),
            color: tone.ink,
            native: false,
        }));
    }
    for bar in &layout.quote_bars {
        if bar.y + bar.h < visible_top || bar.y > visible_bottom {
            continue;
        }
        let x = col_x + bar.depth as f32 * (typo.quote.bar_width + typo.quote.gap);
        scene.ops.push(DrawOp::Rect(RectOp {
            rect: Rect::new(x, bar.y, typo.quote.bar_width, bar.h.max(1.0)),
            fill: Some(colors.quote_border),
            border: None,
            corners: Corners::all(typo.quote.bar_width * 0.5),
        }));
    }
    for table in layout.tables.values() {
        let total_h = table.total_height();
        if table.y + total_h < visible_top || table.y > visible_bottom {
            continue;
        }
        push_table_grid(&mut scene.ops, table, env, col_x);
        if let Some((track, thumb)) = table.scroll_bar(col_x, 6.0, 5.0, 24.0)
            && track.y + track.height >= visible_top
            && track.y <= visible_bottom
        {
            scene.ops.push(DrawOp::Rect(RectOp {
                rect: track,
                fill: Some(colors.table_line),
                border: None,
                corners: Corners::all(3.0),
            }));
            scene.ops.push(DrawOp::Rect(RectOp {
                rect: thumb,
                fill: Some(colors.caption),
                border: None,
                corners: Corners::all(3.0),
            }));
        }
    }

    // 4) 可见块：装饰（pre_items）→ 查找高亮 → 选区 → 主文本/预览（items）。
    let measure = |font: crate::scene::FontSpec, s: &str| env.engine.width(font, s);
    for (index, block) in layout.blocks.iter().enumerate() {
        let Some(&origin_y) = layout.ys.get(index) else {
            continue;
        };
        let Some(cached) = layout.cache.get(&block.key) else {
            continue;
        };
        let block_layout = &cached.layout;
        if origin_y + block_layout.height < visible_top {
            continue;
        }
        if origin_y > visible_bottom {
            break;
        }
        if cached.rev != block.rev || cached.estimated {
            continue;
        }
        let (table_off, clip) = if block.table.is_some() {
            match layout.tables.get(&block.own_id) {
                Some(table) => {
                    let view_left = col_x + table.x;
                    let view_right = view_left + table.viewport_w;
                    let off = table.offset_x;
                    let cell_left = col_x + block_layout.card_x - off;
                    let cell_right = cell_left + block_layout.card_w;
                    if table.viewport_w <= 1.0 || cell_right <= view_left || cell_left >= view_right
                    {
                        continue;
                    }
                    (off, Some((view_left, view_right)))
                }
                None => (0.0, None),
            }
        } else {
            (0.0, None)
        };
        let dx = col_x - table_off;
        let float = &cached.layout;
        for item in &block_layout.pre_items {
            push_item(&mut scene, env, item, dx, origin_y, clip);
        }
        let ov = overlays(index, block);
        let line_box_top = origin_y + float.top_pad;
        let text_left = col_x + float.text_x - table_off;
        if !ov.marks.is_empty() || ov.selection.is_some() {
            for line in &float.lines {
                let line_y = line_box_top + line.top;
                if line_y + float.line_h < visible_top || line_y > visible_bottom {
                    continue;
                }
                let line_left = text_left + line.x;
                if let Some((_, right)) = clip
                    && line_left >= right
                {
                    continue;
                }
                for mark in &ov.marks {
                    let range =
                        markup::display_range(block, float.markup_shown, mark.range.clone());
                    let lo = range.start.max(line.range.start).min(line.range.end);
                    let hi = range.end.min(line.range.end).max(line.range.start);
                    if lo >= hi {
                        continue;
                    }
                    let x1 = line_left
                        + measure_range(
                            &measure,
                            &float.spans,
                            &float.display_text,
                            line.range.start..lo,
                        );
                    let x2 = line_left
                        + measure_range(
                            &measure,
                            &float.spans,
                            &float.display_text,
                            line.range.start..hi,
                        );
                    let (x1, x2) = if let Some((left, right)) = clip {
                        (x1.max(left), x2.min(right))
                    } else {
                        (x1, x2)
                    };
                    if x2 > x1 {
                        scene.ops.push(DrawOp::Rect(RectOp {
                            rect: Rect::new(x1, line_y, (x2 - x1).max(1.0), float.line_h),
                            fill: Some(mark.color),
                            border: None,
                            corners: Corners::default(),
                        }));
                    }
                }
                if let Some(selected) = &ov.selection {
                    let range = markup::display_range(block, float.markup_shown, selected.clone());
                    let lo = range.start.max(line.range.start).min(line.range.end);
                    let hi = range.end.min(line.range.end).max(line.range.start);
                    if lo < hi {
                        let x1 = line_left
                            + measure_range(
                                &measure,
                                &float.spans,
                                &float.display_text,
                                line.range.start..lo,
                            );
                        let x2 = line_left
                            + measure_range(
                                &measure,
                                &float.spans,
                                &float.display_text,
                                line.range.start..hi,
                            );
                        let rect = Rect::new(x1, line_y, (x2 - x1).max(1.0), float.line_h);
                        if let Some(rect) = clip_x(rect, clip) {
                            scene.ops.push(DrawOp::Rect(RectOp {
                                rect,
                                fill: Some(selection_color),
                                border: None,
                                corners: Corners::default(),
                            }));
                        }
                    }
                }
            }
        }
        for item in &block_layout.items {
            push_item(&mut scene, env, item, dx, origin_y, clip);
        }
    }
    scene
}
