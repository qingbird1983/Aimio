//! 宫格卡片：缩略图读 8KB 前缀，卡片行是独立实体（滚动缓存的最小粒度）。
//!
//! Q-024 实测：不把一行卡片包成独立实体、用 `AnyView::cached` 复用渲染结果时，
//! 4 张可见卡每帧全量重排要 42ms（8KB 前缀）；缓存后 P95 8.5ms。
//! 因此**行是缓存单位**：滚动时行内容不变，直接复用上一帧。

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, h_flex,
    text::{TextView, TextViewState},
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, AppContext as _, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window, div, px,
};
use loommd_i18n::{Locale, Text, fill, tr};

use crate::app::App;
use crate::gallery_geometry::Grid;
use crate::sidebar::{ink, muted};

/// 缩略图只读文档前 8KB：填满 260×312 卡片所需的量级（Q-024）。
pub(crate) const EXCERPT_BYTES: usize = 8 * 1024;
/// 缩略图实体缓存上限：超过就整表清空重建（足够覆盖来回翻目录）。
const THUMB_CACHE_LIMIT: usize = 128;
/// 缩略图字号系数（正文 15 × 0.28）。
const SCALE: f32 = 0.28;

/// 读文档前 8KB（在 UTF-8 字符边界处截断）；读不到返回 `None`。
pub(crate) fn excerpt(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; EXCERPT_BYTES];
    let read = file.read(&mut buf).ok()?;
    buf.truncate(read);
    Some(decode_prefix(&buf))
}

/// 把字节前缀解码为字符串；末尾不完整的 UTF-8 序列丢弃。
pub(crate) fn decode_prefix(bytes: &[u8]) -> String {
    // 正常文档只有末尾最多 3 字节不完整；从后往前试几个边界即可。
    for trim in 0..=3.min(bytes.len()) {
        let end = bytes.len() - trim;
        if let Ok(text) = std::str::from_utf8(&bytes[..end]) {
            return text.to_owned();
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn modified(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// 一张卡的数据：文件夹卡没有缩略图状态，文档卡才有。
pub(crate) struct Card {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    /// `Some(项数)` 表示文件夹卡。
    pub(crate) folder_items: Option<usize>,
    pub(crate) state: Option<Entity<TextViewState>>,
}

/// 一行卡片；整行是一个实体，渲染结果由 `AnyView::cached` 复用。
pub(crate) struct GalleryRow {
    cards: Vec<Card>,
    grid: Grid,
    locale: Locale,
    app: WeakEntity<App>,
}

impl GalleryRow {
    pub(crate) fn new(cards: Vec<Card>, grid: Grid, locale: Locale, app: WeakEntity<App>) -> Self {
        Self {
            cards,
            grid,
            locale,
            app,
        }
    }

    fn card(&self, card: &Card, cx: &mut gpui_kit::gpui::Context<Self>) -> AnyElement {
        let weak = self.app.clone();
        let path = card.path.clone();
        let id = SharedString::from(format!("gallery-card-{}", path.display()));
        match card.folder_items {
            Some(items) => self
                .folder_card(card, items, cx)
                .id(id)
                .on_click(move |_, _, cx| {
                    let path = path.clone();
                    weak.update(cx, move |app, cx| {
                        app.open_gallery_dir(path, cx);
                    })
                    .ok();
                })
                .into_any_element(),
            None => self
                .document_card(card, cx)
                .id(id)
                .on_click(move |_, _, cx| {
                    // 打开文档要过未保存确认、要窗口；卡片实体拿不到窗口。
                    // 把路径交给 App，下一帧 render 开头消费（那里有 window）。
                    let path = path.clone();
                    let _ = weak.update(cx, move |app, cx| {
                        app.pending_gallery_document = Some(path);
                        cx.notify();
                    });
                })
                .into_any_element(),
        }
    }

    fn document_card(
        &self,
        card: &Card,
        cx: &mut gpui_kit::gpui::Context<Self>,
    ) -> gpui_kit::gpui::Div {
        let theme = cx.theme();
        let border = theme.border;
        let hover = theme.foreground.alpha(0.22);
        let mut card_el = v_flex()
            .w(px(self.grid.col_w))
            .h(px(self.grid.card_h))
            .flex_none()
            .rounded(px(32.))
            .border_1()
            .border_color(border)
            .bg(theme.background)
            .overflow_hidden()
            .cursor_pointer()
            .hover(move |this| this.border_color(hover));
        if let Some(state) = &card.state {
            card_el = card_el.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .p(px(18.))
                    .pb(px(10.))
                    // 0.28 靠祖先字号继承，TextView 的标题 / 正文按它等比缩放。
                    .text_size(px(15. * SCALE))
                    .child(TextView::new(state).max_lines(38)),
            );
        }
        card_el.child(
            div().px(px(18.)).pb(px(14.)).child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(ink(cx))
                    .truncate()
                    .child(SharedString::from(card.name.clone())),
            ),
        )
    }

    fn folder_card(
        &self,
        card: &Card,
        items: usize,
        cx: &mut gpui_kit::gpui::Context<Self>,
    ) -> gpui_kit::gpui::Div {
        let theme = cx.theme();
        let (w, h) = (self.grid.col_w, self.grid.card_h);
        let paper = |dx: f32, top: f32| {
            div()
                .absolute()
                .left(px((w - w * 0.8) / 2. + dx * w))
                .top(px(h * top))
                .w(px(w * 0.8))
                .h(px(h * 0.64))
                .rounded(px(10.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
        };
        let count = fill(
            tr(self.locale, Text::GalleryItemCount),
            &[("count", &items.to_string())],
        );
        div()
            .w(px(w))
            .h(px(h))
            .flex_none()
            .relative()
            .rounded(px(18.))
            .bg(theme.muted)
            .overflow_hidden()
            .cursor_pointer()
            // 三张错位纸（quiet-md 的倾斜 / 斜切前片在 gpui 里要 canvas 自绘，
            // 第一版先做错位堆叠；偏差见 phase-2-gallery.md §2）。
            .child(paper(-0.035, 0.115))
            .child(paper(0.03, 0.135))
            .child(
                paper(0.0, 0.16).child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            gpui_kit::component::Icon::default()
                                .path(IconName::FolderClosed.path())
                                .size(px(40.))
                                .text_color(muted(cx)),
                        ),
                ),
            )
            .child(
                div()
                    .absolute()
                    .left(px(16.))
                    .right(px(14.))
                    .bottom(px(14.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .line_height(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ink(cx))
                            .truncate()
                            .child(SharedString::from(card.name.clone())),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(muted(cx))
                            .child(count),
                    ),
            )
    }
}

impl Render for GalleryRow {
    fn render(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::gpui::Context<Self>,
    ) -> impl IntoElement {
        let width = self.grid.col_w * self.cards.len() as f32
            + self.grid.gap * (self.cards.len().saturating_sub(1) as f32);
        h_flex()
            .w(px(width))
            .h(px(self.grid.card_h))
            .flex_none()
            .gap(px(self.grid.gap))
            .children(self.cards.iter().map(|card| self.card(card, cx)))
    }
}

/// 缩略图状态缓存：路径 → (修改时间, 实体)。mtime 变化才重建。
#[derive(Default)]
pub(crate) struct Thumbs {
    entries: HashMap<PathBuf, (u64, Entity<TextViewState>)>,
}

impl Thumbs {
    pub(crate) fn get(
        &mut self,
        path: &Path,
        cx: &mut gpui_kit::gpui::Context<App>,
    ) -> Entity<TextViewState> {
        let mtime = modified(path);
        if let Some((time, state)) = self.entries.get(path)
            && *time == mtime
        {
            return state.clone();
        }
        let text = excerpt(path).unwrap_or_default();
        let state = cx.new(|cx| TextViewState::markdown(&text, cx));
        // shortcut: 缓存只做整体清空，不做 LRU；单目录几十张卡够用，超出时重建即可。
        if self.entries.len() >= THUMB_CACHE_LIMIT {
            self.entries.clear();
        }
        self.entries
            .insert(path.to_path_buf(), (mtime, state.clone()));
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_prefix_drops_an_incomplete_tail() {
        let full = "中文abc";
        // 截在“文”的第一个字节：回退到“中”后停止，不产生替换字符。
        assert_eq!(decode_prefix(&full.as_bytes()[..4]), "中");
        assert_eq!(decode_prefix(b"abc"), "abc");
        assert_eq!(decode_prefix(b""), "");
    }
}
