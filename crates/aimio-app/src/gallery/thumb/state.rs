//! 缩略图状态管理（Phase-7 重构）：解析文档缓存、独立渲染会话与错误占位。
//!
//! 状态挂 `App.gallery_thumbs`（`Rc<RefCell<ThumbStore>>`，与转场快照共享）。
//! 2026-12-17 起按 Q-145：按需后台预取 + 空闲 TTL / 字节与条数上限主动释放；
//! 不再随进程常驻不清理（见 `plans/q-145-gallery-thumb-prefetch.md`）。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use cpui::{IconName, Rect, Ui};

use super::scale::ThumbParams;
use crate::preview::code::{CodeCtx, CodeSession};
use crate::preview::footnote::FootnoteIndex;
use crate::preview::lightbox::Lightbox;
use crate::preview::math::MathCache;
use crate::preview::md_image::ImageCache;
use crate::preview::md_image::remote::RemoteImages;
use crate::preview::mermaid::MermaidCache;

/// 解析文档缓存条数上限（按路径 + mtime 复用；LRU 逐出）。
pub(crate) const MAX_DOCS: usize = 128;
/// 估算字节上限（单篇 ≈ 源前缀 × 2 + 固定开销），控制常驻内存。
const MAX_BYTES: usize = 12 * 1024 * 1024;
/// 单次后台预取任务上限（与缓存容量同量级，避免空转解析被立刻淘汰的文档）。
pub(crate) const PRELOAD_MAX: usize = 128;
/// 文档缓存空闲 TTL：超过此时长未使用（含预取后一直未渲染）即释放。
pub(crate) const DOC_IDLE_TTL: Duration = Duration::from_secs(300);
/// 文档缓存已空且整体空闲多久后释放辅助渲染会话缓存。
pub(crate) const AUX_IDLE_TTL: Duration = Duration::from_secs(600);
/// 帧内淘汰检查节流。
const EVICT_INTERVAL: Duration = Duration::from_secs(1);
/// 缩略只解析文档前缀：页首一屏排版内容远小于此，避免长文档冷启动整篇解析。
const PREFIX_BYTES: usize = 64 * 1024;
/// 单篇估算固定开销（AST/脚注/路径等）。
const DOC_FIXED_BYTES: usize = 2048;

struct CachedDoc {
    modified: Option<SystemTime>,
    doc: Option<Rc<ThumbDoc>>,
    last_used: u64,
    last_used_at: Instant,
    bytes: usize,
}

struct ThumbDoc {
    doc: aimio_md::Document,
    footnotes: Rc<FootnoteIndex>,
    /// 图片相对路径基准 = 文档所在目录。
    base: PathBuf,
}

/// 缩略图状态管理器（有界文档缓存 + 独立渲染会话 + 后台预取）。
#[derive(Default)]
pub(crate) struct ThumbStore {
    docs: HashMap<PathBuf, CachedDoc>,
    tick: u64,
    total_bytes: usize,
    pub(super) last_activity: Option<Instant>,
    last_evict: Option<Instant>,
    pub(super) aux_cleared: bool,
    pub(super) prefetch: super::prefetch::PrefetchState,
    /// mtime 校验节流（审计 16·14）：每秒最多一次真实 `fs::metadata`——
    /// 20 卡 × 60fps ≈ 1200 stat/s 是纯空转；文件变化一秒内被感知。
    last_stat: Option<Instant>,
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
        self.last_activity = Some(Instant::now());
        self.aux_cleared = false;
        if thumb.doc.blocks().is_empty() {
            return false;
        }
        let scale = params.at(area);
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
        let margin = scale.margin;
        let top = scale.top;
        let content_w = scale.content_w;
        let view_h = scale.view_h;
        let style = scale.style;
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
                    super::render::render(
                        ui,
                        &thumb.base,
                        &thumb.doc,
                        &style,
                        &mut code,
                        content_w,
                        view_h,
                    );
                });
            });
        true
    }

    /// 按路径 + mtime 取解析结果；文件变更或首次读取时解析；受条数/字节上限约束。
    fn load(&mut self, path: &Path) -> Option<Rc<ThumbDoc>> {
        let now = Instant::now();
        let stat_allowed = self
            .last_stat
            .is_none_or(|at| now.duration_since(at).as_secs_f32() >= 1.0);
        if stat_allowed {
            self.last_stat = Some(now);
        }
        let modified = if stat_allowed {
            std::fs::metadata(path)
                .and_then(|meta| meta.modified())
                .ok()
        } else {
            // 节流窗口内沿用缓存里的 mtime：未缓存的路径取 None，照常走解析分支。
            self.docs.get(path).and_then(|cached| cached.modified)
        };
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some(cached) = self.docs.get_mut(path)
            && cached.modified == modified
        {
            cached.last_used = tick;
            cached.last_used_at = now;
            self.last_activity = Some(now);
            self.aux_cleared = false;
            return cached.doc.clone();
        }
        let parsed = parse_document(path).map(wrap_parsed);
        self.insert_at(path.to_owned(), modified, parsed, tick, now);
        self.last_activity = Some(now);
        self.aux_cleared = false;
        self.docs.get(path).and_then(|cached| cached.doc.clone())
    }

    /// 预取结果落地：同路径同 mtime 已在缓存则跳过；否则替换并受上限约束。
    pub(super) fn insert_prefetched(
        &mut self,
        path: PathBuf,
        modified: Option<SystemTime>,
        parsed: Option<(aimio_md::Document, PathBuf)>,
        now: Instant,
    ) {
        if let Some(cached) = self.docs.get(&path) {
            let up_to_date = cached.modified == modified
                && matches!((&cached.doc, &parsed), (Some(_), Some(_)) | (None, None));
            if up_to_date {
                return;
            }
        }
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        let parsed = parsed.map(wrap_parsed);
        self.insert_at(path, modified, parsed, tick, now);
        self.last_activity = Some(now);
        self.aux_cleared = false;
    }

    fn insert_at(
        &mut self,
        path: PathBuf,
        modified: Option<SystemTime>,
        parsed: Option<Rc<ThumbDoc>>,
        tick: u64,
        now: Instant,
    ) {
        if let Some(old) = self.docs.remove(&path) {
            self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
        }
        let bytes = doc_bytes(&parsed);
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        self.docs.insert(
            path,
            CachedDoc {
                modified,
                doc: parsed,
                last_used: tick,
                last_used_at: now,
                bytes,
            },
        );
        self.enforce_bounds();
    }

    fn remove_doc(&mut self, path: &Path) {
        if let Some(old) = self.docs.remove(path) {
            self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
        }
    }

    /// 条数 / 字节上限淘汰：按最久未使用（tick）逐出。
    fn enforce_bounds(&mut self) {
        while self.docs.len() > MAX_DOCS || self.total_bytes > MAX_BYTES {
            let Some(oldest) = self
                .docs
                .iter()
                .min_by_key(|(_, cached)| cached.last_used)
                .map(|(path, _)| path.clone())
            else {
                break;
            };
            self.remove_doc(&oldest);
        }
    }

    /// 主动释放：过期空闲文档 + 条数/字节上限；缓存全空且空闲超 TTL 时重置辅助缓存。
    pub(super) fn evict_idle(&mut self, now: Instant) {
        let expired: Vec<PathBuf> = self
            .docs
            .iter()
            .filter(|(_, cached)| {
                now.saturating_duration_since(cached.last_used_at) >= DOC_IDLE_TTL
            })
            .map(|(path, _)| path.clone())
            .collect();
        for path in expired {
            self.remove_doc(&path);
        }
        self.enforce_bounds();
        let idle = self
            .last_activity
            .is_none_or(|at| now.saturating_duration_since(at) >= AUX_IDLE_TTL);
        if self.docs.is_empty() && idle && !self.aux_cleared {
            self.clear_aux();
            self.aux_cleared = true;
        }
    }

    pub(super) fn cached_paths(&self) -> HashSet<PathBuf> {
        self.docs.keys().cloned().collect()
    }

    #[cfg(test)]
    pub(crate) fn aux_cleared(&self) -> bool {
        self.aux_cleared
    }

    /// 距离下一次定时清理的剩余时间（无待清理缓存返回 None）。
    pub(super) fn next_cleanup_in(&self, now: Instant) -> Option<Duration> {
        if let Some(deadline) = self
            .docs
            .values()
            .map(|cached| cached.last_used_at + DOC_IDLE_TTL)
            .min()
        {
            return Some(deadline.saturating_duration_since(now));
        }
        if self.aux_cleared {
            return None;
        }
        self.last_activity
            .map(|at| (at + AUX_IDLE_TTL).saturating_duration_since(now))
    }

    /// 帧内节流检查：每秒最多执行一次淘汰。
    pub(super) fn maybe_evict(&mut self, now: Instant) {
        let due = self
            .last_evict
            .is_none_or(|at| now.saturating_duration_since(at) >= EVICT_INTERVAL);
        if !due {
            return;
        }
        self.last_evict = Some(now);
        self.evict_idle(now);
    }

    /// 释放独立渲染会话与附图缓存（代码高亮 / 公式 / Mermaid / 本地与远程图片）。
    fn clear_aux(&mut self) {
        self.session = CodeSession::default();
        self.math = MathCache::default();
        self.mermaid = MermaidCache::default();
        self.remote = RemoteImages::default();
        self.images = ImageCache::default();
        self.docs.shrink_to_fit();
    }

    /// 点击工作区：登记一次后台预取请求（下一帧 UI 线程启动工作线程）。
    pub(crate) fn request_workspace(&mut self, root: PathBuf) {
        self.prefetch.pending_workspace = Some(root);
    }

    #[cfg(test)]
    pub(crate) fn cached_docs(&self) -> usize {
        self.docs.len()
    }
}

fn wrap_parsed((doc, base): (aimio_md::Document, PathBuf)) -> Rc<ThumbDoc> {
    let footnotes = Rc::new(FootnoteIndex::build(&doc));
    Rc::new(ThumbDoc {
        doc,
        footnotes,
        base,
    })
}

fn doc_bytes(doc: &Option<Rc<ThumbDoc>>) -> usize {
    match doc {
        Some(thumb) => thumb.doc.source().len().saturating_mul(2) + DOC_FIXED_BYTES,
        None => 64,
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
