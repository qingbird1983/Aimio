//! 编辑页排版缓存与整篇排版入口（Phase-12 M4b，自 app `richtext/layout.rs::ensure_layout` 迁入）。

use std::collections::{HashMap, HashSet};

use crate::document::BlockId;
use crate::render::highlight::HighlightCache;

use super::boxes::{CalloutBox, QuoteBar, TableBox};
use super::display::DisplayBlock;
use super::estimate::{HEAVY_DOC_BYTES, estimate_layout};
use super::image::ImageVisual;
use super::layout::CachedLayout;
use super::{EditEnv, code_copied, layout, table};

/// 编辑页一次整篇排版的状态（展示项拓扑 + 叶几何缓存 + 位置/表格/callout/引用盒 + 图片状态）。
pub struct EditLayout {
    pub blocks: Vec<DisplayBlock>,
    pub cache: HashMap<u64, CachedLayout>,
    pub ys: Vec<f32>,
    pub content_h: f32,
    pub tables: HashMap<BlockId, TableBox>,
    pub callouts: Vec<CalloutBox>,
    pub quote_bars: Vec<QuoteBar>,
    /// 独占/源码框图片的加载解码状态（按展示项 key；app 媒体适配器刷新）。
    pub images: HashMap<u64, ImageVisual>,
    highlight: HighlightCache,
}

impl Default for EditLayout {
    fn default() -> Self {
        Self {
            blocks: Vec::new(),
            cache: HashMap::new(),
            ys: Vec::new(),
            content_h: 0.0,
            tables: HashMap::new(),
            callouts: Vec::new(),
            quote_bars: Vec::new(),
            images: HashMap::new(),
            highlight: HighlightCache::default(),
        }
    }
}

impl EditLayout {
    /// 文档模型变化后换入新展示项，并只保留仍存在的叶缓存/图片状态（未改块缓存命中）。
    pub fn replace_blocks(&mut self, blocks: Vec<DisplayBlock>) {
        let keys: HashSet<u64> = blocks.iter().map(|block| block.key).collect();
        self.cache.retain(|key, _| keys.contains(key));
        self.images.retain(|key, _| keys.contains(key));
        self.blocks = blocks;
    }

    /// 清空全部缓存（样式/主题/宽度变化时调用）。
    pub fn clear_cache(&mut self) {
        self.cache.clear();
        self.ys.clear();
        self.tables.clear();
        self.callouts.clear();
        self.quote_bars.clear();
        self.content_h = 0.0;
    }

    /// 确保每个展示项的布局已缓存；随后计算表格网格/等高与 callout/引用几何与全部 `ys`。
    /// `viewport = (滚动偏移, 视口高)`：≥512KB 文档只真实排版视口附近（±一屏）与光标块。
    #[allow(clippy::too_many_arguments)]
    pub fn ensure(
        &mut self,
        env: &EditEnv<'_>,
        source_bytes: usize,
        viewport: (f32, f32),
        caret_block: Option<BlockId>,
        copied_code: Option<(BlockId, u64)>,
        now_ms: u64,
        table_hscroll: &mut HashMap<BlockId, f32>,
    ) {
        let heavy = source_bytes >= HEAVY_DOC_BYTES;
        let (view_top, view_h) = viewport;
        let overscan = view_h.max(300.0);
        let view_bottom = view_top + view_h;
        let table_metrics = table::compute_metrics(&self.blocks, env.width, env.typo());
        let mut running_y = env.typo().page.top;
        for block in &self.blocks {
            let raw_image_stamp = self.images.get(&block.key).map_or(0, ImageVisual::stamp);
            let cell = block.table.as_ref().and_then(|meta| {
                let metrics = table_metrics.get(&block.own_id)?;
                let col = meta.col.min(metrics.widths.len().saturating_sub(1));
                let x = metrics.x
                    + metrics.widths[..col].iter().sum::<f32>()
                    + col as f32 * env.typo().table.border;
                Some((x, *metrics.widths.get(col)?))
            });
            let cell_w = cell.map_or(0.0, |(_, w)| w);
            let cached = self.cache.get(&block.key).map(|cached| {
                (
                    cached.layout.height,
                    cached.rev,
                    cached.width,
                    cached.cell_w,
                    cached.image_stamp,
                    cached.estimated,
                    cached.copied,
                    cached.mark_visibility,
                )
            });
            let estimated_h = match cached {
                Some((height, ..)) => height,
                None => estimate_layout(block, env.typo(), env.width, block.first_doc).height,
            };
            let in_view = running_y + estimated_h >= view_top - overscan
                && running_y <= view_bottom + overscan;
            let want_real = !heavy || in_view || caret_block == Some(block.id);
            // 离屏图片视觉状态已清（app 只保留视口附近）：保留缓存几何，避免离屏块高度/
            // 后续 ys 漂移；滚回视口加载后再按真实尺寸重排。
            let image_stamp = if raw_image_stamp == 0
                && cached.is_some_and(|(_, _, _, _, cached_stamp, _, _, _)| cached_stamp != 0)
            {
                cached.map_or(0, |(_, _, _, _, cached_stamp, _, _, _)| cached_stamp)
            } else {
                raw_image_stamp
            };
            let copied = code_copied(copied_code, now_ms, block.own_id);
            let fresh = cached.is_some_and(
                |(
                    _,
                    rev,
                    cached_width,
                    cached_cell,
                    cached_stamp,
                    estimated,
                    cached_copied,
                    cached_marks,
                )| {
                    rev == block.rev
                        && (cached_width - env.width).abs() < 0.01
                        && (cached_cell - cell_w).abs() < 0.01
                        && cached_stamp == image_stamp
                        && estimated == !want_real
                        && cached_copied == copied
                        && cached_marks == env.mark_visibility
                },
            );
            if fresh {
                running_y += estimated_h;
                continue;
            }
            let (layout_result, estimated) = if want_real {
                (
                    layout::layout_block(
                        env,
                        &mut self.highlight,
                        block,
                        cell,
                        self.images.get(&block.key),
                        copied,
                    ),
                    false,
                )
            } else {
                (
                    estimate_layout(block, env.typo(), env.width, block.first_doc),
                    true,
                )
            };
            running_y += layout_result.height;
            self.cache.insert(
                block.key,
                CachedLayout {
                    rev: block.rev,
                    width: env.width,
                    cell_w,
                    image_stamp,
                    copied,
                    mark_visibility: env.mark_visibility,
                    estimated,
                    layout: layout_result,
                },
            );
        }
        self.content_h = table::layout_positions(
            env,
            &self.blocks,
            &mut self.cache,
            &mut self.ys,
            env.width,
            &table_metrics,
            &mut self.tables,
            &mut self.callouts,
            &mut self.quote_bars,
            table_hscroll,
        );
    }
}
