//! 块级排版缓存、局部重排、窗口化与离屏降级（Phase-12 W1）。
//!
//! 缓存键 =（顶层块内容哈希 + 块环境 + 列宽 + 显示条件）；未变块复用旧 `LaidBlock`，
//! 变化的块只重排自身，`tops` 前缀和每次按高度表重算（下方块仅平移）。
//! 大文档窗口化：视口外的未命中块以估算高度占位（保留块身份与高度），进入视口再实排；
//! 已排块保留 `Rc` 供稳定帧/滚动帧直接复用。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use aimio_richtext::meta::{DocMeta, doc_meta};
use aimio_richtext::{Block, BlockKind, InlineObject, RichDoc, semantic_hash};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::typography::Typography;

use super::cache_estimate::estimate_block;
use super::layout::{BlockEnv, Ctx, block_spacing, layout_block_top, wrap_path};
use super::types::{BlockUiState, DisplayKey, DisplayOptions, LaidBlock, LaidDoc, UiState};

const CACHE_LIMIT: usize = 4096;
const WINDOW_OVERSCAN: f32 = 800.0;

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

fn align_code(align: cpui::Align) -> u8 {
    match align {
        cpui::Align::Start => 0,
        cpui::Align::Center => 1,
        cpui::Align::End => 2,
        _ => 3,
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

/// 基座排版缓存与统计（跨帧保留；覆盖层不持有第二份高度表）。
pub(crate) struct LayoutCache {
    entries: HashMap<BlockCacheKey, Rc<LaidBlock>>,
    math: RefCell<crate::preview::math::MathCache>,
    html: RefCell<crate::preview::html::HtmlCache>,
    mermaid: RefCell<crate::preview::mermaid::MermaidCache>,
    highlight: RefCell<crate::preview::highlight::HighlightCache>,
    base_path: Option<std::path::PathBuf>,
    scale_factor: f32,
    images: RefCell<super::types::LayoutImageCache>,
    remote: RefCell<super::types::LayoutRemoteCache>,
    remote_wanted: RefCell<Vec<(String, u32)>>,
    pub(crate) last_hits: usize,
    pub(crate) last_misses: usize,
    pub(crate) last_estimated: usize,
}

impl Default for LayoutCache {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            math: RefCell::new(Default::default()),
            html: RefCell::new(Default::default()),
            mermaid: RefCell::new(Default::default()),
            highlight: RefCell::new(Default::default()),
            base_path: None,
            scale_factor: 1.0,
            images: RefCell::new(HashMap::new()),
            remote: RefCell::new(HashMap::new()),
            remote_wanted: RefCell::new(Vec::new()),
            last_hits: 0,
            last_misses: 0,
            last_estimated: 0,
        }
    }
}

impl LayoutCache {
    /// 设置图片相对路径解析的文档目录（阅读/缩略图宿主的文档路径）。
    pub(crate) fn set_base_path(&mut self, base: Option<std::path::PathBuf>) {
        if self.base_path != base {
            self.base_path = base;
            self.images.borrow_mut().clear();
            self.entries.clear();
        }
    }

    /// 本轮排版遇到的远程图片需求（url, 解码像素宽）。
    pub(crate) fn remote_wanted(&self) -> Vec<(String, u32)> {
        self.remote_wanted.borrow().clone()
    }

    /// 注入远程图片内容；首次出现时清块缓存以便下帧按真实尺寸重排。
    pub(crate) fn set_remote_image(
        &mut self,
        url: String,
        content: Rc<crate::preview::md_image::ImageContent>,
    ) -> bool {
        if self.remote.borrow().contains_key(&url) {
            return false;
        }
        self.remote.borrow_mut().insert(url, content);
        self.entries.clear();
        true
    }

    /// 设置显示缩放因子（图片解码上限按物理像素换算；默认 1.0）。
    pub(crate) fn set_scale_factor(&mut self, scale: f32) {
        let scale = scale.max(0.1);
        if (self.scale_factor - scale).abs() > f32::EPSILON {
            self.scale_factor = scale;
            self.entries.clear();
        }
    }

    /// 整篇排版（所有块实排，未变块命中缓存）。
    pub(crate) fn layout(
        &mut self,
        doc: &RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
    ) -> LaidDoc {
        let ui = UiState::default();
        self.layout_inner(doc, style, fonts, width, options, None, &ui)
    }

    /// 带覆盖层交互状态（悬停/复制/折行/frontmatter 展开）的整篇排版。
    pub(crate) fn layout_with_ui(
        &mut self,
        doc: &RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        ui: &UiState,
    ) -> LaidDoc {
        self.layout_inner(doc, style, fonts, width, options, None, ui)
    }

    /// 窗口化排版：视口（含上下余量）外的未命中块用估算高度占位，进入视口再实排。
    pub(crate) fn layout_windowed(
        &mut self,
        doc: &RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        viewport: (f32, f32),
    ) -> LaidDoc {
        let ui = UiState::default();
        self.layout_inner(doc, style, fonts, width, options, Some(viewport), &ui)
    }

    /// 带交互状态的窗口化排版（阅读页主入口）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn layout_windowed_with_ui(
        &mut self,
        doc: &RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        viewport: (f32, f32),
        ui: &UiState,
    ) -> LaidDoc {
        self.layout_inner(doc, style, fonts, width, options, Some(viewport), ui)
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_inner(
        &mut self,
        doc: &RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        viewport: Option<(f32, f32)>,
        ui: &UiState,
    ) -> LaidDoc {
        self.last_hits = 0;
        self.last_misses = 0;
        self.last_estimated = 0;
        self.remote_wanted.borrow_mut().clear();
        let width = width.max(1.0);
        let meta: DocMeta = doc_meta(doc);
        let ctx = Ctx {
            style,
            fonts,
            width,
            options,
            meta: &meta,
            math: &self.math,
            html: &self.html,
            mermaid: &self.mermaid,
            highlight: &self.highlight,
            base_path: self.base_path.as_deref(),
            scale_factor: self.scale_factor,
            images: &self.images,
            remote: &self.remote,
            remote_wanted: &self.remote_wanted,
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
        let mut align_stack: Vec<(String, Option<cpui::Align>)> = Vec::new();
        let mut current_align = cpui::Align::Start;
        for (index, block) in doc.blocks.iter().enumerate() {
            if matches!(block.kind, BlockKind::Definition { .. }) {
                continue;
            }
            if let BlockKind::HtmlBlock { raw } = &block.kind {
                current_align = crate::preview::html::track_align(raw, &mut align_stack);
            }
            let (before, after) = block_spacing(block, index, &style.typo);
            let gap = if visible_index == 0 {
                0.0
            } else {
                previous_after.max(before)
            };
            let top = running_y + gap;
            let env = BlockEnv::top(index, options, current_align);
            let key = BlockCacheKey {
                content: semantic_hash(block),
                env: env_hash(env),
                width_bits: width.to_bits(),
                dark: style.colors.is_dark,
                body_size_bits: style.typo.body.size.to_bits(),
                line_height_bits: style.typo.body.line_height.to_bits(),
                still: style.still,
                strike: style.strike,
                options,
                align: align_code(current_align),
                ui: ui.of(block.id),
            };
            let mut is_estimated = false;
            let laid = if let Some(cached) = self.entries.get(&key) {
                self.last_hits += 1;
                used.insert(key);
                Rc::clone(cached)
            } else if let Some((v0, v1)) = viewport {
                let estimate = estimate_block(block, index, &style.typo, width, options);
                let visible = top + estimate >= v0 - WINDOW_OVERSCAN && top <= v1 + WINDOW_OVERSCAN;
                if !visible {
                    self.last_estimated += 1;
                    is_estimated = true;
                    Rc::new(placeholder(block, estimate))
                } else {
                    self.last_misses += 1;
                    let laid = Rc::new(layout_block_top(&ctx, block, env));
                    self.entries.insert(key, Rc::clone(&laid));
                    used.insert(key);
                    laid
                }
            } else {
                self.last_misses += 1;
                let laid = Rc::new(layout_block_top(&ctx, block, env));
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
            key: DisplayKey::new(width, style, options),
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
