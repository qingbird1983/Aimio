//! 阅读页统一基座覆盖层（Phase-12 W2）：基座排版/绘制 + 图片层 + 透明可访问节点 + 交互状态。

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

use aimio_richtext::{BlockId, BlockKind, RichDoc};
use cpui::Ui;

use crate::md_base::{self, DisplayOptions, LaidDoc};
use crate::preview::document_theme::ReadingStyle;
use crate::preview::footnote::FootnoteIndex;
use crate::preview::lightbox::Lightbox;
use crate::preview::md_image::gif::GifPlayer;
use crate::preview::md_view::{LinkClick, OutlineMap};

const COPY_FEEDBACK: Duration = Duration::from_millis(1500);
const OVERLAY_MARGIN: f32 = 240.0;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Selection {
    anchor: (BlockId, usize),
    caret: (BlockId, usize),
}

/// 阅读基座状态（挂在 `App.base_reading`；不含第二套高度表）。
pub(crate) struct ReadingBase {
    /// 内部回退开关（开发/测试用，不进用户配置）：false = 旧预览渲染。
    pub(crate) enabled: bool,
    cache: md_base::LayoutCache,
    /// 持久交互态：代码不折行 / frontmatter 展开 / 复制反馈 / 悬停块 / 选择。
    unwrapped: HashSet<BlockId>,
    frontmatter_open: HashSet<BlockId>,
    copied: HashMap<BlockId, Duration>,
    hover: Option<BlockId>,
    selection: Option<Selection>,
    dragging: bool,
    /// 上一帧排版与内容原点（窗口坐标），供悬停命中。
    last_layout: Option<LaidDoc>,
    last_origin: Option<(f32, f32)>,
    /// 远程图片在途需求（url → 解码像素宽）；就绪/失败后移除。
    remote_watch: HashMap<String, u32>,
    /// 横向滚动区偏移（块 → 逻辑像素）；下一帧作为基座排版输入并裁剪切项。
    scroll_x: HashMap<BlockId, i32>,
    /// 上一帧悬停的胶囊按钮（逐按钮底色进入基座缓存键）。
    action_hover: Option<(BlockId, md_base::ActionKind)>,
    /// 换文档后把代理滚动容器归零一次。
    scroll_reset: bool,
}

impl Default for ReadingBase {
    fn default() -> Self {
        Self {
            enabled: std::env::var_os("AIMIO_MD_LEGACY_PREVIEW").is_none(),
            cache: md_base::LayoutCache::default(),
            unwrapped: HashSet::new(),
            frontmatter_open: HashSet::new(),
            copied: HashMap::new(),
            hover: None,
            selection: None,
            dragging: false,
            last_layout: None,
            last_origin: None,
            remote_watch: HashMap::new(),
            scroll_x: HashMap::new(),
            action_hover: None,
            scroll_reset: false,
        }
    }
}

impl ReadingBase {
    /// 翻译行整行排版（Phase-12 W3）：全量排版并写入块缓存，返回该行 `LaidDoc`。
    pub(crate) fn layout_row(
        &mut self,
        base: &Path,
        scale: f32,
        rich: &RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
    ) -> LaidDoc {
        self.cache.set_base_path(Some(base.to_path_buf()));
        self.cache.set_scale_factor(scale);
        self.cache
            .layout(rich, style, fonts, width, DisplayOptions::default())
    }

    /// 文档换新 / 重解析落地：交互态与上一帧几何作废（块 ID 重新分配）。
    pub(crate) fn reset_doc(&mut self) {
        self.unwrapped.clear();
        self.frontmatter_open.clear();
        self.copied.clear();
        self.hover = None;
        self.selection = None;
        self.dragging = false;
        self.last_layout = None;
        self.last_origin = None;
        self.remote_watch.clear();
        self.scroll_x.clear();
        self.action_hover = None;
        self.scroll_reset = true;
    }
}

fn interactive_kind(kind: Option<&BlockKind>) -> bool {
    matches!(
        kind,
        Some(BlockKind::CodeBlock { .. } | BlockKind::Table { .. })
    )
}

fn word_range(text: &str, pos: usize) -> std::ops::Range<usize> {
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

/// 上一帧排版中的悬停块（仅代码/表格）。
fn hover_block(
    rich: &RichDoc,
    laid: &LaidDoc,
    origin: (f32, f32),
    pointer: (f32, f32),
    width: f32,
) -> Option<BlockId> {
    let x = pointer.0 - origin.0;
    let y = pointer.1 - origin.1;
    if x < 0.0 || x > width || y < 0.0 {
        return None;
    }
    for (index, block) in laid.blocks.iter().enumerate() {
        let top = *laid.tops.get(index)?;
        if y >= top && y <= top + block.height {
            let src = *laid.sources.get(index)?;
            let kind = rich.blocks.get(src).map(|b| &b.kind);
            return interactive_kind(kind).then_some(block.id);
        }
    }
    None
}

fn word_range_hit(laid: &LaidDoc, at: (BlockId, usize)) -> Option<(BlockId, usize, usize)> {
    let index = laid.blocks.iter().position(|b| b.id == at.0)?;
    let block = &laid.blocks[index];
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

fn leaf_range_hit(laid: &LaidDoc, at: (BlockId, usize)) -> Option<(BlockId, usize, usize)> {
    let index = laid.blocks.iter().position(|b| b.id == at.0)?;
    let block = &laid.blocks[index];
    for leaf in &block.leaves {
        if at.1 >= leaf.range.start && at.1 <= leaf.range.end {
            return Some((at.0, leaf.range.start, leaf.range.end));
        }
    }
    None
}

mod image_layer;
mod overlay;
#[cfg(test)]
mod tests;

/// 阅读页基座渲染入口（在滚动内容列内调用）；返回与旧预览同形的 `OutlineMap`。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_document(
    ui: &mut Ui<'_>,
    rich: &RichDoc,
    state: &mut ReadingBase,
    style: &ReadingStyle,
    base: &Path,
    target: Option<usize>,
    offset: f32,
    viewport_h: f32,
    // 画布顶相对所在容器绝对定位基准的偏移（阅读 = 页顶留白；译文行 = 行间距）。
    top: f32,
    scroll_view: (f32, f32),
    footnotes: &FootnoteIndex,
    remote: &mut crate::preview::md_image::remote::RemoteImages,
    lightbox: &mut Lightbox,
    gifs: &mut GifPlayer,
) -> OutlineMap {
    let width = style.content_width.max(1.0);
    let page_top = top;
    let fonts = ui.font_system().clone();
    let now = ui.elapsed();

    // 复制反馈期清理 + 到期重绘。
    let mut wake: Option<Duration> = None;
    state.copied.retain(|_, until| {
        if *until > now {
            wake = Some(match wake {
                Some(current) => current.min(*until),
                None => *until,
            });
            true
        } else {
            false
        }
    });
    if let Some(until) = wake {
        ui.request_repaint_after(until.saturating_sub(now));
    }

    // 悬停（用上一帧排版几何，变化后下一帧显示/隐藏操作胶囊）。
    let hover = match (&state.last_layout, state.last_origin, ui.pointer()) {
        (Some(laid), Some(origin), Some(pointer)) => {
            hover_block(rich, laid, origin, pointer, width)
        }
        _ => None,
    };
    if hover != state.hover {
        state.hover = hover;
        ui.request_repaint();
    }

    let mut ui_state = md_base::UiState::default();
    for &id in &state.unwrapped {
        ui_state.block_mut(id).code_unwrapped = true;
    }
    for &id in &state.frontmatter_open {
        ui_state.block_mut(id).frontmatter_open = true;
    }
    if let Some(id) = state.hover {
        ui_state.block_mut(id).hovered = true;
    }
    if let Some((id, kind)) = state.action_hover {
        ui_state.block_mut(id).hover_action = Some(kind);
    }
    for (&id, &until) in &state.copied {
        if until > now {
            ui_state.block_mut(id).copied = true;
        }
    }
    for (&id, &x) in &state.scroll_x {
        if x != 0 {
            ui_state.block_mut(id).scroll_x = x;
        }
    }

    state.cache.set_base_path(Some(base.to_path_buf()));
    state.cache.set_scale_factor(ui.scale_factor());
    let viewport = (offset - page_top, offset - page_top + viewport_h);
    let laid = state.cache.layout_windowed_with_ui(
        rich,
        style,
        &fonts,
        width,
        DisplayOptions::default(),
        viewport,
        &ui_state,
    );
    // 远程图片：登记本轮排版需求并轮询在途下载；就绪后注入缓存由下一帧按真实尺寸重排。
    for (url, px) in state.cache.remote_wanted() {
        state
            .remote_watch
            .entry(url)
            .and_modify(|current| *current = (*current).max(px))
            .or_insert(px);
    }
    let watch: Vec<(String, u32)> = state
        .remote_watch
        .iter()
        .map(|(url, px)| (url.clone(), *px))
        .collect();
    for (url, px) in watch {
        match crate::preview::md_image::remote::poll(ui, &url, px, style.still, remote) {
            crate::preview::md_image::remote::RemoteState::Ready(content) => {
                if state
                    .cache
                    .set_remote_image(url.clone(), std::rc::Rc::new(content))
                {
                    ui.request_repaint();
                }
                state.remote_watch.remove(&url);
            }
            crate::preview::md_image::remote::RemoteState::Failed => {
                state.remote_watch.remove(&url);
            }
            crate::preview::md_image::remote::RemoteState::Pending => {}
        }
    }
    let total_h = laid.total_height.max(1.0);
    // 主绘制面（块 Items 唯一绘制来源）。
    let canvas_response = ui
        .canvas(width, total_h)
        .paint(|p| md_base::paint_doc(p, &fonts, &laid, (0.0, 0.0), viewport));
    let canvas_rect = canvas_response.rect();
    let link_action = overlay::layers(
        ui,
        &laid,
        &fonts,
        state,
        viewport,
        page_top,
        width,
        total_h,
        canvas_rect,
        &canvas_response,
        scroll_view,
        style,
        lightbox,
        gifs,
    );
    let mut link_action = link_action;
    let mut link_jump: Option<usize> = None;

    // 悬停命中用的新几何（内容坐标原点窗口位置 = 主画布矩形左上）。
    state.last_origin = Some((canvas_rect.x, canvas_rect.y));
    state.last_layout = Some(laid.clone());

    let mut map = OutlineMap {
        tops: Vec::new(),
        jump: None,
        jump_offset: None,
        jump_rendered: false,
        link_jump: None,
        link_action: None,
    };
    for (visible_index, &source) in laid.sources.iter().enumerate() {
        if matches!(
            rich.blocks.get(source).map(|b| &b.kind),
            Some(BlockKind::Heading { .. })
        ) {
            map.tops.push((source, laid.tops[visible_index]));
        }
    }
    if let Some(target) = target
        && let Some(visible_index) = laid.sources.iter().position(|&s| s == target)
    {
        let top = laid.tops[visible_index];
        map.jump_offset = Some(top);
        let rendered = !laid.estimated.get(visible_index).copied().unwrap_or(false);
        map.jump_rendered = rendered;
        if rendered {
            map.jump = Some(canvas_rect.y + top);
        }
    }
    if let Some(click) = link_action.take() {
        match click {
            LinkClick::FootnoteDef(number) => link_jump = footnotes.def_block(number),
            LinkClick::FootnoteRef { number, index } => {
                link_jump = footnotes.ref_block(number, index)
            }
            other => map.link_action = Some(other),
        }
    }
    map.link_jump = link_jump;
    map
}
