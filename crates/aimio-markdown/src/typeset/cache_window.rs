//! 窗口化排版的输入签名、块级骨架与滚动增量排版（Q-211）。
//!
//! 子模块挂在 `cache` 之下：可访问 `LayoutCache` 私有字段；文档/风格/交互/媒体代次
//! 未变时，视口滚动只实排新进入视口附近的估算块并重算后续 tops，不重新遍历/哈希全篇。

use crate::document::{BlockId, RichDoc};
use crate::media::MediaEnv;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::semantic::normalize_group;
use crate::typeset::types::{BlockUiState, DisplayKey, LaidBlock, LaidDoc, UiState};

use super::{
    BlockCacheKey, BlockEnv, CACHE_LIMIT, CachedBlock, Ctx, EstimateEntry, EstimateKey,
    LayoutCache, LayoutEnv, WINDOW_OVERSCAN, cached_block_bytes, layout_group_top,
};

/// 窗口化排版输入签名：同一文档/风格/交互/视口未变时整篇复用上一帧结果。
/// 签名本身每帧仍对块表 O(块数) 哈希一次（3000 块约 0.1-0.3ms，可接受；审计 35·18），
/// 省掉的是每帧的全文文本归一化与全篇重排。
#[derive(PartialEq, Clone)]
pub(super) struct WindowKey {
    pub(super) display: DisplayKey,
    pub(super) viewport: Option<(u32, u32)>,
    pub(super) doc: u64,
    pub(super) ui: u64,
    pub(super) base_path: Option<std::path::PathBuf>,
    pub(super) scale_bits: u32,
    pub(super) media_revision: u64,
}

pub(super) fn doc_signature(doc: &RichDoc) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    doc.blocks.len().hash(&mut hasher);
    for block in &doc.blocks {
        block.id.hash(&mut hasher);
        block.origin_hash.hash(&mut hasher);
    }
    hasher.finish()
}

pub(super) fn ui_signature(ui: &UiState) -> u64 {
    let mut items: Vec<(BlockId, &BlockUiState)> =
        ui.blocks.iter().map(|(id, state)| (*id, state)).collect();
    items.sort_by_key(|(id, _)| *id);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    items.hash(&mut hasher);
    wiki_signature(ui).hash(&mut hasher);
    hasher.finish()
}

/// `[TOC]` 块的大纲缓存键：仅 TOC 块携带大纲签名，其它块恒 0。
pub(super) fn toc_cache_key(block: &crate::document::Block, toc_sig: u64) -> u64 {
    if crate::document::toc::is_toc_block(block) {
        toc_sig
    } else {
        0
    }
}

/// WikiLink 解析结果表签名（按键排序哈希，HashMap 次序无关）。
pub(super) fn wiki_signature(ui: &UiState) -> u64 {
    let mut items: Vec<(&String, &crate::typeset::types::WikiLinkStatus)> =
        ui.wiki.iter().collect();
    items.sort_by(|a, b| a.0.cmp(b.0));
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    items.hash(&mut hasher);
    hasher.finish()
}

/// 滚动骨架键（不含视口）：同文档/风格/交互/媒体代次时复用每块排版键，
/// 视口变化只实排新进入视口的块（Q-211 长文档按视口懒排版）。
#[derive(PartialEq)]
pub(super) struct SkeletonKey {
    pub(super) display: DisplayKey,
    pub(super) doc: u64,
    pub(super) ui: u64,
    pub(super) base_path: Option<std::path::PathBuf>,
    pub(super) scale_bits: u32,
    pub(super) media_revision: u64,
}

/// 一个可见顶层块的排版骨架（键 + 布局环境 + 块间距），供滚动增量实排复用。
pub(super) struct SkeletonRow {
    pub(super) key: BlockCacheKey,
    pub(super) block_env: BlockEnv,
    pub(super) inherited: Option<crate::semantic::Align>,
    pub(super) index: usize,
    pub(super) before: f32,
    pub(super) after: f32,
}

/// 实排块保留缓冲（Q-211 内存回收）：视口外多保留约两倍排版余量，超出后从最远块
/// 开始回收实排内容与块缓存，只留轻量估算占位；滚动回到附近时再按需重排。
const WINDOW_RECLAIM_MARGIN: f32 = WINDOW_OVERSCAN * 2.0;

impl LayoutCache {
    /// 按距离当前视口从远到近回收实排块：超出预留缓冲区的块换回估算占位并移除块缓存，
    /// 保留块高/`tops`（无定位漂移），当前页及其上下缓冲区不动。
    pub(super) fn reclaim_far_blocks(&mut self, laid: &mut LaidDoc, viewport: (f32, f32)) {
        if laid.blocks.len() != self.skeleton_rows.len()
            || laid.tops.len() != laid.blocks.len()
            || laid.estimated.len() != laid.blocks.len()
        {
            return;
        }
        let (v0, v1) = viewport;
        let keep_top = v0 - WINDOW_RECLAIM_MARGIN;
        let keep_bottom = v1 + WINDOW_RECLAIM_MARGIN;
        let mut far: Vec<(usize, f32)> = Vec::new();
        for (idx, block) in laid.blocks.iter().enumerate() {
            if laid.estimated[idx] {
                continue;
            }
            let top = laid.tops[idx];
            let bottom = top + block.height;
            if bottom < keep_top {
                far.push((idx, keep_top - bottom));
            } else if top > keep_bottom {
                far.push((idx, top - keep_bottom));
            }
        }
        if far.is_empty() {
            return;
        }
        far.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (idx, _) in far {
            let key = self.skeleton_rows[idx].key.clone();
            let id = laid.blocks[idx].id;
            let height = laid.blocks[idx].height;
            laid.blocks[idx] =
                placeholder_for(&mut self.estimates, &key.estimate_key(), id, height);
            laid.estimated[idx] = true;
            self.entries.remove(&key);
        }
    }

    /// 视口滚动增量排版：骨架（文档/风格/交互/媒体代次）未变时复用每块排版键，
    /// 只对进入视口附近的估算占位块做真实排版并重算后续 tops（Q-211）。
    pub(super) fn try_scroll_layout(
        &mut self,
        doc: &RichDoc,
        env: &LayoutEnv<'_>,
        ui: &UiState,
        viewport: (f32, f32),
        request_key: WindowKey,
    ) -> Option<LaidDoc> {
        let skeleton = self.skeleton_key.as_ref()?;
        if skeleton.display != request_key.display
            || skeleton.doc != request_key.doc
            || skeleton.base_path != request_key.base_path
            || skeleton.scale_bits != request_key.scale_bits
            || skeleton.media_revision != request_key.media_revision
        {
            return None;
        }
        let mut laid = self.window_laid.take()?;
        if laid.blocks.len() != self.skeleton_rows.len()
            || laid.blocks.len() != laid.tops.len()
            || self.window_meta.is_none()
        {
            return None;
        }
        let len = laid.blocks.len();
        let (v0, v1) = viewport;
        let start = laid
            .tops
            .partition_point(|&top| top < v0 - WINDOW_OVERSCAN)
            .saturating_sub(1)
            .min(len);
        let mut to_lay: Vec<usize> = Vec::new();
        let mut cursor = start;
        while cursor < len && laid.tops[cursor] <= v1 + WINDOW_OVERSCAN {
            if laid.estimated[cursor] {
                to_lay.push(cursor);
            }
            cursor += 1;
        }
        // 交互态（如源码卡展开进度）变化只重排受影响块，不重建整窗骨架。
        let mut ui_changed = false;
        for idx in 0..len {
            let row = self.skeleton_rows.get(idx)?;
            let block = doc.blocks.get(row.index)?;
            if row.key.ui != ui.of(block.id) {
                ui_changed = true;
                if !to_lay.contains(&idx) {
                    to_lay.push(idx);
                }
            }
        }
        if ui_changed {
            to_lay.sort_unstable();
        }
        let mut misses = 0usize;
        if !to_lay.is_empty() {
            let meta = self.window_meta.as_ref()?;
            let media = MediaEnv {
                codec: env.codec,
                math: &self.math,
                diagram: &self.diagram,
                images: &self.images,
            };
            let ctx = Ctx {
                style: env.style,
                engine: env.text,
                media: &media,
                localizer: env.localizer,
                width: env.width.max(1.0),
                options: env.options,
                display: env.display,
                transient: env.transient,
                doc,
                meta,
                highlight: &self.highlight,
                source_cards: &self.source_cards,
                base_path: env.base_path,
                scale_factor: env.scale_factor,
                ui,
                source: doc.source.as_str(),
            };
            let mut first_changed = len;
            for &idx in &to_lay {
                let row = self.skeleton_rows.get(idx)?;
                let block = doc.blocks.get(row.index)?;
                let inherited = row.inherited;
                let block_env = row.block_env;
                let before = row.before;
                let after = row.after;
                let current_ui = ui.of(block.id);
                let old_key = row.key.clone();
                let key = if old_key.ui == current_ui {
                    old_key.clone()
                } else {
                    self.entries.remove(&old_key);
                    let mut key = old_key;
                    key.ui = current_ui;
                    self.skeleton_rows[idx].key = key.clone();
                    key
                };
                let mut normalized =
                    normalize_group(block, meta, inherited, env.style.colors.is_dark);
                crate::semantic::fill_toc_entries(doc, &mut normalized);
                let laid_block = Rc::new(layout_group_top(&ctx, &normalized, block_env));
                let bytes = cached_block_bytes(&laid_block);
                self.bytes += bytes;
                self.entries.insert(
                    key,
                    CachedBlock {
                        laid: Rc::clone(&laid_block),
                        before,
                        after,
                        bytes,
                    },
                );
                laid.blocks[idx] = laid_block;
                laid.estimated[idx] = false;
                first_changed = first_changed.min(idx);
                misses += 1;
            }
            if let Some(skeleton) = self.skeleton_key.as_mut() {
                skeleton.ui = request_key.ui;
            }
            if first_changed < len {
                let mut running = 0.0f32;
                for idx in first_changed..len {
                    let top = if idx == 0 {
                        0.0
                    } else {
                        let prev_bottom = laid.tops[idx - 1] + laid.blocks[idx - 1].height;
                        prev_bottom
                            + self.skeleton_rows[idx - 1]
                                .after
                                .max(self.skeleton_rows[idx].before)
                    };
                    laid.tops[idx] = top;
                    running = top + laid.blocks[idx].height;
                }
                laid.total_height = running;
            }
            // 实排高度回写估算表，供未来整篇重建保持定位稳定。
            for &idx in &to_lay {
                let key = &self.skeleton_rows[idx].key;
                if let Some(entry) = self.estimates.get_mut(&key.estimate_key()) {
                    entry.height = laid.blocks[idx].height;
                    entry.placeholder = None;
                }
            }
        }
        self.reclaim_far_blocks(&mut laid, (v0, v1));
        // 与整篇路径同款的块缓存上限保护（审计 35·11）：排版键含 `BlockUiState`，
        // 选中/焦点变化会产生新键变体；滚动路径没有 `used` 集合，超限时按当前
        // 骨架键集合 retain，否则旧键变体无任何回收路径（长文档依次点选几百块
        // 伴随滚动 → 排版数据 ×2-3）。
        if self.entries.len() > CACHE_LIMIT {
            let live: std::collections::HashSet<&BlockCacheKey> =
                self.skeleton_rows.iter().map(|row| &row.key).collect();
            self.entries.retain(|key, _| live.contains(key));
        }
        laid.key = request_key.display.clone();
        self.last_misses = misses;
        self.last_estimated = laid.estimated.iter().filter(|&&value| value).count();
        self.last_hits = len
            .saturating_sub(misses)
            .saturating_sub(self.last_estimated);
        self.window_laid = Some(laid.clone());
        self.window_key = Some(request_key);
        Some(laid)
    }

    pub(super) fn record_window_hit(&mut self, laid: &LaidDoc) {
        // 整窗缓存命中也要反映本帧统计，不能残留上一次实排的 misses。
        self.last_hits = laid.blocks.len();
        self.last_misses = 0;
        self.last_estimated = laid.estimated.iter().filter(|&&value| value).count();
    }
}

/// 估算占位 `Rc<LaidBlock>`：同键/同块 id/同高度复用，避免每帧为上万离屏块重新分配。
pub(super) fn placeholder_for(
    estimates: &mut std::collections::HashMap<EstimateKey, EstimateEntry>,
    key: &EstimateKey,
    id: BlockId,
    height: f32,
) -> Rc<LaidBlock> {
    let bits = height.max(1.0).to_bits();
    if let Some(entry) = estimates.get_mut(key)
        && let Some((cached_id, cached_bits, rc)) = &entry.placeholder
        && *cached_id == id
        && *cached_bits == bits
    {
        return Rc::clone(rc);
    }
    let rc = Rc::new(placeholder(id, height));
    if let Some(entry) = estimates.get_mut(key) {
        entry.placeholder = Some((id, bits, Rc::clone(&rc)));
    }
    rc
}

fn placeholder(id: BlockId, height: f32) -> LaidBlock {
    LaidBlock {
        id,
        height: height.max(1.0),
        items: Vec::new(),
        media: Vec::new(),
        block_source: false,
        source_card: None,
        chrome: Vec::new(),
        hover_ring: None,
        text: String::new(),
        spans: Vec::new(),
        lines: Vec::new(),
        leaves: Vec::new(),
        anchors: Vec::new(),
        scrolls: Vec::new(),
        media_requests: Vec::new(),
    }
}
