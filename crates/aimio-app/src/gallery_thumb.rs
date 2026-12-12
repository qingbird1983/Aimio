//! 宫格数据层：8KB 缩略前缀、缩略清洗、缩略状态缓存，以及「行 → 卡片实体」的布局。
//!
//! 行本身不缓存，每张卡是独立实体并用 `AnyView::cached` 复用：滚动时行重建但卡片复用，
//! 悬停动效只让那一张卡重绘（见 `gallery_card.rs`）。

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use gpui_kit::base::text::TextView;
use gpui_kit::component::{h_flex, text::TextViewState};
use gpui_kit::gpui::{
    AnyView, AppContext as _, Entity, IntoElement, ParentElement as _, Render, StyleRefinement,
    Styled as _, Window, div, px,
};

use crate::app::App;
use crate::gallery_card::GalleryCard;
use crate::gallery_geometry::Grid;

/// 缩略图只读文档前 8KB：填满 260×312 卡片所需的量级（Q-024）。
pub(crate) const EXCERPT_BYTES: usize = 8 * 1024;
/// 缩略图实体缓存上限：超过就整表清空重建（足够覆盖来回翻目录）。
const THUMB_CACHE_LIMIT: usize = 128;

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

/// 缩略图预处理：去掉 gpui 内置不随缩放链路缩放的元素（Q-074 链路规则见
/// visual-baseline §6）。
///
/// - 任务列表的 `[x]` / `[ ]`：勾选图标由 gpui 内置固定像素渲染，不在缩放
///   链路内，小缩略里会变成一大块黑图标把文字挤走；缩略里按普通列表显示
///   （Q-024 回避，登记为已知缺口）。
/// - 图片保留（Q-074）：徽标 / 图片是文档的识别特征，随 `RenderEnv` 进
///   缩放链路按卡片 scale 微缩，比例与预览一致。代码块内的内容原样保留。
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
        out.push_str(&strip_task_marker(line));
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
    /// 文档首页快照（Q-075）：命中时卡片直接贴图，文本微缩退为兜底。
    pub(crate) snapshot: Option<PathBuf>,
    /// 文件夹卡前纸贴的第一份子文档首页快照（Q-075 补齐）；文档卡为 None。
    pub(crate) front_snapshot: Option<PathBuf>,
    /// 前纸显示的第一份子文档：标题与缩略状态。
    pub(crate) front_title: Option<String>,
    pub(crate) front_state: Option<Entity<TextViewState>>,
    pub(crate) state: Option<Entity<TextViewState>>,
}

/// 一行卡片：只负责布局；每张卡是独立实体（悬停动效互不牵连）。
pub(crate) struct GalleryRow {
    cards: Vec<Entity<GalleryCard>>,
    grid: Grid,
}

impl GalleryRow {
    pub(crate) fn new(cards: Vec<Entity<GalleryCard>>, grid: Grid) -> Self {
        Self { cards, grid }
    }
}

impl Render for GalleryRow {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut gpui_kit::gpui::Context<Self>,
    ) -> impl IntoElement {
        h_flex()
            // 行宽随列表视口（quiet-md 的行级模式）：边距长在行上，不假设容器可用宽。
            .w_full()
            .h(px(self.grid.card_h))
            .flex_none()
            .px(px(crate::gallery_geometry::ROW_PAD))
            .gap(px(self.grid.gap))
            .children(self.cards.iter().map(|card| {
                let view: AnyView = card.clone().into();
                // cached 视图本身不带布局尺寸：外面套一个定尺寸的槽位，卡片才排得开。
                div()
                    .w(px(self.grid.col_w))
                    .h(px(self.grid.card_h))
                    .flex_none()
                    .child(view.cached(StyleRefinement::default()))
            }))
    }
}

/// 宫格卡片里的缩略 `TextView`：统一套用按 `scale` 等比缩放的代码块 / 表格样式；
/// 挂图片扩展链与 `image_source`（`base` 是文档自身目录，Q-074）——远程图走
/// Q-073 通道，未就绪时占位，本地相对路径按文档目录解析；图片显示尺寸进同一
/// 套 `scale` 微缩体系（Q-074）。
pub(crate) fn thumb_text_view(
    state: &Entity<TextViewState>,
    base: &Path,
    dark: bool,
    scale: f32,
    max_lines: usize,
) -> TextView {
    let base = base.to_path_buf();
    TextView::new(state)
        .markdown_extensions(crate::html_img::document_extensions(
            crate::document_theme::RenderEnv::scaled(base.clone(), scale),
            false,
        ))
        .image_source(move |uri| {
            let src = uri.as_ref();
            if crate::remote_image::is_remote(src) {
                // 行内闭包拿不到 App：入队交给渲染入口 flush；path 作为图片键
                // 只在文件就绪后首次使用（失败态会被 gpui 图片缓存记住）。
                crate::remote_image::queue(src);
                return gpui_kit::gpui::ImageSource::from(
                    crate::remote_image::cache_path(src)
                        .filter(|path| path.is_file())
                        .unwrap_or_else(|| {
                            std::path::PathBuf::from(crate::remote_image::PENDING_KEY)
                        }),
                );
            }
            crate::html_img::image_source(&base, src)
        })
        .style(crate::document_theme::thumb_style(dark, scale))
        .max_lines(max_lines)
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
        // 缩略图挂了图片链（Q-074）：登记为远程图下载完成的刷新目标。
        crate::remote_image::bind_thumb(cx, state.downgrade());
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
        // 任务框在 0.28 缩略里会错位：换成普通列表；图片保留（Q-074）。
        assert_eq!(
            sanitize_for_thumb("- [x] done\n- [ ] todo\n"),
            "- done\n- todo\n"
        );
        assert_eq!(
            sanitize_for_thumb("![图](data:image/png;base64,AAA)\n"),
            "![图](data:image/png;base64,AAA)\n"
        );
        assert_eq!(
            sanitize_for_thumb("x <img src=\"a.png\"> y\n"),
            "x <img src=\"a.png\"> y\n"
        );
        // 代码块里的内容不动。
        assert_eq!(
            sanitize_for_thumb("```\n![keep](x)\n- [x] keep\n```\n"),
            "```\n![keep](x)\n- [x] keep\n```\n"
        );
    }
}
