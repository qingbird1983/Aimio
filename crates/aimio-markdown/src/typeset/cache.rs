//! 块级排版缓存、局部重排、窗口化与离屏降级（L3 核心）。
//!
//! 缓存键 =（顶层块内容哈希 + 块环境 + 列宽 + 显示条件）；未变块复用旧 `LaidBlock`，
//! 变化的块只重排自身，`tops` 前缀和每次按高度表重算（下方块仅平移）。
//! 大文档窗口化：视口外的未命中块以估算高度占位（保留块身份与高度），进入视口再实排；
//! 已排块保留 `Rc` 供稳定帧/滚动帧直接复用。
//!
//! 文本测量/媒体（图片/公式/图表）/文案经端口注入；块缓存与高亮/HTML 缓存留在核心。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::rc::Rc;

use crate::document::meta::{DocMeta, doc_meta};
use crate::document::{Block, BlockKind, RichDoc, semantic_hash};
use crate::ports::{Localizer, MediaProvider, TextEngine};
use crate::render::highlight::HighlightCache;
use crate::scene::Align;

use super::cache_estimate::estimate_block;
use super::html;
use super::layout::{BlockEnv, Ctx, block_spacing, layout_block_top};
use super::style::RenderStyle;
use super::types::{BlockUiState, DisplayKey, DisplayOptions, LaidBlock, LaidDoc, UiState};

const CACHE_LIMIT: usize = 4096;
const WINDOW_OVERSCAN: f32 = 800.0;

/// 一次排版的输入（样式/端口/宽度/环境）；覆盖层交互状态与视口另行传入。
pub struct LayoutEnv<'a> {
    pub style: &'a RenderStyle,
    pub text: &'a dyn TextEngine,
    pub media: &'a dyn MediaProvider,
    pub localizer: &'a dyn Localizer,
    pub width: f32,
    pub options: DisplayOptions,
    pub base_path: Option<&'a Path>,
    pub scale_factor: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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

/// 核心块级排版缓存（跨帧保留；覆盖层不持有第二份高度表）。
pub struct LayoutCache {
    entries: HashMap<BlockCacheKey, Rc<LaidBlock>>,
    html: RefCell<html::HtmlCache>,
    highlight: RefCell<HighlightCache>,
    pub last_hits: usize,
    pub last_misses: usize,
    pub last_estimated: usize,
}

impl Default for LayoutCache {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            html: RefCell::new(html::HtmlCache::default()),
            highlight: RefCell::new(HighlightCache::default()),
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
    }

    /// 整篇/窗口化排版：`viewport=None` 全部实排；`Some((v0, v1))` 时视口外未命中块估算占位。
    pub fn layout(
        &mut self,
        doc: &RichDoc,
        env: &LayoutEnv<'_>,
        viewport: Option<(f32, f32)>,
        ui: &UiState,
    ) -> LaidDoc {
        self.last_hits = 0;
        self.last_misses = 0;
        self.last_estimated = 0;
        let width = env.width.max(1.0);
        let meta: DocMeta = doc_meta(doc);
        let ctx = Ctx {
            style: env.style,
            engine: env.text,
            media: env.media,
            localizer: env.localizer,
            width,
            options: env.options,
            meta: &meta,
            highlight: &self.highlight,
            html: &self.html,
            base_path: env.base_path,
            scale_factor: env.scale_factor,
            ui,
            source: doc.source.as_str(),
        };
        let mut blocks: Vec<Rc<LaidBlock>> = Vec::new();
        let mut tops: Vec<f32> = Vec::new();
        let mut sources: Vec<usize> = Vec::new();
        let mut estimated: Vec<bool> = Vec::new();
        let mut used: HashSet<BlockCacheKey> = HashSet::new();
        let mut running_y = 0.0f32;
        let mut previous_after = 0.0f32;
        let mut visible_index = 0usize;
        let mut align_stack: Vec<(String, Option<Align>)> = Vec::new();
        let mut current_align = Align::Left;
        for (index, block) in doc.blocks.iter().enumerate() {
            if matches!(block.kind, BlockKind::Definition { .. }) {
                continue;
            }
            if let BlockKind::HtmlBlock { raw } = &block.kind {
                current_align = html::track_align(raw, &mut align_stack);
            }
            let (before, after) = block_spacing(block, index, &env.style.typo);
            let gap = if visible_index == 0 {
                0.0
            } else {
                previous_after.max(before)
            };
            let top = running_y + gap;
            let block_env = BlockEnv::top(index, env.options, current_align);
            let key = BlockCacheKey {
                content: semantic_hash(block),
                env: env_hash(block_env),
                width_bits: width.to_bits(),
                dark: env.style.colors.is_dark,
                body_size_bits: env.style.typo.body.size.to_bits(),
                line_height_bits: env.style.typo.body.line_height.to_bits(),
                still: env.style.still,
                strike: env.style.strike,
                options: env.options,
                align: align_code(current_align),
                ui: ui.of(block.id),
            };
            let mut is_estimated = false;
            let laid = if let Some(cached) = self.entries.get(&key) {
                self.last_hits += 1;
                used.insert(key);
                Rc::clone(cached)
            } else if let Some((v0, v1)) = viewport {
                let estimate = estimate_block(block, index, &env.style.typo, width, env.options);
                let visible = top + estimate >= v0 - WINDOW_OVERSCAN && top <= v1 + WINDOW_OVERSCAN;
                if !visible {
                    self.last_estimated += 1;
                    is_estimated = true;
                    Rc::new(placeholder(block, estimate))
                } else {
                    self.last_misses += 1;
                    let laid = Rc::new(layout_block_top(&ctx, block, block_env));
                    self.entries.insert(key, Rc::clone(&laid));
                    used.insert(key);
                    laid
                }
            } else {
                self.last_misses += 1;
                let laid = Rc::new(layout_block_top(&ctx, block, block_env));
                self.entries.insert(key, Rc::clone(&laid));
                used.insert(key);
                laid
            };
            tops.push(top);
            sources.push(index);
            estimated.push(is_estimated);
            running_y = top + laid.height;
            blocks.push(laid);
            previous_after = after;
            visible_index += 1;
        }
        if self.entries.len() > CACHE_LIMIT {
            self.entries.retain(|key, _| used.contains(key));
        }
        LaidDoc {
            blocks,
            tops,
            sources,
            estimated,
            total_height: running_y,
            key: DisplayKey::new(width, env.style, env.options),
        }
    }
}

fn placeholder(block: &Block, height: f32) -> LaidBlock {
    LaidBlock {
        id: block.id,
        height: height.max(1.0),
        items: Vec::new(),
        text: String::new(),
        spans: Vec::new(),
        lines: Vec::new(),
        leaves: Vec::new(),
        anchors: Vec::new(),
        scrolls: Vec::new(),
    }
}
