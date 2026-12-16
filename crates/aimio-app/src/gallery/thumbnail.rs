//! 宫格卡片矢量缩略渲染（Phase-7 / ADR-0009）：与正文同一条 `render_document`
//! 管线，用缩放后的 `Typography`（字号/间距/列宽/页框同乘 s）在卡片纸内的缩略区
//! 实时重绘文档页首一屏；无位图、无截图缓存。排版基准跟随当前阅读偏好与主题。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use cpui::{IconName, Rect, Ui};

use crate::preview::code::{CodeCtx, CodeSession};
use crate::preview::document_theme::ReadingStyle;
use crate::preview::footnote::FootnoteIndex;
use crate::preview::lightbox::Lightbox;
use crate::preview::math::MathCache;
use crate::preview::md_image::remote::RemoteImages;
use crate::preview::mermaid::MermaidCache;

/// 解析文档缓存上限（按路径 + mtime 复用；LRU 逐出）。
const MAX_DOCS: usize = 128;
/// 缩略只解析文档前缀：页首一屏排版内容远小于此，避免长文档冷启动整篇解析。
const PREFIX_BYTES: usize = 64 * 1024;

/// 每帧由宫格从当前阅读偏好与主题推导的缩略渲染参数。
#[derive(Clone, Copy)]
pub(crate) struct ThumbParams {
    pub(crate) style: ReadingStyle,
    /// 当前正文列宽（全宽档按标准 820；`body_width::column_width`）。
    pub(crate) column: f32,
}

impl ThumbParams {
    pub(crate) fn page_width(&self) -> f32 {
        self.column + 2. * self.style.typo.page.margin_x
    }
}

/// 卡片缩略层：渲染状态 + 本帧参数（`card_view` 接收，快照/无缩略场景传 None）。
pub(crate) struct ThumbLayer<'a> {
    pub(crate) state: &'a mut ThumbState,
    pub(crate) params: &'a ThumbParams,
}

struct CachedDoc {
    modified: Option<SystemTime>,
    doc: Option<Rc<ThumbDoc>>,
    last_used: u64,
}

struct ThumbDoc {
    doc: aimio_md::Document,
    footnotes: Rc<FootnoteIndex>,
    /// 图片相对路径基准 = 文档所在目录。
    base: PathBuf,
}

/// 宫格缩略渲染状态（挂 `App.gallery_thumbs`；全部为有界缓存与独立会话）。
#[derive(Default)]
pub(crate) struct ThumbState {
    docs: HashMap<PathBuf, CachedDoc>,
    tick: u64,
    session: CodeSession,
    math: MathCache,
    mermaid: MermaidCache,
    remote: RemoteImages,
    lightbox: Lightbox,
}

impl ThumbState {
    /// 在卡片内 `area`（卡界坐标）渲染 `path` 文档的矢量缩略；返回是否已渲染
    /// （读不到 / 解析失败 / 空文档返回 false，由调用方决定占位）。
    pub(crate) fn render(
        &mut self,
        ui: &mut Ui<'_>,
        path: &Path,
        area: Rect,
        params: &ThumbParams,
    ) -> bool {
        if area.w < 8. || area.h < 8. {
            return false;
        }
        let Some(thumb) = self.load(path) else {
            return false;
        };
        if thumb.doc.blocks().is_empty() {
            return false;
        }
        let page_w = params.page_width().max(1.);
        let scale = area.w / page_w;
        let typo = params.style.typo.scaled(scale);
        let style = ReadingStyle {
            typo,
            still: true,
            ..params.style
        };
        // 远程图读取缓存目录；未命中时由 `style.still` 走占位（不联网）。
        self.remote.configure(None, aimio_config::cache_dir());
        let mut code = CodeCtx::new(
            &mut self.session,
            &mut self.math,
            &mut self.mermaid,
            &mut self.remote,
            &mut self.lightbox,
        );
        code.footnotes = Rc::clone(&thumb.footnotes);
        let (margin, top) = (typo.page.margin_x, typo.page.top);
        let content_w = (area.w - margin * 2.).max(1.);
        ui.column()
            .absolute()
            .left(area.x)
            .top(area.y)
            .w(area.w)
            .h(area.h)
            .overflow_hidden()
            // 缩略是纯视觉：整个子树禁用指针/键盘/可访问交互（控件不注册命中）。
            .disabled(true)
            .children(|ui| {
                ui.column().w_fill().pt(top).px(margin).children(|ui| {
                    crate::preview::md_thumb::render_thumbnail(
                        ui,
                        &thumb.base,
                        &thumb.doc,
                        &style,
                        &mut code,
                        content_w,
                        area.h,
                    );
                });
            });
        true
    }

    /// 按路径 + mtime 取解析结果；文件变更或首次读取时解析；LRU 控制在 128 篇内。
    fn load(&mut self, path: &Path) -> Option<Rc<ThumbDoc>> {
        let modified = std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok();
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some(cached) = self.docs.get_mut(path)
            && cached.modified == modified
        {
            cached.last_used = tick;
            return cached.doc.clone();
        }
        let parsed = parse_document(path).map(|(doc, base)| {
            let footnotes = Rc::new(FootnoteIndex::build(&doc));
            Rc::new(ThumbDoc {
                doc,
                footnotes,
                base,
            })
        });
        if self.docs.len() >= MAX_DOCS
            && let Some(oldest) = self
                .docs
                .iter()
                .min_by_key(|(_, cached)| cached.last_used)
                .map(|(path, _)| path.clone())
        {
            self.docs.remove(&oldest);
        }
        self.docs.insert(
            path.to_owned(),
            CachedDoc {
                modified,
                doc: parsed.clone(),
                last_used: tick,
            },
        );
        parsed
    }
}

/// 异常 / 不可预览文档的固定样式占位：白纸卡（卡名标题仍由卡片绘制）+ 居中通用
/// 文档图标，无常驻正文；未来按后缀识别的语言代码卡沿用这一结构。
pub(crate) fn render_placeholder(ui: &mut Ui<'_>, area: Rect) {
    if area.w < 8. || area.h < 8. {
        return;
    }
    let muted = ui.theme().muted_foreground;
    let icon = (area.w.min(area.h) * 0.24).clamp(12., 40.);
    ui.column()
        .absolute()
        .left(area.x)
        .top(area.y)
        .w(area.w)
        .h(area.h)
        .disabled(true)
        .items_center()
        .justify_center()
        .children(|ui| {
            ui.icon(IconName::FileText)
                .size(icon)
                .text_color(muted.alpha(0.55));
        });
}

/// 读文档前缀并解析 Markdown（去掉 UTF-8 BOM）；失败返回 None。
///
/// 只读前 64KiB：缩略只画页首一屏，长文档不再每次缓存未命中都整篇解析。
/// 截断可能切在 UTF-8 多字节字符中，只接受「末尾不完整字符」并丢弃之；
/// 正文中的非法 UTF-8 仍按不可读文档处理（返回 None 走占位卡）。
fn parse_document(path: &Path) -> Option<(aimio_md::Document, PathBuf)> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(PREFIX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    let truncated = bytes.len() > PREFIX_BYTES;
    if truncated {
        bytes.truncate(PREFIX_BYTES);
    }
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) if truncated && error.utf8_error().error_len().is_none() => {
            let valid = error.utf8_error().valid_up_to();
            let mut bytes = error.into_bytes();
            bytes.truncate(valid);
            String::from_utf8(bytes).ok()?
        }
        Err(_) => return None,
    };
    let text = text.trim_start_matches('\u{feff}');
    let doc = aimio_md::Document::parse(text).ok()?;
    let base = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    Some((doc, base))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aimio-thumb-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("temp dir");
        root
    }

    #[test]
    fn empty_or_missing_documents_are_rejected() {
        let root = temp_root("empty");
        let empty = root.join("empty.md");
        std::fs::write(&empty, "\u{feff}  \n").expect("write");
        let (doc, base) = parse_document(&empty).expect("empty parses");
        assert!(doc.blocks().is_empty());
        assert_eq!(base, root);
        assert!(parse_document(&root.join("missing.md")).is_none());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn prefix_parse_truncates_on_a_utf8_boundary() {
        let root = temp_root("prefix");
        let path = root.join("long.md");
        // 让 64KiB 截断点落在三字节汉字的第一个字节上；解析应成功且只保留合法前缀。
        let mut text = String::from("# 中文标题\n\n正文\n\n");
        let pad = PREFIX_BYTES - text.len() - 1;
        text.push_str(&"a".repeat(pad));
        text.push('中');
        text.push_str("之后正文\n");
        std::fs::write(&path, text).expect("write");
        let (doc, _) = parse_document(&path).expect("prefix parses");
        assert!(doc.source().len() < PREFIX_BYTES);
        assert!(doc.source().starts_with("# 中文标题"));
        std::fs::remove_dir_all(&root).ok();
    }

    /// A5 穿透：缩略内 SVG 画布/链接/文本全部不抢命中，点击仍落在卡片并打开文档。
    #[test]
    fn thumbnail_content_is_static_and_clicks_open_the_document() {
        let root = temp_root("click");
        std::fs::write(
            root.join("dot.svg"),
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300"><rect width="400" height="300" fill="#f00"/></svg>"##,
        )
        .expect("svg");
        let text = format!("![dot](dot.svg)\n\n{}\n", "[链接](#anchor) ".repeat(40));
        let doc_path = root.join("doc.md");
        std::fs::write(&doc_path, text).expect("doc");
        let setup = cpui_test::Setup::new()
            .size(1100, 800)
            .fonts(crate::preview::fonts::document_fonts());
        let mut harness = cpui_test::Harness::with(
            setup,
            crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
        );
        harness.settle();
        let rect = harness.get(cpui_test::Role::Button, "doc").rect();
        // 点击缩略区中央（正文首块 SVG 画布与链接段落覆盖其内）。
        harness.click_at((rect.x + rect.w / 2., rect.y + rect.h * 0.45));
        harness.settle();
        assert!(matches!(
            harness.app.main_view,
            crate::app::MainView::Document
        ));
        std::fs::remove_dir_all(&root).ok();
    }
}
