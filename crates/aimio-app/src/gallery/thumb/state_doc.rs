//! 缩略图部门 · 文档条目的后台结果落地、缓存管理与离屏栅格化（自 `state.rs` 拆出守体积）。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use aimio_markdown::document::RichDoc;
use cpui::Ui;

use super::super::raster;
use super::super::scale::{ThumbParams, ThumbVariant};
use super::{Entry, RemoteRetry, State, ThumbBitmap, ThumbKind, ThumbStore, bitmap_bytes};

impl ThumbStore {
    /// 文档离屏栅格化（一次成固定低清档位图）；远程徽标未决时保留 RichDoc 下轮补图。
    pub(super) fn rasterize_entry(
        &mut self,
        ui: &mut Ui<'_>,
        path: &Path,
        variant: ThumbVariant,
        params: &ThumbParams,
        now: Duration,
        remote: Option<&mut crate::md_base::remote::RemoteImages>,
    ) {
        let Some(entry) = self.entries.get_mut(path) else {
            return;
        };
        let taken = std::mem::replace(&mut entry.state, State::DocFailed);
        let (rich, base, old_image) = match taken {
            State::DocPending { rich, base } => (rich, base, None),
            State::Ready {
                image,
                retry: Some(retry),
            } => (retry.rich, retry.base, Some(image)),
            other => {
                entry.state = other;
                return;
            }
        };
        entry.variant = Some(variant);
        let had_image = old_image.is_some();
        let fonts_key = self.fonts_key.clone();
        let result = raster::rasterize_doc(
            rich,
            &base,
            params,
            variant,
            ui.theme(),
            remote,
            &fonts_key,
            ui.waker(),
        );
        match result {
            Some((bitmap, pending, backoff, rich, a11y)) => {
                let bytes = bitmap_bytes(&bitmap);
                let image = Rc::new(ThumbBitmap {
                    bitmap,
                    bytes,
                    a11y,
                });
                // 退避等待期内不重栅格化；无退避（在途下载/就绪注入待重排）按短节流重试。
                const RETRY_THROTTLE: Duration = Duration::from_millis(250);
                let delay = backoff.unwrap_or(RETRY_THROTTLE);
                let retry = pending.then(|| RemoteRetry {
                    rich,
                    base,
                    ready_at: now + delay,
                });
                let old_bytes = old_image.as_ref().map_or(0, |old| old.bytes);
                self.total_bytes = self
                    .total_bytes
                    .saturating_sub(old_bytes)
                    .saturating_add(bytes);
                entry.state = State::Ready { image, retry };
                if !had_image {
                    entry.revealed_at = Some(now);
                }
                if pending {
                    ui.request_repaint_after(delay);
                }
            }
            None => {
                entry.state = match old_image {
                    Some(image) => State::Ready { image, retry: None },
                    None => State::DocFailed,
                };
            }
        }
    }

    /// 后台解析结果入统一缓存：同路径同 mtime 且类别一致则跳过；否则置待栅格化/失败。
    pub(crate) fn insert_prefetched_rich(
        &mut self,
        path: PathBuf,
        modified: Option<SystemTime>,
        rich: Option<(RichDoc, PathBuf)>,
        _now: Duration,
    ) {
        // 图片卡条目由 `render_image` 独占管理：迟到的文档预取结果不得覆盖它。
        if self
            .entries
            .get(&path)
            .is_some_and(|entry| entry.kind == ThumbKind::Image)
        {
            return;
        }
        if let Some(cached) = self.entries.get(&path) {
            let up_to_date = cached.kind == ThumbKind::Doc
                && cached.modified == modified
                && matches!(
                    (&cached.state, rich.is_some()),
                    (State::DocPending { .. }, true)
                        | (State::Ready { .. }, true)
                        | (State::DocFailed, false)
                );
            if up_to_date {
                return;
            }
        }
        let state = match rich {
            Some((rich, base)) => State::DocPending { rich, base },
            None => State::DocFailed,
        };
        let seq = self.frame_seq.max(1);
        self.replace_entry(
            path,
            Entry {
                kind: ThumbKind::Doc,
                variant: None,
                modified,
                state,
                revealed_at: None,
                last_used: seq,
                last_stamp_at: None,
            },
        );
    }

    /// 该路径是否已有统一缓存条目（文档或图片；预取据此判「无需再解析」）。
    pub(crate) fn has_doc(&self, path: &Path) -> bool {
        self.entries.contains_key(path)
    }

    /// 只保留当前目录任务窗口内的**文档**缓存（图片条目交给预算 LRU 淘汰）。
    pub(crate) fn retain_docs(&mut self, tasks: &[PathBuf]) {
        let keep: HashSet<&PathBuf> = tasks.iter().collect();
        let removed: Vec<PathBuf> = self
            .entries
            .iter()
            .filter(|(path, entry)| entry.kind == ThumbKind::Doc && !keep.contains(path))
            .map(|(path, _)| path.clone())
            .collect();
        for path in removed {
            self.remove_entry(&path);
        }
    }

    /// 供后台 mtime 校验的缓存快照（路径 + 当前记录的 modified）。
    pub(crate) fn stat_marks(&self, tasks: &[PathBuf]) -> Vec<(PathBuf, Option<SystemTime>)> {
        tasks
            .iter()
            .filter_map(|path| {
                let entry = self.entries.get(path.as_path())?;
                (entry.kind == ThumbKind::Doc).then(|| (path.clone(), entry.modified))
            })
            .collect()
    }

    /// 应用后台校验结果：只有缓存记录仍与校验时的旧值一致才移除（审计 20·5）。
    pub(crate) fn apply_stale_marks(&mut self, stale: Vec<(PathBuf, Option<SystemTime>)>) {
        for (path, old) in stale {
            if self
                .entries
                .get(&path)
                .is_some_and(|entry| entry.kind == ThumbKind::Doc && entry.modified == old)
            {
                self.remove_entry(&path);
            }
        }
    }
}
