//! 块级排版缓存、局部重排、窗口化与离屏降级（L3 核心）。
//!
//! 缓存键 =（顶层块内容哈希 + 块环境 + 列宽 + 显示条件）；未变块复用旧 `LaidBlock`，
//! 变化的块只重排自身，`tops` 前缀和每次按高度表重算（下方块仅平移）。
//! 大文档窗口化：视口外的未命中块以估算高度占位（保留块身份与高度），进入视口再实排；
//! 已排块保留 `Rc` 供稳定帧/滚动帧直接复用。
//!
//! 输入：`RichDoc` 经 L1 `semantic::{step_align, normalize_group}` 投影为 `LayoutGroup`；
//! L3 不读取 `RawHtml`/`OBJECT_CHAR`/`HtmlBlock.raw`/`InlineObject` 等源形态。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::rc::Rc;

use crate::document::meta::{DocMeta, doc_meta};
use crate::document::{BlockId, RichDoc};
use crate::media::MediaEnv;
use crate::ports::{Localizer, RasterCodec, TextEngine};
use crate::render::highlight::HighlightCache;
use crate::scene::Align;
use crate::semantic::source::{LayoutFamily, LayoutGroup};
use crate::semantic::{normalize_group, step_align};

#[path = "cache_window.rs"]
mod window;

use window::{SkeletonKey, SkeletonRow, WindowKey, doc_signature, ui_signature};

use super::cache_estimate::estimate_group;
use super::layout::{BlockEnv, Ctx, block_spacing, layout_group_top};
use super::style::RenderStyle;
use super::types::{BlockUiState, DisplayKey, DisplayOptions, LaidBlock, LaidDoc, UiState};

const CACHE_LIMIT: usize = 4096;
const WINDOW_OVERSCAN: f32 = 800.0;

/// 一次排版的输入（样式/端口/宽度/环境）；覆盖层交互状态与视口另行传入。
pub struct LayoutEnv<'a> {
    pub style: &'a RenderStyle,
    pub text: &'a dyn TextEngine,
    /// 位图字节解码端口（PNG/JPEG/WebP → 核心 RGBA）；公式/图表/图片缓存由 `LayoutCache` 持有。
    pub codec: &'a dyn RasterCodec,
    pub localizer: &'a dyn Localizer,
    pub width: f32,
    pub options: DisplayOptions,
    pub base_path: Option<&'a Path>,
    pub scale_factor: f32,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct BlockCacheKey {
    content: u64,
    env: u64,
    width_bits: u32,
    dark: bool,
    body_size_bits: u32,
    line_height_bits: u32,
    still: bool,
    strike: bool,
    options: DisplayOptions,
    align: u8,
    ui: BlockUiState,
}

fn align_code(align: Align) -> u8 {
    match align {
        Align::Left => 0,
        Align::Center => 1,
        Align::Right => 2,
    }
}

fn env_hash(env: BlockEnv) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    env.quote_depth.hash(&mut hasher);
    env.list_depth.hash(&mut hasher);
    env.task_done.hash(&mut hasher);
    env.first_doc.hash(&mut hasher);
    env.editing.hash(&mut hasher);
    align_code(env.align).hash(&mut hasher);
    hasher.finish()
}

struct CachedBlock {
    laid: Rc<LaidBlock>,
    before: f32,
    after: f32,
}

struct EstimateEntry {
    height: f32,
    before: f32,
    after: f32,
    /// 估算占位 Rc 缓存（同键/同块 id/同高度复用，避免每帧为上万离屏块重新分配）。
    placeholder: Option<(BlockId, u32, Rc<LaidBlock>)>,
}

/// 核心块级排版缓存（跨帧保留；覆盖层不持有第二份高度表）。
pub struct LayoutCache {
    entries: HashMap<BlockCacheKey, CachedBlock>,
    estimates: HashMap<BlockCacheKey, EstimateEntry>,
    highlight: RefCell<HighlightCache>,
    source_cards: RefCell<super::media_card::SourceCardCache>,
    math: RefCell<crate::media::math::MathCache>,
    diagram: RefCell<crate::media::diagram::DiagramCache>,
    images: RefCell<crate::media::image::ImageCache>,
    window_key: Option<WindowKey>,
    window_laid: Option<LaidDoc>,
    skeleton_key: Option<SkeletonKey>,
    skeleton_rows: Vec<SkeletonRow>,
    window_meta: Option<DocMeta>,
    media_revision: u64,
    pub last_hits: usize,
    pub last_misses: usize,
    pub last_estimated: usize,
}

impl Default for LayoutCache {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            estimates: HashMap::new(),
            highlight: RefCell::new(HighlightCache::default()),
            source_cards: RefCell::new(super::media_card::SourceCardCache::default()),
            math: RefCell::new(crate::media::math::MathCache::default()),
            diagram: RefCell::new(crate::media::diagram::DiagramCache::default()),
            images: RefCell::new(crate::media::image::ImageCache::default()),
            window_key: None,
            window_laid: None,
            skeleton_key: None,
            skeleton_rows: Vec::new(),
            window_meta: None,
            media_revision: 0,
            last_hits: 0,
            last_misses: 0,
            last_estimated: 0,
        }
    }
}

impl LayoutCache {
    /// 清空块缓存（媒体注入/文档目录或缩放变化后由宿主调用）。
    pub fn clear(&mut self) {
        self.entries.clear();
        self.source_cards.borrow_mut().clear();
        self.estimates.clear();
        self.window_key = None;
        self.window_laid = None;
        self.skeleton_key = None;
        self.window_meta = None;
        self.skeleton_rows.clear();
        self.media_revision = self.media_revision.wrapping_add(1);
    }

    /// 清空全部缓存（块 + 公式 + 图表 + 图片 + 远程会话）。
    pub fn clear_all(&mut self) {
        self.clear();
        self.math.borrow_mut().clear();
        self.diagram.borrow_mut().clear();
        self.images.borrow_mut().clear();
    }

    /// 宽度/缩放变化：块缓存 + 公式/图表清空，图片当前代移入上一代。
    pub fn reset_for_width(&mut self) {
        self.clear();
        self.math.borrow_mut().clear();
        self.diagram.borrow_mut().clear();
        self.images.borrow_mut().reset_for_width();
    }

    /// 文档目录变化：本地图片两代解码作废 + 块缓存清空。
    pub fn set_base_path_changed(&mut self) {
        self.images.borrow_mut().clear_local();
        self.clear();
    }

    /// 浮层预览用行内公式布局（与基座共用同一公式缓存）。
    pub fn layout_math(
        &self,
        source: &str,
        display: bool,
        size: f32,
        color: crate::scene::Color,
        engine: &dyn TextEngine,
    ) -> Option<Rc<crate::media::math::MathBox>> {
        self.math
            .borrow_mut()
            .layout(source, display, size, color, engine)
    }

    /// 注入远程图片内容（审计 33·2）：升级时清块缓存重排返回 `true`；同宽度重复返回 `false`。
    pub fn set_remote_image(
        &mut self,
        url: String,
        content: Rc<crate::media::image::ImageContent>,
    ) -> bool {
        if self.images.borrow_mut().set_remote_image(url, content) {
            self.invalidate_blocks_keep_estimates();
            true
        } else {
            false
        }
    }

    /// 清空注入的远程图片（切文档/清文档时调用；审计 33·2）。
    pub fn clear_remote_images(&mut self) {
        self.images.borrow_mut().clear_remote();
        self.window_key = None;
        self.window_laid = None;
        self.skeleton_key = None;
        self.skeleton_rows.clear();
        self.window_meta = None;
        self.media_revision = self.media_revision.wrapping_add(1);
    }

    /// 延迟本地/data 图片解码（UI 帧只画占位并登记需求，后台线程解码后注入）。
    pub fn set_deferred_local_images(&mut self, defer: bool) {
        self.images.borrow_mut().set_deferred(defer);
        // 失效口径与 [`Self::apply_local_outcome`] 一致（审计 35 Nice）：保留离屏
        // 估算表，只失效已排块与窗口缓存；此前只清窗口键会让部分缓存带旧图片状态。
        self.invalidate_blocks_keep_estimates();
    }

    /// 注入后台解码好的本地/data 图片；只失效已排块与窗口缓存，保留离屏估算表。
    pub fn apply_local_outcome(
        &mut self,
        url: &str,
        max_px: u32,
        outcome: crate::media::image::LocalDecodeOutcome,
    ) -> bool {
        let changed = self
            .images
            .borrow_mut()
            .insert_local_outcome(url, max_px, outcome);
        if changed {
            self.invalidate_blocks_keep_estimates();
        }
        changed
    }

    /// 媒体注入后失效块缓存与窗口复用、保留估算高度表：下一帧只重排可见块。
    fn invalidate_blocks_keep_estimates(&mut self) {
        self.entries.clear();
        self.window_key = None;
        self.window_laid = None;
        self.skeleton_key = None;
        self.skeleton_rows.clear();
        self.window_meta = None;
        self.media_revision = self.media_revision.wrapping_add(1);
    }

    pub fn images(&self) -> &RefCell<crate::media::image::ImageCache> {
        &self.images
    }

    pub fn math_cache(&self) -> &RefCell<crate::media::math::MathCache> {
        &self.math
    }

    pub fn diagram_cache(&self) -> &RefCell<crate::media::diagram::DiagramCache> {
        &self.diagram
    }

    /// 整篇/窗口化排版：`viewport=None` 全部实排；`Some((v0, v1))` 时视口外未命中块估算占位。
    pub fn layout(
        &mut self,
        doc: &RichDoc,
        env: &LayoutEnv<'_>,
        viewport: Option<(f32, f32)>,
        ui: &UiState,
    ) -> LaidDoc {
        let width = env.width.max(1.0);
        let display_key = DisplayKey::new(width, env.style, env.options);
        let doc_sig = doc_signature(doc);
        let ui_sig = ui_signature(ui);
        let base_path = env.base_path.map(Path::to_path_buf);
        let scale_bits = env.scale_factor.to_bits();
        let window_key = viewport.map(|(v0, v1)| WindowKey {
            display: display_key.clone(),
            viewport: Some((v0.to_bits(), v1.to_bits())),
            doc: doc_sig,
            ui: ui_sig,
            base_path: base_path.clone(),
            scale_bits,
            media_revision: self.media_revision,
        });
        if let (Some(key), Some(laid)) = (&window_key, &self.window_laid)
            && self.window_key.as_ref() == Some(key)
        {
            let laid = laid.clone();
            self.record_window_hit(&laid);
            return laid;
        }
        // 视口滚动（文档/风格/交互/媒体未变）：复用块级骨架，只实排新进入视口的块。
        if let (Some((v0, v1)), Some(key)) = (viewport, window_key.clone())
            && let Some(laid) = self.try_scroll_layout(doc, env, ui, (v0, v1), key)
        {
            return laid;
        }
        self.last_hits = 0;
        self.last_misses = 0;
        self.last_estimated = 0;
        let meta: DocMeta = doc_meta(doc);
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
            width,
            options: env.options,
            meta: &meta,
            highlight: &self.highlight,
            source_cards: &self.source_cards,
            base_path: env.base_path,
            scale_factor: env.scale_factor,
            ui,
            source: doc.source.as_str(),
        };
        let mut blocks: Vec<Rc<LaidBlock>> = Vec::new();
        let mut tops: Vec<f32> = Vec::new();
        let mut sources: Vec<usize> = Vec::new();
        let mut estimated: Vec<bool> = Vec::new();
        let mut rows: Vec<SkeletonRow> = Vec::with_capacity(doc.blocks.len());
        let mut used: HashSet<BlockCacheKey> = HashSet::new();
        // 编辑页与阅读页共用同一排版坐标（chrome 环外溢由 page.top 容纳，不加编辑态顶留）。
        let mut running_y = 0.0f32;
        let mut previous_after = 0.0f32;
        let mut visible_index = 0usize;
        let mut align_stack: Vec<(String, Option<crate::semantic::Align>)> = Vec::new();
        for (index, block) in doc.blocks.iter().enumerate() {
            let inherited = step_align(block, &mut align_stack);
            let core_align = match inherited {
                Some(crate::semantic::Align::Center) => Align::Center,
                Some(crate::semantic::Align::Right) => Align::Right,
                _ => Align::Left,
            };
            let block_env = BlockEnv::top(index, env.options, core_align);
            let key = BlockCacheKey {
                // origin_hash 随内容维护（不变量测试保证与 semantic_hash 一致），长文档不再重复哈希。
                content: block.origin_hash,
                env: env_hash(block_env),
                width_bits: width.to_bits(),
                dark: env.style.colors.is_dark,
                body_size_bits: env.style.typo.body.size.to_bits(),
                line_height_bits: env.style.typo.body.line_height.to_bits(),
                still: env.style.still,
                strike: env.style.strike,
                options: env.options,
                align: align_code(core_align),
                ui: ui.of(block.id),
            };
            let cached = self
                .entries
                .get(&key)
                .map(|entry| (Rc::clone(&entry.laid), entry.before, entry.after));
            if let Some((laid, before, after)) = cached {
                self.last_hits += 1;
                rows.push(SkeletonRow {
                    key: key.clone(),
                    block_env,
                    inherited,
                    index,
                    before,
                    after,
                });
                used.insert(key);
                let gap = if visible_index == 0 {
                    0.0
                } else {
                    previous_after.max(before)
                };
                let top = running_y + gap;
                tops.push(top);
                sources.push(index);
                estimated.push(false);
                running_y = top + laid.height;
                blocks.push(laid);
                previous_after = after;
                visible_index += 1;
                continue;
            }
            let estimate_cached = if viewport.is_some() {
                self.estimates
                    .get(&key)
                    .map(|entry| (entry.before, entry.after, entry.height))
            } else {
                None
            };
            let mut group: Option<LayoutGroup> = None;
            if estimate_cached.is_none() {
                let normalized = normalize_group(
                    block,
                    &meta,
                    inherited,
                    env.style.colors.is_dark,
                    env.options.editing,
                );
                let only_definitions = !normalized.blocks.is_empty()
                    && normalized
                        .blocks
                        .iter()
                        .all(|laid| matches!(laid.family, LayoutFamily::Definition { .. }));
                if only_definitions && !env.options.editing {
                    continue;
                }
                group = Some(normalized);
            }
            let (before, after, estimate) = if let Some((before, after, height)) = estimate_cached {
                (before, after, Some(height))
            } else {
                let normalized = group.as_ref().expect("group normalized");
                let (before, after) = block_spacing(normalized, index, &env.style.typo);
                let height =
                    viewport.map(|_| estimate_group(normalized, index, &env.style.typo, width));
                if let Some(height) = height {
                    self.estimates.insert(
                        key.clone(),
                        EstimateEntry {
                            height,
                            before,
                            after,
                            placeholder: None,
                        },
                    );
                }
                (before, after, height)
            };
            let gap = if visible_index == 0 {
                0.0
            } else {
                previous_after.max(before)
            };
            let top = running_y + gap;
            let mut is_estimated = false;
            let laid = if let Some((v0, v1)) = viewport {
                let estimate = estimate.unwrap_or_else(|| {
                    group
                        .as_ref()
                        .map(|normalized| estimate_group(normalized, index, &env.style.typo, width))
                        .unwrap_or(0.0)
                });
                let visible = top + estimate >= v0 - WINDOW_OVERSCAN && top <= v1 + WINDOW_OVERSCAN;
                if !visible {
                    self.last_estimated += 1;
                    is_estimated = true;
                    placeholder_for(&mut self.estimates, &key, block.id, estimate)
                } else {
                    self.last_misses += 1;
                    let normalized = group.take().unwrap_or_else(|| {
                        normalize_group(
                            block,
                            &meta,
                            inherited,
                            env.style.colors.is_dark,
                            env.options.editing,
                        )
                    });
                    let laid = Rc::new(layout_group_top(&ctx, &normalized, block_env));
                    self.entries.insert(
                        key.clone(),
                        CachedBlock {
                            laid: Rc::clone(&laid),
                            before,
                            after,
                        },
                    );
                    // 实排高度回写估算表，避免重宽/媒体注入后滚动高度反复跳变（审计 27·3）
                    self.estimates.insert(
                        key.clone(),
                        EstimateEntry {
                            height: laid.height,
                            before,
                            after,
                            placeholder: None,
                        },
                    );
                    used.insert(key.clone());
                    laid
                }
            } else {
                self.last_misses += 1;
                let normalized = group.take().expect("group normalized");
                let laid = Rc::new(layout_group_top(&ctx, &normalized, block_env));
                self.entries.insert(
                    key.clone(),
                    CachedBlock {
                        laid: Rc::clone(&laid),
                        before,
                        after,
                    },
                );
                self.estimates.insert(
                    key.clone(),
                    EstimateEntry {
                        height: laid.height,
                        before,
                        after,
                        placeholder: None,
                    },
                );
                used.insert(key.clone());
                laid
            };
            tops.push(top);
            sources.push(index);
            estimated.push(is_estimated);
            running_y = top + laid.height;
            blocks.push(laid);
            rows.push(SkeletonRow {
                key: key.clone(),
                block_env,
                inherited,
                index,
                before,
                after,
            });
            previous_after = after;
            visible_index += 1;
        }
        if self.entries.len() > CACHE_LIMIT {
            self.entries.retain(|key, _| used.contains(key));
        }
        if self.estimates.len() > CACHE_LIMIT * 2 {
            self.estimates.clear();
        }
        let mut laid = LaidDoc {
            blocks,
            tops,
            sources,
            estimated,
            total_height: running_y,
            key: display_key.clone(),
        };
        if let Some(key) = window_key {
            self.skeleton_key = Some(SkeletonKey {
                display: display_key,
                doc: doc_sig,
                ui: ui_sig,
                base_path,
                scale_bits,
                media_revision: self.media_revision,
            });
            self.skeleton_rows = rows;
            self.window_meta = Some(meta);
            if let Some((v0, v1)) = viewport {
                self.reclaim_far_blocks(&mut laid, (v0, v1));
            }
            self.window_laid = Some(laid.clone());
            self.window_key = Some(key);
        }
        laid
    }
}

fn placeholder_for(
    estimates: &mut HashMap<BlockCacheKey, EstimateEntry>,
    key: &BlockCacheKey,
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
        chrome: Vec::new(),
        text: String::new(),
        spans: Vec::new(),
        lines: Vec::new(),
        leaves: Vec::new(),
        anchors: Vec::new(),
        scrolls: Vec::new(),
        media_requests: Vec::new(),
    }
}
