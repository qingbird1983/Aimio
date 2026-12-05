//! 宫格卡片：缩略图读 8KB 前缀，卡片行是独立实体（滚动缓存的最小粒度）。
//!
//! 视觉照 quiet-md 的文件夹页：文档卡是「文件名标题 + 整页 0.28 缩略」的一整张白纸；
//! 文件夹卡是背板 + tab + 三张倾斜纸 + 玻璃前片（canvas 自绘——元素级 transform 不存在）。
//!
//! Q-024 实测：不把一行卡片包成独立实体、用 `AnyView::cached` 复用渲染结果时，
//! 4 张可见卡每帧全量重排要 42ms（8KB 前缀）；缓存后 P95 8.5ms。

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use gpui_kit::component::{
    ActiveTheme as _, h_flex,
    text::{TextView, TextViewState},
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, AppContext as _, BoxShadow, Context as GpuiContext, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, canvas, div, hsla, point, px,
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
/// 文档卡圆角：参考是 squircle 32，视觉半径约为卡宽 6%（≈18）；gpui 没有超椭圆，
/// 用普通圆角 18 对齐观感（32 的普通圆角会明显比参考更圆）。
const CARD_RADIUS: f32 = 18.;

/// 读文档前 8KB（在 UTF-8 字符边界处截断），去掉开头的 H1——文件名会是卡片标题，
/// 不再重复文档自己的标题；读不到返回 `None`。
pub(crate) fn excerpt(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; EXCERPT_BYTES];
    let read = file.read(&mut buf).ok()?;
    buf.truncate(read);
    Some(sanitize_for_thumb(&strip_leading_heading(&decode_prefix(
        &buf,
    ))))
}

/// 缩略图预处理：去掉在 0.28 字号下会错位的东西。
///
/// - 任务列表的 `[x]` / `[ ]`：TextView 的勾选图标不随字号缩放，在小缩略里会
///   变成一大块黑图标把文字挤走；缩略里按普通列表显示。
/// - 图片：内联 SVG / data URL 在极小字号下尺寸与定位都不可靠，用 alt 文本代替。
///   代码块内的内容原样保留。
pub(crate) fn sanitize_for_thumb(text: &str) -> String {
    let mut out = String::new();
    let mut fenced = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if fenced {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        out.push_str(&strip_inline_images(&strip_task_marker(line)));
        out.push('\n');
    }
    out
}

/// `- [x] done` → `- done`（保留列表符号与缩进）。
fn strip_task_marker(line: &str) -> String {
    let indent = line.len() - line.trim_start().len();
    let (pad, rest) = line.split_at(indent);
    for marker in ["- ", "* ", "+ "] {
        if let Some(item) = rest.strip_prefix(marker) {
            let item = item.trim_start();
            for boxed in ["[ ]", "[x]", "[X]"] {
                if let Some(after) = item.strip_prefix(boxed) {
                    return format!("{pad}{marker}{}", after.trim_start());
                }
            }
        }
    }
    line.to_owned()
}

/// `![alt](url)` → `alt`；`<img …>` 删除。
fn strip_inline_images(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find("![") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(close) = after.find("](") else {
            out.push_str(&rest[start..]);
            return strip_html_images(&out);
        };
        let alt = &after[..close];
        let tail = &after[close + 2..];
        let Some(paren) = tail.find(')') else {
            out.push_str(&rest[start..]);
            return strip_html_images(&out);
        };
        out.push_str(alt);
        rest = &tail[paren + 1..];
    }
    out.push_str(rest);
    strip_html_images(&out)
}

fn strip_html_images(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<img") {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            return out;
        };
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    out
}

/// 把字节前缀解码为字符串；末尾不完整的 UTF-8 序列丢弃。
pub(crate) fn decode_prefix(bytes: &[u8]) -> String {
    for trim in 0..=3.min(bytes.len()) {
        let end = bytes.len() - trim;
        if let Ok(text) = std::str::from_utf8(&bytes[..end]) {
            return text.to_owned();
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// 去掉文档开头的第一个 H1（`# `）与其后空行；卡片标题用文件名。
pub(crate) fn strip_leading_heading(text: &str) -> String {
    let mut lines = text.lines().peekable();
    while matches!(lines.peek(), Some(line) if line.trim().is_empty()) {
        lines.next();
    }
    if matches!(lines.peek(), Some(line) if line.trim_start().starts_with("# ")) {
        lines.next();
        while matches!(lines.peek(), Some(line) if line.trim().is_empty()) {
            lines.next();
        }
    }
    let mut out = String::new();
    for line in lines {
        out.push_str(line);
        out.push('\n');
    }
    out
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
    /// 文件夹卡的纸张数（子文档数，最多 3；0 = 空文件夹）。
    pub(crate) papers: usize,
    /// 前纸显示的第一份子文档：标题与缩略状态。
    pub(crate) front_title: Option<String>,
    pub(crate) front_state: Option<Entity<TextViewState>>,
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

    fn card(&self, card: &Card, cx: &mut GpuiContext<Self>) -> AnyElement {
        let weak = self.app.clone();
        let path = card.path.clone();
        let id = SharedString::from(format!("gallery-card-{}", path.display()));
        match card.folder_items {
            Some(items) => self
                .folder_card(card, items, cx)
                .id(id)
                .on_click(move |_, _, cx| {
                    let path = path.clone();
                    let _ = weak.update(cx, move |app, cx| {
                        app.open_gallery_dir(path, cx);
                    });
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

    /// 文档卡：一整张白纸，左上角是文件名（去 `.md`），下面是 0.28 的整页缩略。
    fn document_card(&self, card: &Card, cx: &mut GpuiContext<Self>) -> gpui_kit::gpui::Div {
        let theme = cx.theme();
        let border = theme.border;
        let hover = theme.foreground.alpha(0.22);
        let mut el = v_flex()
            .w(px(self.grid.col_w))
            .h(px(self.grid.card_h))
            .flex_none()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(border)
            .bg(theme.background)
            .overflow_hidden()
            .cursor_pointer()
            .p(px(18.))
            .shadow(vec![BoxShadow {
                color: hsla(
                    0.,
                    0.,
                    0.,
                    if cx.theme().background.l < 0.5 {
                        0.3
                    } else {
                        0.05
                    },
                ),
                offset: point(px(0.), px(2.)),
                blur_radius: px(8.),
                spread_radius: px(0.),
                inset: false,
            }])
            .hover(move |this| this.border_color(hover))
            .child(
                // 文件名就是缩略页的首行标题（隐藏扩展名，不缩放）。
                div()
                    .flex_none()
                    .mb(px(8.))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(ink(cx))
                    .truncate()
                    .child(SharedString::from(card.name.clone())),
            );
        if let Some(state) = &card.state {
            el = el.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .text_size(px(15. * SCALE))
                    .child(TextView::new(state).max_lines(36)),
            );
        }
        el
    }

    /// 文件夹卡：背板 + tab + 按子文档数铺 0–3 张纸 + 玻璃前片（两层 canvas），
    /// 前纸画第一份子文档的缩略，标签压在玻璃上。
    fn folder_card(
        &self,
        card: &Card,
        items: usize,
        cx: &mut GpuiContext<Self>,
    ) -> gpui_kit::gpui::Div {
        let theme = cx.theme();
        let (w, h) = (self.grid.col_w, self.grid.card_h);
        let dark = theme.background.l < 0.5;
        // 亮色背板取 border（#E4E4E7），暗色取 muted：与参考的深浅两级对应。
        let plate = if dark { theme.muted } else { theme.border };
        let paper = theme.background;
        let edge = theme.border;
        let shadow = hsla(0., 0., 0., if dark { 0.35 } else { 0.08 });
        // 玻璃前片在暗色下比背板再亮一档（参考 #303133 > 背板 #2A2B2D）。
        let glass_base = if dark { theme.border } else { theme.background };
        let glass_top = glass_base.opacity(0.78);
        let glass_bottom = glass_base.opacity(0.97);
        let highlight = hsla(0., 0., 1., if dark { 0.12 } else { 0.85 });
        let colors = [
            plate,
            paper,
            edge,
            shadow,
            glass_top,
            glass_bottom,
            highlight,
        ];
        let count = fill(
            tr(self.locale, Text::GalleryItemCount),
            &[("count", &items.to_string())],
        );
        let papers = card.papers;

        let mut el = div()
            .w(px(w))
            .h(px(h))
            .flex_none()
            .relative()
            .cursor_pointer()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        crate::gallery_paint::paint_folder(
                            bounds.origin,
                            w,
                            h,
                            papers,
                            colors,
                            window,
                        );
                    },
                )
                .absolute()
                .size_full(),
            );
        // 前纸内容：真实缩略；夹在两层 canvas 之间，让玻璃前片盖住下半。
        if let (Some(title), Some(state)) = (&card.front_title, &card.front_state) {
            el = el.child(
                div()
                    .absolute()
                    .left(px(w * 0.1 + 12.))
                    .top(px(h * 0.16 + 10.))
                    .w(px(w * 0.8 - 24.))
                    .overflow_hidden()
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ink(cx))
                            .truncate()
                            .child(SharedString::from(title.clone())),
                    )
                    .child(
                        div()
                            .mt(px(8.))
                            .max_h(px(h * 0.64 - 30.))
                            .overflow_hidden()
                            .text_size(px(15. * SCALE))
                            .child(TextView::new(state).max_lines(20)),
                    ),
            );
        }
        el.child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    crate::gallery_paint::paint_glass(bounds.origin, w, h, colors, window);
                },
            )
            .absolute()
            .size_full(),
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
    fn render(&mut self, _window: &mut Window, cx: &mut GpuiContext<Self>) -> impl IntoElement {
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
    pub(crate) fn get(&mut self, path: &Path, cx: &mut GpuiContext<App>) -> Entity<TextViewState> {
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

    #[test]
    fn leading_h1_becomes_the_card_title() {
        assert_eq!(strip_leading_heading("# Title\n\nBody\n"), "Body\n");
        assert_eq!(strip_leading_heading("\n\n# Title\nBody"), "Body\n");
        // 没有标题、或标题不在开头时原样保留。
        assert_eq!(strip_leading_heading("Body\n# Later"), "Body\n# Later\n");
        assert_eq!(strip_leading_heading("## H2\nBody"), "## H2\nBody\n");
    }

    #[test]
    fn thumb_strips_unscaled_widgets() {
        // 任务框与图片在 0.28 缩略里都会错位：换成普通列表与 alt 文本。
        assert_eq!(
            sanitize_for_thumb("- [x] done\n- [ ] todo\n"),
            "- done\n- todo\n"
        );
        assert_eq!(
            sanitize_for_thumb("![图](data:image/png;base64,AAA)\n"),
            "图\n"
        );
        assert_eq!(sanitize_for_thumb("x <img src=\"a.png\"> y\n"), "x  y\n");
        // 代码块里的内容不动。
        assert_eq!(
            sanitize_for_thumb("```\n![keep](x)\n- [x] keep\n```\n"),
            "```\n![keep](x)\n- [x] keep\n```\n"
        );
    }
}
