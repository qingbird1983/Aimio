//! 缩略图状态（Q-158）：仅当前激活目录的解析结果缓存 + 骨架→真实淡入状态机。
//!
//! 状态挂 `App.gallery_thumbs`（`Rc<RefCell<ThumbStore>>`，与转场快照共享）。
//! 只保存当前宫格目录视图所需文档（根文档 + 文件夹卡前纸）；切目录/离开宫格由
//! `prefetch::poll` 原地 `clear_all` 并取消在途任务。未命中不再同步解析：先画固定骨架，
//! 后台解析结果经 `prefetch` 回传后按帧时钟 180ms 交叉淡化。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use cpui::{IconName, Rect, Ui};

use super::scale::ThumbParams;
use crate::preview::code::{CodeCtx, CodeSession};
use crate::preview::footnote::FootnoteIndex;
use crate::preview::lightbox::Lightbox;
use crate::preview::math::MathCache;
use crate::preview::md_image::ImageCache;
use crate::preview::md_image::remote::RemoteImages;
use crate::preview::mermaid::MermaidCache;

/// 当前目录缓存条数上限（单目录直接子项；超出部分停在骨架）。
pub(crate) const MAX_DOCS: usize = 128;
/// 当前目录缓存估算字节上限；任务队列与缓存共用同一预算。
pub(crate) const MAX_BYTES: usize = 12 * 1024 * 1024;
/// 缩略只解析文档前缀：页首一屏排版内容远小于此，避免长文档冷启动整篇解析。
pub(crate) const PREFIX_BYTES: usize = 64 * 1024;
/// 单篇估算固定开销（AST/脚注/路径等）。
pub(crate) const DOC_FIXED_BYTES: usize = 2048;
/// 就绪后的交叉淡化时长（Q-158）。
pub(crate) const REVEAL: Duration = Duration::from_millis(180);

struct CachedDoc {
    modified: Option<SystemTime>,
    doc: Option<Rc<ThumbDoc>>,
    bytes: usize,
    /// 就绪帧时钟（`ui.elapsed`）；用于 180ms 淡入进度。`None` 视为立即显示。
    revealed_at: Option<Duration>,
}

struct ThumbDoc {
    doc: aimio_md::Document,
    /// 统一富文档模型（Phase-12 W3 基座缩略路径；导入失败为 None，回退旧路径）。
    rich: Option<aimio_richtext::RichDoc>,
    footnotes: Rc<FootnoteIndex>,
    /// 图片相对路径基准 = 文档所在目录。
    base: PathBuf,
    /// 基座排版缓存（每文档独立持有：base_path 固定，跨卡片互不清空）。
    cache: std::cell::RefCell<crate::md_base::LayoutCache>,
}

/// 统一模型导入 + 缩略跳过文首 H1（卡片已用文件名作标题，避免两层重复）。
fn build_thumb_rich(doc: &aimio_md::Document) -> Option<aimio_richtext::RichDoc> {
    use aimio_richtext::BlockKind;
    let mut rich = aimio_richtext::import_document(doc, doc.source()).ok()?;
    let mut skip = None;
    for (index, block) in rich.blocks.iter().enumerate() {
        match &block.kind {
            BlockKind::Frontmatter { .. } | BlockKind::Definition { .. } => {}
            BlockKind::Heading { level: 1 } => {
                skip = Some(index);
                break;
            }
            _ => break,
        }
    }
    if let Some(index) = skip {
        rich.blocks.remove(index);
    }
    Some(rich)
}

/// 缩略图状态管理器（有界当前目录文档缓存 + 独立渲染会话 + 后台加载）。
#[derive(Default)]
pub(crate) struct ThumbStore {
    /// 当前绑定的宫格目录（`None` = 未进入宫格/已离场，缓存应为空）。
    pub(super) dir: Option<PathBuf>,
    docs: HashMap<PathBuf, CachedDoc>,
    total_bytes: usize,
    pub(super) prefetch: super::prefetch::PrefetchState,
    session: CodeSession,
    math: MathCache,
    mermaid: MermaidCache,
    remote: RemoteImages,
    /// still 模式下所有 `lightbox.open` 都被 `!colors.still` 拦截——字段只为满足
    /// `CodeCtx` 的结构（审计 16 备忘：恒空的死状态，加注释防止误以为在用）。
    #[allow(dead_code)]
    lightbox: Lightbox,
    /// 本地图缓存（审计 16·11）：显式持有，转场快照的新 Context 不再打空。
    images: ImageCache,
}

impl ThumbStore {
    /// 每帧开头推进图片缓存 pass（同帧多图不触发淘汰瀑布；见 `md_image::cache`）。
    pub(crate) fn begin_frame(&mut self) {
        self.images.begin_frame();
    }

    /// 在卡片内 `area`（卡界坐标）渲染 `path` 的矢量缩略；返回是否已处理
    /// （`true` = 已画骨架/就绪内容；`false` = 解析失败或空文档，由调用方画异常图标占位）。
    ///
    /// 未命中缓存只画固定骨架，绝不在这里读盘解析（同步解析会卡 UI 帧，见 Q-158）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render(
        &mut self,
        ui: &mut Ui<'_>,
        path: &Path,
        area: Rect,
        params: &ThumbParams,
        now: Duration,
        animate: bool,
    ) -> bool {
        if area.w < 8. || area.h < 8. {
            return false;
        }
        let ready: Option<Rc<ThumbDoc>> = match self.docs.get(path) {
            Some(cached) => match &cached.doc {
                Some(doc) => Some(Rc::clone(doc)),
                // 解析失败/空文档：保留旧的异常居中图标占位。
                None => return false,
            },
            // 尚未解析完成（后台任务在途）：画固定骨架，等待淡入。
            None => None,
        };
        let progress = match &ready {
            Some(_) if animate => self
                .docs
                .get(path)
                .and_then(|cached| cached.revealed_at)
                .map(|at| {
                    (now.saturating_sub(at).as_secs_f32() / REVEAL.as_secs_f32()).clamp(0., 1.)
                })
                .unwrap_or(1.),
            _ => 1.,
        };
        // 骨架层：未就绪全显；淡入中随进度退场（始终声明，固定外层兄弟顺序，P-032）。
        super::skeleton::render(ui, area, if ready.is_some() { 1. - progress } else { 1. });
        // 真实层：始终声明同位置外层容器（未就绪时为空容器 opacity 0），避免条件增删兄弟节点。
        let visible = ready.is_some();
        let fade = if visible { progress } else { 0. };
        ui.column()
            .absolute()
            .left(area.x)
            .top(area.y)
            .w(area.w)
            .h(area.h)
            .overflow_hidden()
            .disabled(true)
            .opacity(fade)
            .children(|ui| {
                let Some(thumb) = ready else {
                    return;
                };
                if thumb.doc.blocks().is_empty() {
                    return;
                }
                let scale = params.at(area);
                if params.base_enabled
                    && let Some(rich) = thumb.rich.as_ref()
                {
                    super::base_render::render_base(ui, &thumb.cache, rich, &scale);
                    return;
                }
                // 远程图只读缓存目录；未命中由 `style.still` 走占位（不联网）。
                self.remote.configure(None, aimio_config::cache_dir());
                let mut code = CodeCtx::new(
                    &mut self.session,
                    &mut self.math,
                    &mut self.mermaid,
                    &mut self.remote,
                    &mut self.lightbox,
                    &mut self.images,
                );
                code.footnotes = Rc::clone(&thumb.footnotes);
                // 缩略行数预算（审计 16·8）：首块无条件渲染、顶层裁剪管不到块内——
                // 一屏约 24 行代码 / 12 行表格，超出部分留在纸外不声明。
                code.max_code_lines = Some(24);
                code.max_table_rows = Some(12);
                ui.column()
                    .w_fill()
                    .pt(scale.top)
                    .px(scale.margin)
                    .children(|ui| {
                        super::render::render(
                            ui,
                            &thumb.base,
                            &thumb.doc,
                            &scale.style,
                            &mut code,
                            scale.content_w,
                            scale.view_h,
                        );
                    });
            });
        if visible && progress < 1. && animate {
            ui.request_repaint();
        }
        true
    }

    /// 后台结果落地：仅当路径仍在当前目录任务列表内；同路径同 mtime 已缓存则跳过。
    pub(super) fn insert_prefetched(
        &mut self,
        path: PathBuf,
        modified: Option<SystemTime>,
        parsed: Option<(aimio_md::Document, PathBuf)>,
        now: Duration,
    ) {
        if let Some(cached) = self.docs.get(&path) {
            let up_to_date = cached.modified == modified
                && matches!((&cached.doc, &parsed), (Some(_), Some(_)) | (None, None));
            if up_to_date {
                return;
            }
        }
        let doc = parsed.and_then(|(doc, base)| {
            if doc.blocks().is_empty() {
                return None;
            }
            let footnotes = Rc::new(FootnoteIndex::build(&doc));
            let rich = build_thumb_rich(&doc);
            let mut cache = crate::md_base::LayoutCache::default();
            cache.set_base_path(Some(base.clone()));
            Some(Rc::new(ThumbDoc {
                doc,
                rich,
                footnotes,
                base,
                cache: std::cell::RefCell::new(cache),
            }))
        });
        let bytes = match &doc {
            Some(thumb) => thumb.doc.source().len().saturating_mul(3) + DOC_FIXED_BYTES,
            None => 64,
        };
        if let Some(old) = self.docs.remove(&path) {
            self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
        }
        self.docs.insert(
            path,
            CachedDoc {
                modified,
                doc,
                bytes,
                revealed_at: Some(now),
            },
        );
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        self.enforce_bounds();
    }

    pub(super) fn has_doc(&self, path: &Path) -> bool {
        self.docs.contains_key(path)
    }

    fn remove_doc(&mut self, path: &Path) {
        if let Some(old) = self.docs.remove(path) {
            self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
        }
    }

    /// 只保留当前目录任务列表中的缓存（扫描树变化/换目录后清理）。
    pub(super) fn retain_docs(&mut self, tasks: &[PathBuf]) {
        let keep: HashSet<&PathBuf> = tasks.iter().collect();
        let mut removed = 0usize;
        self.docs.retain(|path, cached| {
            if keep.contains(path) {
                true
            } else {
                removed += cached.bytes;
                false
            }
        });
        self.total_bytes = self.total_bytes.saturating_sub(removed);
    }

    /// 供后台 mtime 校验的缓存快照（路径 + 当前记录的 modified）。
    pub(super) fn stat_marks(&self, tasks: &[PathBuf]) -> Vec<(PathBuf, Option<SystemTime>)> {
        tasks
            .iter()
            .filter_map(|path| {
                self.docs
                    .get(path.as_path())
                    .map(|cached| (path.clone(), cached.modified))
            })
            .collect()
    }

    /// 应用后台校验结果：只有缓存记录仍与校验时的旧值一致才移除（审计 20·5）。
    pub(super) fn apply_stale_marks(&mut self, stale: Vec<(PathBuf, Option<SystemTime>)>) {
        for (path, old) in stale {
            if self
                .docs
                .get(&path)
                .is_some_and(|cached| cached.modified == old)
            {
                self.remove_doc(&path);
            }
        }
    }

    /// 容量兜底：超条数/估算字节上限时淘汰最早就绪的条目。
    fn enforce_bounds(&mut self) {
        while self.docs.len() > MAX_DOCS || self.total_bytes > MAX_BYTES {
            let Some(oldest) = self
                .docs
                .iter()
                .min_by_key(|(_, cached)| cached.revealed_at)
                .map(|(path, _)| path.clone())
            else {
                break;
            };
            self.remove_doc(&oldest);
        }
    }

    /// 原地清空：当前目录文档缓存 + 辅助渲染缓存 + 取消在途任务（Q-158）。
    pub(super) fn clear_all(&mut self) {
        self.prefetch.cancel();
        self.docs.clear();
        self.docs.shrink_to_fit();
        self.total_bytes = 0;
        self.session = CodeSession::default();
        self.math = MathCache::default();
        self.mermaid = MermaidCache::default();
        self.remote = RemoteImages::default();
        self.images = ImageCache::default();
    }

    #[cfg(test)]
    pub(crate) fn cached_docs(&self) -> usize {
        self.docs.len()
    }

    #[cfg(test)]
    pub(crate) fn cached_paths(&self) -> HashSet<PathBuf> {
        self.docs.keys().cloned().collect()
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
            crate::ui::icons::icon(ui, IconName::FileText, icon, muted.alpha(0.55));
        });
}

/// 读文档前缀并解析 Markdown（去掉 UTF-8 BOM）；失败返回 None。
///
/// 只读前 64KiB：缩略只画页首一屏，长文档不再每次缓存未命中都整篇解析。
/// 截断可能切在 UTF-8 多字节字符中，只接受「末尾不完整字符」并丢弃之；
/// 正文中的非法 UTF-8 仍按不可读文档处理（返回 None 走占位卡）。
pub(crate) fn parse_document(path: &Path) -> Option<(aimio_md::Document, PathBuf)> {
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
#[path = "state_tests.rs"]
mod tests;
