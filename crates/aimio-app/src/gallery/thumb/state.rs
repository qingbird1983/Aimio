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

use cpui::{Rect, Ui};

use super::scale::{ThumbParams, ThumbScale};

// 缩略缓存预算与淡入窗口规格在 `aimio-gallery`；此处重导出并保留 App 缓存/渲染。
pub(crate) use aimio_gallery::{MAX_BYTES, MAX_DOCS, PREFIX_BYTES, REVEAL, estimate_doc_bytes};

/// 拉宽/拉窄停止多久后开始按新尺寸逐批重排缩略图（[规范 12](../../../docs/design/standards/12-interaction-first.md)）。
const RESIZE_SETTLE: Duration = Duration::from_millis(120);
/// 停止后每帧最多重排的缩略图数：用旧尺寸冻结缩放顶上，逐帧换新尺寸不卡主线程。
const REFLOW_BUDGET: u32 = 2;

/// 稳定态最后一次按 `area` 排版的缩略图基准（拖动期间按此冻结并随卡片整体缩放）。
#[derive(Clone, Copy)]
struct FrozenThumb {
    area_w: f32,
    area_h: f32,
    scale: ThumbScale,
}

struct CachedDoc {
    modified: Option<SystemTime>,
    doc: Option<Rc<ThumbDoc>>,
    bytes: usize,
    /// 就绪帧时钟（`ui.elapsed`）；用于 180ms 淡入进度。`None` 视为立即显示。
    revealed_at: Option<Duration>,
}

struct ThumbDoc {
    /// 统一富文档模型（只保留它；原 `Document`/AST 导入后即丢弃，Q-166）。
    rich: Option<aimio_markdown::document::RichDoc>,
    /// 基座排版缓存（每文档独立持有：base_path 固定，跨卡片互不清空）。
    cache: std::cell::RefCell<crate::md_base::LayoutCache>,
}

/// 统一模型导入 + 缩略跳过文首 H1（卡片已用文件名作标题，避免两层重复）。
/// 在后台预取线程调用，UI 线程只接收构造好的 `RichDoc`。
pub(super) fn build_thumb_rich(
    doc: &aimio_markdown::parse::Document,
) -> Option<aimio_markdown::document::RichDoc> {
    use aimio_markdown::document::BlockKind;
    let mut rich = aimio_markdown::document::import_document(doc, doc.source()).ok()?;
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
    /// 每张卡稳定态的最后排版基准；拖动窗口/侧栏时用于冻结缩放。
    frozen: HashMap<PathBuf, FrozenThumb>,
    /// 上一帧网格体宽（用于检测窗口/侧栏尺寸变化）。
    last_body: Option<f32>,
    /// 最近一次尺寸变化时刻（帧时钟）。
    last_resize_at: Option<Duration>,
    /// 正在拉宽/拉窄（或刚停、尚未到稳定判定）：缩略图只冻结缩放，不重排。
    resizing: bool,
    /// 稳定后本帧还能重排几张旧宽度缩略图。
    reflow_budget: u32,
    /// 图片卡缩略图（Phase-28；不进入 md 文档缓存）。
    images: super::image::ImageThumbs,
}

impl ThumbStore {
    /// 每帧帧首由宫格调用：更新「正在调整尺寸 / 已稳定」状态；返回需要在多久后补一帧
    /// 让稳定判定落地（拖动停止后自动重排缩略图）。
    pub(crate) fn begin_frame(&mut self, now: Duration, body: f32) -> Option<Duration> {
        let Some(previous) = self.last_body else {
            self.last_body = Some(body);
            self.resizing = false;
            self.reflow_budget = REFLOW_BUDGET;
            return None;
        };
        if (previous - body).abs() > 0.5 {
            self.last_body = Some(body);
            self.last_resize_at = Some(now);
            self.resizing = true;
        } else if self.resizing
            && self
                .last_resize_at
                .is_some_and(|at| now.saturating_sub(at) >= RESIZE_SETTLE)
        {
            self.resizing = false;
            self.last_resize_at = None;
        }
        if self.resizing {
            let at = self.last_resize_at.unwrap_or(now);
            let remaining = RESIZE_SETTLE
                .saturating_sub(now.saturating_sub(at))
                .max(Duration::from_millis(1));
            return Some(remaining);
        }
        self.reflow_budget = REFLOW_BUDGET;
        None
    }

    /// 当前是否处于改宽冻结期（Q-212）：期间缩略图只整体缩放、不重排；
    /// 预取据此暂停任务窗口更新与后台加载，让位用户拖动（规范 12）。
    pub(crate) fn is_resizing(&self) -> bool {
        self.resizing
    }

    /// 图片卡缩略图（Phase-28）：后台解码，未就绪画类型占位；状态随本 store 生命周期清空。
    pub(crate) fn render_image(&mut self, ui: &mut Ui<'_>, path: &Path, area: Rect, defer: bool) {
        self.images.render(ui, path, area, defer);
    }

    /// 在卡片内 `area`（卡界坐标）渲染 `path` 的矢量缩略；返回是否已处理
    /// （`true` = 已画骨架/就绪内容；`false` = 解析失败或空文档，由调用方画异常图标占位）。
    ///
    /// 未命中缓存只画固定骨架，绝不在这里读盘解析（同步解析会卡 UI 帧，见 Q-158）。
    /// 窗口/侧栏调整尺寸期间不重排：用上次基准 `ThumbScale` 布局，经 cpui 容器
    /// `.scale(factor)` 只做整体缩放跟随卡片；停止后按帧预算逐张重排新尺寸。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render(
        &mut self,
        ui: &mut Ui<'_>,
        path: &Path,
        area: Rect,
        params: &ThumbParams,
        now: Duration,
        animate: bool,
        defer: bool,
        remote: Option<&mut crate::md_base::remote::RemoteImages>,
    ) -> bool {
        if area.w < 8. || area.h < 8. {
            return false;
        }
        let ready: Option<Rc<ThumbDoc>> = if defer {
            // 转场期间只画骨架：矢量缩略图排版/绘制留给转场结束后的帧。
            None
        } else {
            match self.docs.get(path) {
                Some(cached) => match &cached.doc {
                    Some(doc) => Some(Rc::clone(doc)),
                    // 解析失败/空文档：保留旧的异常居中图标占位。
                    None => return false,
                },
                // 尚未解析完成（后台任务在途）：画固定骨架，等待淡入。
                None => None,
            }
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
        let (draw_scale, factor) = if ready.is_none() {
            (None, 1.0)
        } else {
            let fresh = params.at(area);
            let frozen = self.frozen.get(path).copied();
            let size_changed = frozen.is_some_and(|thumb| {
                (thumb.area_w - area.w).abs() > 0.25 || (thumb.area_h - area.h).abs() > 0.25
            });
            let scaled = |thumb: &FrozenThumb| (area.w / thumb.area_w.max(1.)).clamp(0.05, 16.0);
            if self.resizing {
                match frozen {
                    Some(thumb) => (Some(thumb.scale), scaled(&thumb)),
                    None => {
                        self.frozen.insert(
                            path.to_path_buf(),
                            FrozenThumb {
                                area_w: area.w,
                                area_h: area.h,
                                scale: fresh,
                            },
                        );
                        (Some(fresh), 1.0)
                    }
                }
            } else if size_changed && frozen.is_some() {
                let thumb = frozen.expect("checked above");
                if self.reflow_budget > 0 {
                    self.reflow_budget -= 1;
                    self.frozen.insert(
                        path.to_path_buf(),
                        FrozenThumb {
                            area_w: area.w,
                            area_h: area.h,
                            scale: fresh,
                        },
                    );
                    (Some(fresh), 1.0)
                } else {
                    // 稳定后的重排逐帧分摊：本帧继续冻结缩放，下一帧继续补。
                    ui.request_repaint();
                    (Some(thumb.scale), scaled(&thumb))
                }
            } else {
                self.frozen.insert(
                    path.to_path_buf(),
                    FrozenThumb {
                        area_w: area.w,
                        area_h: area.h,
                        scale: fresh,
                    },
                );
                (Some(fresh), 1.0)
            }
        };
        let mut container = ui
            .column()
            .absolute()
            .left(area.x)
            .top(area.y)
            .w(area.w)
            .h(area.h)
            .overflow_hidden()
            .disabled(true)
            .opacity(fade);
        if (factor - 1.0).abs() > 0.001 {
            container = container.scale(factor);
        }
        container.children(|ui| {
            let Some(thumb) = ready else {
                return;
            };
            let Some(scale) = draw_scale else {
                return;
            };
            if let Some(rich) = thumb.rich.as_ref() {
                super::base_render::render_base(ui, &thumb.cache, rich, &scale, remote);
            }
        });
        if visible && progress < 1. && animate {
            ui.request_repaint();
        }
        true
    }

    /// 后台结果落地（测试用/兼容入口）：统一模型导入在此完成；真实预取走
    /// [`Self::insert_prefetched_rich`]（导入已在后台线程完成，UI 帧不做重活）。
    #[cfg(test)]
    pub(super) fn insert_prefetched(
        &mut self,
        path: PathBuf,
        modified: Option<SystemTime>,
        parsed: Option<(aimio_markdown::parse::Document, PathBuf)>,
        now: Duration,
    ) {
        let rich = parsed.and_then(|(doc, base)| {
            if doc.blocks().is_empty() {
                return None;
            }
            build_thumb_rich(&doc).map(|rich| (rich, base))
        });
        self.insert_prefetched_rich(path, modified, rich, now);
    }

    /// 后台结果落地：仅当路径仍在当前目录任务列表内；同路径同 mtime 已缓存则跳过。
    pub(super) fn insert_prefetched_rich(
        &mut self,
        path: PathBuf,
        modified: Option<SystemTime>,
        rich: Option<(aimio_markdown::document::RichDoc, PathBuf)>,
        now: Duration,
    ) {
        let has_rich = rich.is_some();
        if let Some(cached) = self.docs.get(&path) {
            let up_to_date = cached.modified == modified
                && matches!((&cached.doc, has_rich), (Some(_), true) | (None, false));
            if up_to_date {
                return;
            }
        }
        let source_len = rich.as_ref().map_or(0, |(rich, _)| rich.source.len());
        let doc = rich.map(|(rich, base)| {
            let mut cache = crate::md_base::LayoutCache::default();
            cache.set_base_path(Some(base));
            Rc::new(ThumbDoc {
                rich: Some(rich),
                cache: std::cell::RefCell::new(cache),
            })
        });
        let bytes = match &doc {
            Some(_) => estimate_doc_bytes(source_len),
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
        self.frozen.remove(path);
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
        self.frozen.retain(|path, _| keep.contains(path));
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
        self.frozen.clear();
        self.images.clear();
        self.last_body = None;
        self.last_resize_at = None;
        self.resizing = false;
        self.reflow_budget = 0;
    }

    /// 是否仍有在途缩略图预取（测试等待卡片画面稳定用）。
    pub(crate) fn prefetch_in_flight(&self) -> bool {
        self.prefetch.in_flight()
    }

    /// 是否有图片缩略在后台解码（测试等待判据）。
    pub(crate) fn images_pending(&self) -> bool {
        self.images.pending()
    }

    #[cfg(test)]
    pub(crate) fn cached_docs(&self) -> usize {
        self.docs.len()
    }

    #[cfg(test)]
    pub(crate) fn cached_bytes(&self) -> usize {
        self.total_bytes
    }

    #[cfg(test)]
    pub(crate) fn task_count(&self) -> usize {
        self.prefetch.tasks.len()
    }

    #[cfg(test)]
    pub(crate) fn cached_paths(&self) -> HashSet<PathBuf> {
        self.docs.keys().cloned().collect()
    }
}

/// 异常 / 不可预览文档的固定样式占位：白纸卡（卡名标题仍由卡片绘制）+ 居中通用
/// 文档图标，无常驻正文。
pub(crate) fn render_placeholder(ui: &mut Ui<'_>, area: Rect) {
    render_placeholder_kind(ui, area, aimio_workspace::FileKind::Text);
}

/// 类型占位卡（Phase-28）：文本/代码卡沿用占位结构，图标按文件属性类别（`file_kind`）取。
pub(crate) fn render_placeholder_kind(
    ui: &mut Ui<'_>,
    area: Rect,
    kind: aimio_workspace::FileKind,
) {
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
            crate::ui::icons::icon(
                ui,
                crate::ui::icons::file_kind_icon(kind),
                icon,
                muted.alpha(0.55),
            );
        });
}

/// 缩略预览目标视觉行数（不含空行）：卡片缩略视口约 25–43 视觉行（含排版/绘制余量），
/// 64 行留出约 1.5–2× 向下余量；达到后仍会读完当前块到空行/受保护块闭合边界，
/// 避免切在段落/图片组一半导致丢块与下半段空白。
const THUMB_PREVIEW_ROWS: usize = 64;

/// 读文档前缀并解析 Markdown（去掉 UTF-8 BOM）；失败返回 None。
///
/// 读取上限防超大单块（固定 64KiB 只作安全阀），但只把**填满缩略视口所需的首页片段**
/// 交给解析并常驻（`preview_prefix_len`），长文档不会把整段前缀留在缩略缓存里。
/// 截断可能切在 UTF-8 多字节字符中，只接受「末尾不完整字符」并丢弃之；
/// 正文中的非法 UTF-8 仍按不可读文档处理（返回 None 走占位卡）。
pub(crate) fn parse_document(path: &Path) -> Option<(aimio_markdown::parse::Document, PathBuf)> {
    let text = read_preview_source(path)?;
    let text = text.trim_start_matches('\u{feff}');
    let doc = aimio_markdown::parse::Document::parse(text).ok()?;
    let base = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    Some((doc, base))
}

/// 按行读取直到填满缩略首页（`preview_prefix_len` 给出停止位置）即停，不读整篇；
/// `PREFIX_BYTES` 只作超大单块的读取安全阀。截断可能切在 UTF-8 多字节字符中，
/// 只接受「末尾不完整字符」并丢弃之；正文中的非法 UTF-8 仍按不可读文档处理。
fn read_preview_source(path: &Path) -> Option<String> {
    use std::io::{BufRead, BufReader, Read};
    let file = std::fs::File::open(path).ok()?;
    // Take 把单行无换行超大文件也限制在安全阀内，不会把整行/整篇读进内存。
    let mut reader = BufReader::new(file).take(PREFIX_BYTES as u64 + 1);
    let mut bytes = Vec::new();
    let mut line = Vec::new();
    let mut truncated = false;
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line).ok()? == 0 {
            break;
        }
        let remain = PREFIX_BYTES.saturating_sub(bytes.len());
        if line.len() > remain {
            bytes.extend_from_slice(&line[..remain]);
            truncated = true;
            break;
        }
        bytes.extend_from_slice(&line);
        let text = std::str::from_utf8(&bytes).ok()?;
        let keep = aimio_markdown::parse::preview_prefix_len(text, THUMB_PREVIEW_ROWS);
        if keep < bytes.len() {
            bytes.truncate(keep);
            break;
        }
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
    Some(text)
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
