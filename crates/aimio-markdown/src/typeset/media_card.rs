//! 统一媒体域 chrome 几何与源码卡（Phase-22）：
//! 所有媒体（公式 / 图表 / 全部图片语法）登记 `MediaSlot`，按钮几何在排版期一次算好；
//! 悬停显隐与悬停色由场景命中 + app 覆盖层按瞬时状态消费，不触发布局重排。

use std::hash::{Hash, Hasher};

use crate::document::PlacePath;
use crate::scene::{Align, FontSpec as Font, IconName, Rect};
use crate::semantic::LinkTarget;
use crate::semantic::image::ImageNode;

use super::inline_flat::{synthetic_highlighted_at, synthetic_text};
use super::layout::{BuiltBlock, Ctx, append_inline_impl};
pub(super) use super::source_card::SourceCardCache;
use super::source_card::{CachedSourceCard, perf_key_tail, shift_item_y};
use super::types::{ActionKind, BlockUiState, Item, MediaButton, MediaKind, MediaLink, MediaSlot};

pub(super) const BTN: f32 = 24.0;
pub(super) const BTN_RADIUS: f32 = 6.0;
pub(super) const ICON: f32 = 16.0;
pub(super) const BTN_GAP: f32 = 4.0;
/// 焦点环 / 按钮组外扩与编辑态文档顶留白（同一 z 尺度）。
pub(super) const RING_PAD: f32 = 8.0;
/// 公式 / 图表焦点环上下外扩（z 尺度）：比源码卡间距 8z 少 6z，环底与卡顶留 6z 缝不叠边。
const FORMULA_RING_PAD: f32 = 2.0;
const CARD_GAP: f32 = 8.0;

pub(super) fn z(ctx: &Ctx<'_>) -> f32 {
    ctx.style.typo.z()
}

/// 图片外层链接（本地相对/绝对与网络链接一视同仁，非空即识别）。
pub(super) fn linked_url(image: &ImageNode) -> Option<&str> {
    match image.link.as_ref()? {
        LinkTarget::Url { url, .. } => {
            let trimmed = url.trim();
            (!trimmed.is_empty()).then_some(trimmed)
        }
        LinkTarget::Unresolved { .. } => None,
    }
}

/// 无模型映射的纯装饰文本（图片 alt 题注等；不参与可编辑光标映射）。
pub(super) fn plain_text(text: &str) -> Vec<super::inline_flat::FlatInline> {
    use crate::semantic::source::{InlineSource, SourcePiece};
    let mut atoms = synthetic_text(text);
    for atom in &mut atoms {
        atom.source = InlineSource::Text(vec![SourcePiece::even(text.len(), None)]);
    }
    atoms
}

#[derive(Default)]
pub(super) struct MediaSpec {
    pub kind: Option<MediaKind>,
    pub rect: Rect,
    pub chrome_rect: Rect,
    pub radius: f32,
    pub zoomable: bool,
    pub source: Option<String>,
    pub source_editable: bool,
    pub source_path: Option<PlacePath>,
    pub source_offset: usize,
    pub source_x: f32,
    pub source_width: f32,
    pub link: Option<MediaLink>,
}

impl MediaSpec {
    pub(super) fn new(kind: MediaKind, rect: Rect, chrome_rect: Rect, radius: f32) -> Self {
        Self {
            kind: Some(kind),
            rect,
            chrome_rect,
            radius,
            ..Default::default()
        }
    }

    pub(super) fn source(
        mut self,
        text: String,
        editable: bool,
        path: PlacePath,
        offset: usize,
        x: f32,
        width: f32,
    ) -> Self {
        self.source = Some(text);
        self.source_editable = editable;
        self.source_path = Some(path);
        self.source_offset = offset;
        self.source_x = x;
        self.source_width = width;
        self
    }
}

fn union_rect(a: Rect, b: Rect) -> Rect {
    let x0 = a.x.min(b.x);
    let y0 = a.y.min(b.y);
    let x1 = (a.x + a.width).max(b.x + b.width);
    let y1 = (a.y + a.height).max(b.y + b.height);
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// 登记一个媒体槽（唯一入口：公式 / 图表 / 全部图片语法共用）。
pub(super) fn register_media(ctx: &Ctx<'_>, out: &mut BuiltBlock, spec: MediaSpec) {
    let z = z(ctx);
    let pad = FORMULA_RING_PAD * z;
    // 公式 / 图表焦点环水平贴合内容列宽、上下外扩 2z（与源码卡顶留 6z 缝防叠边变粗）；
    // 图片 / 徽标焦点环贴合媒体本体（不外扩）。
    let ring_rect = match spec.kind {
        Some(MediaKind::Math | MediaKind::Mermaid) => Rect::new(
            spec.chrome_rect.x,
            spec.chrome_rect.y - pad,
            spec.chrome_rect.width,
            spec.chrome_rect.height + pad * 2.0,
        ),
        _ => spec.chrome_rect,
    };
    let hit_rect = union_rect(spec.rect, ring_rect);
    out.media.push(MediaSlot {
        kind: spec.kind.unwrap_or(MediaKind::Image),
        rect: spec.rect,
        chrome_rect: spec.chrome_rect,
        hit_rect,
        ring_rect,
        // 环圆角跟随媒体自身圆角（图片 = 图片圆角；公式 / 图表 = 8z），贴合不露角。
        ring_radius: spec.radius,
        buttons: Vec::new(),
        zoomable: spec.zoomable,
        source: spec.source,
        source_editable: spec.source_editable,
        source_path: spec.source_path,
        source_offset: spec.source_offset,
        source_x: spec.source_x,
        source_width: spec.source_width,
        link: spec.link,
    });
}

/// 按钮组（按传入顺序从左到右排）：放得下时靠右上内缩 `inset`；
/// 小图 / 徽标放不下时水平 / 垂直居中，避免外溢叠到相邻媒体项造成悬停串项。
fn button_rects(anchor: Rect, count: usize, inset: f32) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let total = count as f32 * BTN + (count - 1) as f32 * BTN_GAP;
    let start = if anchor.width >= total + inset * 2.0 {
        anchor.x + anchor.width - inset - total
    } else {
        // 窄徽标居中不向左溢出压到邻字/邻槽（放不下时贴左缘）。
        anchor.x + ((anchor.width - total) * 0.5).max(0.0)
    };
    let top = if anchor.height >= BTN + inset * 2.0 {
        anchor.y + inset
    } else {
        anchor.y + ((anchor.height - BTN) * 0.5).max(0.0)
    };
    (0..count)
        .map(|i| Rect::new(start + i as f32 * (BTN + BTN_GAP), top, BTN, BTN))
        .collect()
}

/// HTML 块级源码按钮（纯图标，悬停显隐）：展开/切换/收起块级源码卡。
/// HTML 表格已有表外复制图标时，源码按钮在复制图标正下方同列堆叠（表右上边外）。
fn push_block_source_chrome(ctx: &Ctx<'_>, out: &mut BuiltBlock, height: f32) {
    let z = z(ctx);
    let colors = ctx.style.colors;
    let open = ctx.display.is_expanded(out.id);
    let table_copy = out
        .chrome
        .iter()
        .find(|chrome| chrome.kind == ActionKind::TableCopy)
        .map(|chrome| chrome.rect);
    // 非表格 HTML 块仍贴内容列右缘；单行文本块放不下时垂直居中。
    let (x, y) = match table_copy {
        Some(copy) => (copy.x, copy.y + copy.height + BTN_GAP),
        None => {
            let x = (ctx.width - BTN - 4.0 * z).max(0.0);
            let y = if height >= BTN + 8.0 * z {
                4.0 * z
            } else {
                ((height - BTN) * 0.5).max(0.0)
            };
            (x, y)
        }
    };
    let inset = (BTN - ICON) * 0.5;
    out.chrome.push(super::types::BlockChrome {
        kind: ActionKind::MediaSourceToggle,
        rect: Rect::new(x, y, BTN, BTN),
        radius: BTN_RADIUS,
        icon: if open {
            IconName::Close
        } else {
            IconName::AngleBrackets
        },
        icon_rect: Rect::new(x + inset, y + inset, ICON, ICON),
        text: String::new(),
        text_x: 0.0,
        baseline_y: 0.0,
        font: Font::chrome(ctx.style.typo.code.pill_font),
        // 块级按钮可能压在图片/媒体上：底色取不透明 token，避免图形透出。
        fill: Some(colors.code_fill),
        hover_fill: Some(colors.code_border_hover),
        ink: colors.code_header_ink,
        visible: false,
        hover_only: false,
        payload: String::new(),
    });
}

/// 每块排版收尾：为全部媒体槽预计算按钮几何 / 命中盒；源码卡统一由 `source_box::layout_block_source` 追加。
pub(super) fn finish_block_chrome(ctx: &Ctx<'_>, out: &mut BuiltBlock, height: f32) -> f32 {
    let has_block_source = out.block_source.is_some();
    if out.media.is_empty() && !has_block_source {
        return height;
    }
    let z = z(ctx);
    if has_block_source {
        push_block_source_chrome(ctx, out, height);
    }
    for slot in &mut out.media {
        // Mermaid 归代码家族卡片：放大/源码按钮统一在顶栏。
        if slot.kind == MediaKind::Mermaid {
            continue;
        }
        // 统一块级源码卡：HTML 组由块级按钮承担，槽级不再重复源码按钮；
        // 其它媒体槽保留源码按钮，点击仍切换整个块的统一源码卡。
        let has_source = slot.source.is_some() && !has_block_source;
        let mut kinds = Vec::new();
        if slot.zoomable {
            kinds.push(ActionKind::MediaZoom);
        }
        if has_source {
            kinds.push(ActionKind::MediaSourceToggle);
        }
        let rects = button_rects(slot.chrome_rect, kinds.len(), RING_PAD * z);
        let buttons: Vec<MediaButton> = kinds
            .into_iter()
            .zip(rects)
            .map(|(kind, rect)| MediaButton { kind, rect })
            .collect();
        let mut hit_rect = slot.hit_rect;
        for button in &buttons {
            hit_rect = union_rect(hit_rect, button.rect);
        }
        slot.buttons = buttons;
        slot.hit_rect = hit_rect;
    }
    height
}

pub(super) fn item_bottom(item: &Item) -> f32 {
    match item {
        Item::Text {
            baseline_y, font, ..
        } => *baseline_y + font.size * 0.32,
        Item::Fill { rect, .. }
        | Item::FillCorners { rect, .. }
        | Item::Border { rect, .. }
        | Item::Link { rect, .. }
        | Item::Task { rect, .. }
        | Item::Checkbox { rect, .. }
        | Item::Icon { rect, .. }
        | Item::NativeIcon { rect, .. }
        | Item::Label { rect, .. }
        | Item::A11yImage { rect, .. }
        | Item::Action { rect, .. } => rect.y + rect.height,
        Item::Math {
            baseline_y, rect, ..
        } => (*baseline_y + rect.height * 0.5).max(rect.y + rect.height),
        Item::Mermaid { y, vector, .. } => *y + vector.height,
        Item::Image { rect, .. } => rect.y + rect.height,
        Item::Ring { center, radius, .. } => center.1 + radius,
    }
}

/// 登记源码卡头图标按钮（几何/配色在排版期算好，悬停显隐与底色由场景瞬时消费）。
#[allow(clippy::too_many_arguments)]
fn push_source_button(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    rect: Rect,
    kind: ActionKind,
    icon: IconName,
    copied: bool,
    payload: String,
) {
    let colors = ctx.style.colors;
    let (fill, ink, hover_fill) = if copied {
        (colors.code_copied_fill, colors.code_copied_ink, None)
    } else {
        (
            colors.code_pill_fill,
            colors.code_header_ink,
            Some(colors.code_pill_hover),
        )
    };
    let inset = ((rect.width - ICON) * 0.5).max(0.0);
    let top = ((rect.height - ICON) * 0.5).max(0.0);
    out.chrome.push(super::types::BlockChrome {
        kind,
        rect,
        radius: BTN_RADIUS,
        icon,
        icon_rect: Rect::new(rect.x + inset, rect.y + top, ICON, ICON),
        text: String::new(),
        text_x: 0.0,
        baseline_y: 0.0,
        font: Font::chrome(ctx.style.typo.code.pill_font),
        fill: Some(fill),
        hover_fill,
        ink,
        visible: true,
        hover_only: false,
        payload,
    });
}

/// 统一块级源码卡：高度随源码行数自适应；复制 / 关闭按钮位于右上角与首行源码同行，
/// 首行正文让出按钮列，换行后恢复全宽。`open` 为展开进度（0..=1000）；动画中间帧
/// 只画可见高度内的背景/文本（不产生编辑映射/命中/可用按钮）。返回可见卡高。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_source_card(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    language: Option<&'static crate::render::highlight::Language>,
    base_offset: usize,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    ui: &BlockUiState,
    first_line: Option<usize>,
    open: u16,
) -> f32 {
    let spec = &ctx.style.typo.code;
    let colors = ctx.style.colors;
    let z = z(ctx);
    let card_w = width.max(40.0);
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let radius = spec.fallback_radius;
    // 右上角按钮组固定：首行正文在复制钮左侧 8z 处换行，后续行用满卡宽（可延伸到按钮下方）。
    let close_x = origin_x + card_w - 4.0 * z - BTN;
    let copy_x = close_x - BTN_GAP - BTN;
    let gutter =
        super::source_card::gutter_width(ctx.engine, Font::source(spec.size), first_line, source);
    let text_x = origin_x + pad_x + gutter;
    let full_w = (card_w - pad_x * 2.0 - gutter).max(1.0);
    let first_w = (copy_x - 8.0 * z - text_x).max(1.0);
    // 静态正文按内容键缓存（以 y=0 排版）；动画帧只克隆、裁剪与平移，不重排文本/重高亮。
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    out.id.hash(&mut hasher);
    base_offset.hash(&mut hasher);
    origin_x.to_bits().hash(&mut hasher);
    card_w.to_bits().hash(&mut hasher);
    first_w.to_bits().hash(&mut hasher);
    first_line.hash(&mut hasher);
    spec.size.to_bits().hash(&mut hasher);
    spec.line_height.to_bits().hash(&mut hasher);
    colors.code_text.r.to_bits().hash(&mut hasher);
    colors.code_text.g.to_bits().hash(&mut hasher);
    colors.code_text.b.to_bits().hash(&mut hasher);
    ctx.style.colors.is_dark.hash(&mut hasher);
    language.map(|language| language.id).hash(&mut hasher);
    source.hash(&mut hasher);
    perf_key_tail(ctx, &mut hasher);
    let key = hasher.finish();
    let cached = ctx.source_cards.borrow().entries.get(&key).cloned();
    let cached = match cached {
        Some(cached) => cached,
        None => {
            let mut temp = BuiltBlock::new(out.id);
            let mut atoms = synthetic_highlighted_at(
                source,
                base_offset,
                language,
                &colors.syntax,
                colors.code_text,
            );
            // 统一源码卡编辑走 `SourceCardMap` 直接映射源码字节，不再伪装成模型 DocPos。
            for atom in &mut atoms {
                atom.source = crate::semantic::source::InlineSource::Synthetic;
            }
            let laid = append_inline_impl(
                ctx,
                &mut temp,
                path,
                &atoms,
                Font::source(spec.size),
                spec.size,
                colors.code_text,
                spec.line_height,
                text_x,
                pad_y,
                full_w,
                Some(first_w),
                false,
                Align::Left,
                None,
                None,
            );
            super::source_card::push_line_numbers(
                &mut temp,
                ctx.engine,
                Font::source(spec.size),
                colors.caption,
                text_x,
                first_line,
                source,
            );
            let content_h = laid.height;
            let full_h = (pad_y * 2.0 + content_h).max(BTN + RING_PAD * z);
            let btn_top = (pad_y + (spec.line_height - BTN) * 0.5)
                .clamp(2.0 * z, (full_h - BTN - 2.0 * z).max(2.0 * z));
            let built = CachedSourceCard {
                temp,
                full_h,
                btn_top,
            };
            let _ = content_h;
            let mut cache = ctx.source_cards.borrow_mut();
            if cache.entries.len() >= 32 {
                cache.entries.clear();
            }
            cache.entries.insert(key, built.clone());
            built
        }
    };
    let full_h = cached.full_h;
    let open = open.min(1000);
    let animated = open < 1000;
    let visible_h = if animated {
        full_h * (open as f32 / 1000.0)
    } else {
        full_h
    };
    let btn_y = origin_y + cached.btn_top;
    let copy_rect = Rect::new(copy_x, btn_y, BTN, BTN);
    let close_rect = Rect::new(close_x, btn_y, BTN, BTN);
    out.items.push(Item::Fill {
        rect: Rect::new(origin_x, origin_y, card_w, visible_h),
        color: colors.code_fill,
        radius,
    });
    let active = ui.source_active;
    out.items.push(Item::Border {
        rect: Rect::new(origin_x, origin_y, card_w, visible_h),
        color: if active {
            ctx.style.ui_accent
        } else {
            colors.code_border
        },
        width: if active { 1.0 } else { spec.border },
        radius: if animated {
            radius.min(visible_h * 0.5)
        } else {
            radius
        },
        inside: true,
    });
    // 动画帧卡面还不够高时不放头部按钮，避免图标溢出卡面。
    if btn_y + BTN <= origin_y + visible_h + 0.5 {
        let (copy_icon, copied) = if ui.copied {
            (IconName::Check, true)
        } else {
            (IconName::Copy, false)
        };
        push_source_button(
            ctx,
            out,
            copy_rect,
            ActionKind::MediaSourceCopy,
            copy_icon,
            copied,
            source.to_owned(),
        );
        push_source_button(
            ctx,
            out,
            close_rect,
            ActionKind::MediaSourceClose,
            IconName::Close,
            false,
            String::new(),
        );
    }
    if animated {
        // 展开/收叠动画帧：只画可见高度内的文本，不生成编辑映射/行/叶/命中。
        let visible_bottom = origin_y + visible_h;
        for item in &cached.temp.items {
            if item_bottom(item) <= visible_bottom + 0.5
                && !matches!(item, Item::Label { .. } | Item::Action { .. })
            {
                let mut item = item.clone();
                shift_item_y(&mut item, origin_y);
                out.items.push(item);
            }
        }
        return visible_h;
    }
    for item in &cached.temp.items {
        let mut item = item.clone();
        shift_item_y(&mut item, origin_y);
        out.items.push(item);
    }
    if !cached.temp.text.is_empty() {
        if !out.text.is_empty() {
            out.text.push('\n');
        }
        let base = out.text.len();
        out.text.push_str(&cached.temp.text);
        for span in &cached.temp.spans {
            let mut span = span.clone();
            span.range = span.range.start + base..span.range.end + base;
            out.spans.push(span);
        }
        for line in &cached.temp.lines {
            let mut line = line.clone();
            line.range = line.range.start + base..line.range.end + base;
            line.top += origin_y;
            line.baseline_y += origin_y;
            line.source_card = true;
            out.lines.push(line);
        }
        for leaf in &cached.temp.leaves {
            let mut leaf = leaf.clone();
            leaf.range = leaf.range.start + base..leaf.range.end + base;
            leaf.rect.y += origin_y;
            out.leaves.push(leaf);
        }
    }
    full_h
}

pub(super) fn source_gap(ctx: &Ctx<'_>) -> f32 {
    CARD_GAP * z(ctx)
}
