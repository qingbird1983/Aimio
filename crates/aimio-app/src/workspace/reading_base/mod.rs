//! 阅读页统一基座覆盖层（Phase-12 W2/M2c）：核心排版 → `Scene` → `PaintBackend` 绘制
//! + 覆盖层消费 `Scene.hits/a11y` 与核心 `query` 交互（不含块外观/图片绘制）。

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

use aimio_markdown::document::{BlockId, RichDoc, SourceSelection};
use aimio_markdown::ports::PaintBackend;
use aimio_markdown::query;
use aimio_markdown::scene::Point;
use cpui::Ui;

use crate::md_base::{self, DisplayOptions, LaidDoc};
use crate::preview::document_theme::ReadingStyle;
use crate::preview::lightbox::Lightbox;
use aimio_markdown::media::image::GifPlayer;
use aimio_markdown::semantic::footnote::FootnoteIndex;

mod action;
pub(crate) use action::{LinkClick, OutlineMap, click_link, open_in_browser, open_in_default_app};
mod context_menu;
mod selection;
mod shell;
pub(crate) use shell::{advance_jump, clamp_jump_target, maybe_start_jump, reading_scroll_shell};

pub(crate) use crate::preview::image_actions::PreviewAction;

pub(crate) const COPY_FEEDBACK: Duration = Duration::from_millis(1500);

/// 阅读基座状态（挂在 `App.base_reading`；不含第二套高度表）。
/// Phase-29：选区不再由本状态持有，统一由文档会话的 `EditPlanner.selection`（`SourceSelection`）持有。
#[derive(Default)]
pub(crate) struct ReadingBase {
    pub(crate) cache: md_base::LayoutCache,
    /// 持久交互态：代码不折行 / 代码折叠 / frontmatter 展开 / callout 折叠切换 / 复制反馈 / 悬停块 / 拖选态
    ///（选区不在此：统一由 `TextDoc.selection` 持有）。
    unwrapped: HashSet<BlockId>,
    code_collapsed: HashSet<BlockId>,
    /// 源码卡展开/收叠动效驱动的块（`SourceDisplay.expanded` 是唯一展开态）。
    source_folding: HashSet<BlockId>,
    frontmatter_open: HashSet<BlockId>,
    /// 用户点击过折叠切换的 callout（XOR 文档 fold 标记 = 实际折叠；research 44·B1）。
    callout_toggled: HashSet<BlockId>,
    copied: HashMap<BlockId, Duration>,
    hover: Option<BlockId>,
    lang_hover: Option<BlockId>,
    dragging: bool,
    /// 上一帧排版与内容原点（窗口坐标），供悬停命中。
    last_layout: Option<LaidDoc>,
    last_origin: Option<(f32, f32)>,
    /// 远程图片在途需求（按布局从上到下顺序；url + 解码像素宽）；就绪/失败后移除。
    remote_watch: Vec<(String, u32)>,
    /// 横向滚动区偏移（块 → 逻辑像素）；下一帧作为基座排版输入并裁剪切项。
    scroll_x: HashMap<BlockId, i32>,
    /// 上一帧悬停的胶囊按钮（逐按钮底色进入基座缓存键）。
    action_hover: Option<(BlockId, md_base::ActionKind)>,
    /// 媒体槽悬停（预览悬停放大按钮/焦点环；瞬时状态不进排版缓存键）。
    media_hover: Option<(BlockId, u32)>,
    /// 预览右键菜单打开期间的上下文快照（Q-245）。
    preview_menu: Option<context_menu::PreviewMenuState>,
    /// 换文档后把各横向滚动区归零一次。
    scroll_reset: bool,
}

impl ReadingBase {
    /// 切换共享源码显示目标；展开时记录块级（None）或第 i 个媒体槽。
    pub(super) fn source_display_action(
        &mut self,
        display: &mut aimio_markdown::typeset::SourceDisplay,
        block: BlockId,
        kind: aimio_markdown::scene::ActionKind,
        _payload: &str,
    ) {
        if display.expanded == Some(block) {
            display.collapse();
        } else if kind == aimio_markdown::scene::ActionKind::MediaSourceToggle {
            display.expand(block);
        }
    }

    /// 清空注入的远程图片（切文档/清文档时调用；审计 33·2——注入条目无预算，
    /// 跨文档存活会让会话内存随浏览无界增长；磁盘缓存 LRU 保留）。
    pub(crate) fn clear_remote_images(&mut self) {
        self.cache.clear_remote_images();
    }

    /// 切文档/清文档：释放上一份文档的排版/图片缓存并重置交互态（内存回收）。
    pub(crate) fn clear_document_cache(&mut self) {
        self.cache.clear_all();
        self.reset_doc();
    }

    /// 只清排版缓存、保留文档交互态（审计 43·20：界面语言 / 明暗主题切换时
    /// 调用——块键不含语言与高亮主题维度，已排块的本地化文本与代码配色会
    /// 按旧值继续绘制，直到该块因内容变化重排）。
    pub(crate) fn invalidate_typeset_cache(&mut self) {
        self.cache.clear_all();
    }

    /// 离开文档页：释放上一帧排版几何、观察表与不在屏的排版/图片缓存（文档模型保留，
    /// 返回时按当前视口懒回填；Q-211 内存回收）。
    pub(crate) fn release_view_cache(&mut self) {
        self.last_layout = None;
        self.last_origin = None;
        self.remote_watch.clear();
        self.cache.release_offscreen();
    }

    /// 开启延迟本地/data 图片解码（后台解码回填；Q-211）。
    pub(crate) fn set_deferred_images(&mut self, defer: bool) {
        self.cache.set_deferred_local_images(defer);
    }

    pub(crate) fn local_wanted(&self) -> Vec<crate::md_base::LocalImageWant> {
        self.cache.local_wanted()
    }

    pub(crate) fn local_settled(&self, url: &str, max_px: u32) -> bool {
        self.cache.local_settled(url, max_px)
    }

    pub(crate) fn apply_local_outcome(
        &mut self,
        url: &str,
        max_px: u32,
        outcome: aimio_markdown::media::image::LocalDecodeOutcome,
    ) -> bool {
        self.cache.apply_local_outcome(url, max_px, outcome)
    }

    /// 文档换新 / 重解析落地：交互态与上一帧几何作废（块 ID 重新分配）。
    pub(crate) fn reset_doc(&mut self) {
        self.unwrapped.clear();
        self.code_collapsed.clear();
        self.source_folding.clear();
        self.frontmatter_open.clear();
        self.callout_toggled.clear();
        self.copied.clear();
        self.hover = None;
        self.lang_hover = None;
        self.dragging = false;
        self.last_layout = None;
        self.last_origin = None;
        self.remote_watch.clear();
        self.scroll_x.clear();
        self.action_hover = None;
        self.media_hover = None;
        self.preview_menu = None;
        self.scroll_reset = true;
    }

    /// 上一帧基座排版（视口锚点换算用）。
    pub(crate) fn last_layout(&self) -> Option<&LaidDoc> {
        self.last_layout.as_ref()
    }

    /// 当前视口（内容坐标）覆盖的可见顶层源块索引范围（译文视图窗口化续译用）。
    pub(crate) fn visible_source_range(
        &self,
        offset: f32,
        viewport_h: f32,
        page_top: f32,
    ) -> Option<std::ops::Range<usize>> {
        let laid = self.last_layout.as_ref()?;
        let top = offset - page_top;
        let bottom = top + viewport_h;
        let mut first: Option<usize> = None;
        let mut last: Option<usize> = None;
        for (index, &block_top) in laid.tops.iter().enumerate() {
            let height = laid.blocks.get(index).map_or(0.0, |block| block.height);
            if block_top + height < top || block_top > bottom {
                continue;
            }
            let source = laid.sources.get(index).copied().unwrap_or(index);
            first.get_or_insert(source);
            last = Some(source);
        }
        match (first, last) {
            (Some(a), Some(b)) => Some(a..b + 1),
            _ => None,
        }
    }
}

mod overlay;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_q226;
#[cfg(test)]
mod tests_source;

/// 代码家族卡片折叠进度：统一 `motion::fold`（每块独立 key）驱动，进 `UiState.code_folded`。
fn code_fold_progress(
    ui: &mut Ui<'_>,
    state: &ReadingBase,
) -> std::collections::HashMap<BlockId, u16> {
    let mut ids: HashSet<BlockId> = state.code_collapsed.clone();
    if let Some(laid) = &state.last_layout {
        for block in &laid.blocks {
            if block
                .chrome
                .iter()
                .any(|chrome| chrome.kind == md_base::ActionKind::CodeFold)
            {
                ids.insert(block.id);
            }
        }
    }
    let mut folded = std::collections::HashMap::new();
    for id in ids {
        let open = !state.code_collapsed.contains(&id);
        let progress = crate::ui::motion::fold(ui, ("code-fold", id), open);
        let open_q = (progress.clamp(0.0, 1.0) * 1000.0).round() as u16;
        let fold_q = 1000 - open_q;
        if fold_q > 0 {
            folded.insert(id, fold_q);
        }
    }
    folded
}

/// 源码卡展开/收叠进度：统一 `motion::fold`（每块独立键）驱动，返回仍在动画中的块进度。
fn source_fold_progress(
    ui: &mut Ui<'_>,
    state: &mut ReadingBase,
    target: Option<BlockId>,
) -> HashMap<BlockId, u16> {
    if let Some(id) = target
        && !state.source_folding.contains(&id)
    {
        // 首次见键时 cpui 会直接落在目标态；先 snap 到 0 才有展开动效。
        crate::ui::motion::snap(ui, ("source-fold", id), 0.0);
        state.source_folding.insert(id);
    }
    let ids: Vec<BlockId> = state.source_folding.iter().copied().collect();
    let mut folding = HashMap::new();
    for id in ids {
        let open = target == Some(id);
        let progress = crate::ui::motion::fold(ui, ("source-fold", id), open);
        let q = (progress.clamp(0.0, 1.0) * 1000.0).round() as u16;
        if !open && q == 0 {
            state.source_folding.remove(&id);
        } else if !(open && q >= 1000) {
            folding.insert(id, q);
        }
    }
    folding
}

/// 阅读页基座渲染入口（在滚动内容列内调用）；返回 `OutlineMap`（大纲/脚注跳转与链接动作）。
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
    remote: &mut crate::md_base::remote::RemoteImages,
    lightbox: &mut Lightbox,
    gifs: &mut GifPlayer,
    // 内容列两侧实际留白（超出列右缘的块 chrome 只能画到留白内）。
    side_space: f32,
    // 应用级菜单状态（预览右键菜单复用同一会话）。
    menu: &mut crate::ui::menu_system::MenuSystem,
    // Phase-29 唯一规范选区（源字节）：阅读选区高亮/复制/右键读取它，交互写回它。
    selection: &mut SourceSelection,
    display: &mut aimio_markdown::typeset::SourceDisplay,
    transient: &aimio_markdown::typeset::MarkerTransient,
    // 本文档全部 WikiLink 解析结果状态（Phase-30 M4）：缺失态样式注入 `UiState.wiki`。
    wiki: &HashMap<String, aimio_markdown::typeset::WikiLinkStatus>,
    // 本栏是否接受键盘 Ctrl+A / Ctrl+C（分栏左栏源码编辑器持焦点时为 false，审计 47·1）。
    accept_keys: bool,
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
        (Some(laid), Some(origin), Some(pointer)) => query::interactive_block_at(
            laid,
            rich,
            Point::new(pointer.0 - origin.0, pointer.1 - origin.1),
            width,
        ),
        _ => None,
    };
    if hover != state.hover {
        state.hover = hover;
        ui.request_repaint();
    }
    let lang_hover = match (&state.last_layout, state.last_origin, ui.pointer()) {
        (Some(laid), Some(origin), Some(pointer)) => {
            query::language_hover_at(laid, Point::new(pointer.0 - origin.0, pointer.1 - origin.1))
        }
        _ => None,
    };
    if lang_hover != state.lang_hover {
        state.lang_hover = lang_hover;
        ui.request_repaint();
    }
    // 媒体槽悬停（预览悬停放大按钮）：与块悬停同走上一帧排版几何的瞬时通道。
    let media_hover = match (&state.last_layout, state.last_origin, ui.pointer()) {
        (Some(laid), Some(origin), Some(pointer)) => query::media_hover_at(
            laid,
            rich,
            Point::new(pointer.0 - origin.0, pointer.1 - origin.1),
            width,
        ),
        _ => None,
    };
    if media_hover != state.media_hover {
        state.media_hover = media_hover;
        ui.request_repaint();
    }
    let code_folds = code_fold_progress(ui, state);
    let expanded = display.expanded;
    let source_folds = source_fold_progress(ui, state, expanded);

    let mut ui_state = md_base::UiState {
        hide_table_copy: true,
        wiki: wiki.clone(),
        ..Default::default()
    };
    for &id in &state.unwrapped {
        ui_state.block_mut(id).code_unwrapped = true;
    }
    for (&id, &folded) in &code_folds {
        let block = ui_state.block_mut(id);
        block.code_folded = folded;
        block.code_collapsed = state.code_collapsed.contains(&id);
    }
    for (&id, &progress) in &source_folds {
        ui_state.block_mut(id).source_fold = Some(progress);
    }
    for &id in &state.frontmatter_open {
        ui_state.block_mut(id).frontmatter_open = true;
    }
    if let Some(id) = display.expanded {
        ui_state.block_mut(id).frontmatter_open = true;
    }
    for &id in &state.callout_toggled {
        ui_state.block_mut(id).callout_toggled = true;
    }
    // 悬停走瞬时通道（不进排版缓存键）：场景按块悬停 / 按钮悬停即时显隐胶囊与换色。
    if let Some(id) = state.hover {
        ui_state.block_hover = Some(id);
    }
    if let Some((id, kind)) = state.action_hover {
        ui_state.block_hover_action = Some((id, kind));
    }
    if let Some(id) = state.lang_hover {
        ui_state.lang_hover = Some(id);
    }
    if let Some((id, index)) = state.media_hover {
        ui_state.media_hover = Some((id, index));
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
        display,
        transient,
        viewport,
        &ui_state,
    );
    // 远程图片：登记本轮排版需求（保持从上到下顺序）并轮询在途下载；就绪后注入缓存由下一帧按真实尺寸重排。
    let wanted = state.cache.remote_wanted();
    crate::md_base::remote::observe(&mut state.remote_watch, wanted);
    let watch = state.remote_watch.clone();
    for (url, px) in watch {
        match crate::md_base::remote::poll(ui, &url, px, style.still, remote) {
            crate::md_base::remote::RemoteState::Ready(content) => {
                if state
                    .cache
                    .set_remote_image(url.clone(), std::rc::Rc::new(content))
                {
                    ui.request_repaint();
                }
                crate::md_base::remote::forget(&mut state.remote_watch, &url);
            }
            crate::md_base::remote::RemoteState::Failed => {
                crate::md_base::remote::forget(&mut state.remote_watch, &url);
            }
            crate::md_base::remote::RemoteState::Pending => {}
        }
    }
    let total_h = laid.total_height.max(1.0);
    let scene = md_base::scene(&laid, viewport, &ui_state);
    // 表外操作图标超出内容列右缘：画布向右扩宽到页边留白内，否则图标被列宽裁剪不可见。
    let canvas_w = width + laid.chrome_overhang(width).min(side_space.max(0.0));

    // 主绘制面（DrawOp + 媒体元素唯一绘制来源由 PaintBackend 适配）。
    let canvas_response = {
        let mut painter = md_base::CpuiPaint::new(
            ui,
            &fonts,
            md_base::PaintConfig {
                width: canvas_w,
                height: total_h,
                offset: (0.0, page_top),
                still: style.still,
                passive: false,
                gifs: Some(gifs),
                media_chrome: Some(md_base::MediaChrome {
                    laid: &laid,
                    ui: &ui_state,
                    style,
                }),
            },
        );
        PaintBackend::paint(
            &mut painter,
            &scene,
            aimio_markdown::scene::Rect::new(
                0.0,
                viewport.0,
                canvas_w,
                (viewport.1 - viewport.0).max(1.0),
            ),
        );
        painter.into_response().expect("scene canvas")
    };
    let canvas_rect = canvas_response.rect();
    let output = overlay::layers(
        ui,
        &scene,
        rich,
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
        lightbox,
        menu,
        base,
        selection,
        display,
        accept_keys,
    );
    let mut link_action = output.link;
    let mut preview_action = output.action;
    let mut link_jump: Option<usize> = None;

    // 悬停命中用的新几何（内容坐标原点窗口位置 = 主画布矩形左上）。
    state.last_origin = Some((canvas_rect.x, canvas_rect.y));
    state.last_layout = Some(laid.clone());

    let mut map = OutlineMap {
        tops: query::outline_tops(&laid, rich),
        jump: None,
        jump_offset: None,
        jump_rendered: false,
        link_jump: None,
        link_action: None,
        preview_action: preview_action.take(),
    };
    if let Some(target) = target
        && let Some(geo) = query::jump_geometry(&laid, target)
    {
        map.jump_offset = Some(geo.top);
        map.jump_rendered = geo.rendered;
        if geo.rendered {
            map.jump = Some(canvas_rect.y + geo.top);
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
