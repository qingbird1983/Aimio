//! 远程图片会话状态机（Phase-18；从 app `preview/md_image/remote.rs` 下沉）：
//! 就绪条目 LRU 预算（16MiB）、单张超预算 oversized（64MiB LRU）、下载中/失败状态、
//! 显示变宽升级判定。网络与线程/waker 由 app 适配器提供，核心不联网。
//!
//! LRU 的「最近使用」经 `lookup` touch（审计 33·10——此前 tick 只在插入时更新，
//! 淘汰退化为插入序 FIFO，长期驻留但不再显示的条目会挤掉仍在屏的旧条目）。
//! 单线程 UI 数据结构，tick 用 `Cell` 让 `lookup(&self)` 也能更新。

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use super::ImageContent;

/// 解码位图内存预算（只存显示尺寸后收紧到 16 MiB；单张超预算条目记入 `oversized`）。
pub const REMOTE_IMAGE_CACHE_BYTES: usize = 16 * 1024 * 1024;
/// 超预算条目的总字节预算：至少容纳两张单张上限（8M px = 32 MiB）的大图，
/// 避免同屏两张超预算图互相覆盖、每帧在 UI 线程同步重解码。
pub const REMOTE_OVERSIZED_CACHE_BYTES: usize = 64 * 1024 * 1024;
/// 同时启动的远程图安全说明：已取消固定并发上限——远程图只在进入当前视口时由排版登记，
/// 首屏可见图片全部直接发起（不限制首页图片数量），离屏内容不提前下载（Q-211）。
pub const REMOTE_IMAGE_MAX_ATTEMPTS: u32 = 4;

/// 第 `attempt` 次失败后的重试等待（`attempt` 从 1 起）；返回 `None` 表示已达上限，
/// 不再重试、转为 Failed。退避 0.5s / 1.5s / 4s，覆盖短暂网络抖动与图床限流。
pub fn retry_delay(attempt: u32) -> Option<std::time::Duration> {
    if attempt == 0 || attempt >= REMOTE_IMAGE_MAX_ATTEMPTS {
        return None;
    }
    let millis = match attempt {
        1 => 500,
        2 => 1_500,
        3 => 4_000,
        _ => return None,
    };
    Some(std::time::Duration::from_millis(millis))
}

struct ReadyEntry {
    content: Rc<ImageContent>,
    bytes: usize,
    tick: Cell<u64>,
    /// 解码时使用的目标显示宽度；显示变宽且磁盘缓存还在时据此升级重解码（审计 20·4）。
    px: u32,
}

struct OversizedEntry {
    content: Rc<ImageContent>,
    bytes: usize,
    px: u32,
    tick: Cell<u64>,
}

enum Entry {
    Pending,
    Ready(ReadyEntry),
    /// 下载/解码失败（原因不进状态：仅判定口径需要成败）。
    Failed,
}

/// 远程会话查询结果。
#[derive(Clone)]
pub enum RemoteLookup {
    Ready(Rc<ImageContent>, u32),
    Pending,
    Failed,
    Missing,
}

/// 远程图片会话状态机（核心；app 适配器负责线程池/waker/磁盘缓存与解码调用）。
pub struct RemoteImageService {
    entries: HashMap<String, Entry>,
    bytes: usize,
    tick: Cell<u64>,
    oversized: HashMap<String, OversizedEntry>,
    oversized_bytes: usize,
    budget: usize,
}

impl Default for RemoteImageService {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            tick: Cell::new(0),
            oversized: HashMap::new(),
            oversized_bytes: 0,
            budget: REMOTE_IMAGE_CACHE_BYTES,
        }
    }
}

impl RemoteImageService {
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
        self.oversized.clear();
        self.oversized_bytes = 0;
    }

    /// bump 全局时钟并写到条目 tick（`lookup(&self)` 的 touch 也走这里）。
    fn stamp(&self, entry_tick: &Cell<u64>) -> u64 {
        let next = self.tick.get().wrapping_add(1);
        self.tick.set(next);
        entry_tick.set(next);
        next
    }

    /// 查询某 URL 当前状态；就绪命中即刷新「最近使用」（审计 33·10）。
    pub fn lookup(&self, url: &str) -> RemoteLookup {
        if let Some(oversized) = self.oversized.get(url) {
            self.stamp(&oversized.tick);
            return RemoteLookup::Ready(Rc::clone(&oversized.content), oversized.px);
        }
        match self.entries.get(url) {
            Some(Entry::Ready(ready)) => {
                self.stamp(&ready.tick);
                RemoteLookup::Ready(Rc::clone(&ready.content), ready.px)
            }
            Some(Entry::Pending) => RemoteLookup::Pending,
            Some(Entry::Failed) => RemoteLookup::Failed,
            None => RemoteLookup::Missing,
        }
    }

    pub fn ready_content(&self, url: &str) -> Option<Rc<ImageContent>> {
        match self.lookup(url) {
            RemoteLookup::Ready(content, _) => Some(content),
            _ => None,
        }
    }

    pub fn is_oversized(&self, url: &str) -> bool {
        self.oversized.contains_key(url)
    }

    pub fn is_failed(&self, url: &str) -> bool {
        matches!(self.entries.get(url), Some(Entry::Failed))
    }

    pub fn contains(&self, url: &str) -> bool {
        self.entries.contains_key(url) || self.oversized.contains_key(url)
    }

    /// 显示变宽后需要从磁盘缓存升级重解码：已就绪宽度 < 目标宽度。
    pub fn needs_upgrade(&self, url: &str, max_px: u32) -> bool {
        (match self.entries.get(url) {
            Some(Entry::Ready(ready)) => ready.px < max_px,
            _ => false,
        }) || self
            .oversized
            .get(url)
            .is_some_and(|entry| entry.px < max_px)
    }

    pub fn mark_pending(&mut self, url: &str) {
        // 覆盖 Ready 条目时按 mark_failed 同款口径扣减旧字节记账（审计 43·19）：
        // 变宽升级链路重新 mark_pending 时若不扣减，`self.bytes` 计着已非 Ready
        // 条目的字节，预算虚高会让其他在屏图片被提前淘汰、反复重载。
        if let Some(Entry::Ready(old)) = self.entries.remove(url) {
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        self.entries.insert(url.to_owned(), Entry::Pending);
    }

    pub fn mark_failed(&mut self, url: &str) {
        if let Some(Entry::Ready(old)) = self.entries.remove(url) {
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        if let Some(old) = self.oversized.remove(url) {
            self.oversized_bytes = self.oversized_bytes.saturating_sub(old.bytes);
        }
        self.entries.insert(url.to_owned(), Entry::Failed);
    }

    /// 插入一条解码结果：预算内做 LRU 淘汰，单张超预算进 `oversized`（按总预算 LRU）。
    pub fn insert_ready(&mut self, url: &str, content: ImageContent, px: u32) {
        self.insert_ready_with_budget(url, Rc::new(content), px, self.budget);
    }

    fn insert_ready_with_budget(
        &mut self,
        url: &str,
        content: Rc<ImageContent>,
        px: u32,
        budget: usize,
    ) {
        if let Some(Entry::Ready(old)) = self.entries.remove(url) {
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        if let Some(old) = self.oversized.remove(url) {
            self.oversized_bytes = self.oversized_bytes.saturating_sub(old.bytes);
        }
        let size = content.bytes();
        let tick = {
            let next = self.tick.get().wrapping_add(1);
            self.tick.set(next);
            next
        };
        if size > budget {
            self.oversized_bytes = self.oversized_bytes.saturating_add(size);
            self.oversized.insert(
                url.to_owned(),
                OversizedEntry {
                    content,
                    bytes: size,
                    px,
                    tick: Cell::new(tick),
                },
            );
            self.enforce_oversized_bounds();
            return;
        }
        while self.bytes + size > budget
            && let Some(oldest) = self
                .entries
                .iter()
                .filter_map(|(key, entry)| match entry {
                    Entry::Ready(ready) => Some((key.clone(), ready.tick.get())),
                    _ => None,
                })
                .min_by_key(|(_, tick)| *tick)
                .map(|(key, _)| key)
        {
            if let Some(Entry::Ready(removed)) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(removed.bytes);
            }
        }
        self.bytes += size;
        self.entries.insert(
            url.to_owned(),
            Entry::Ready(ReadyEntry {
                content,
                bytes: size,
                tick: Cell::new(tick),
                px,
            }),
        );
    }

    /// 超预算条目按总预算淘汰最久未使用项；只剩一条时允许单张超预算独占。
    fn enforce_oversized_bounds(&mut self) {
        while self.oversized.len() > 1 && self.oversized_bytes > REMOTE_OVERSIZED_CACHE_BYTES {
            let Some(oldest) = self
                .oversized
                .iter()
                .min_by_key(|(_, entry)| entry.tick.get())
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some(removed) = self.oversized.remove(&oldest) {
                self.oversized_bytes = self.oversized_bytes.saturating_sub(removed.bytes);
            }
        }
    }

    /// 就绪条目数与字节数（测试/诊断）。
    pub fn ready_count(&self) -> usize {
        self.entries
            .values()
            .filter(|entry| matches!(entry, Entry::Ready(_)))
            .count()
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn oversized_bytes(&self) -> usize {
        self.oversized_bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::image::RasterImage;
    use std::sync::Arc;

    fn content(bytes: usize) -> ImageContent {
        let pixels = bytes / 4;
        let width = pixels.max(1) as u32;
        let pixel_vec = vec![255u8; width as usize * 4];
        ImageContent::Bitmap(
            RasterImage::from_rgba(width, 1, Arc::<[u8]>::from(pixel_vec)).expect("raster"),
        )
    }

    #[test]
    fn lru_budget_and_oversized_bounds() {
        let mut service = RemoteImageService {
            budget: 100,
            ..RemoteImageService::default()
        };
        service.insert_ready_with_budget("a", Rc::new(content(60)), 10, 100);
        service.insert_ready_with_budget("b", Rc::new(content(60)), 10, 100);
        assert_eq!(service.ready_count(), 1, "oldest evicted to fit budget");
        assert!(matches!(service.lookup("a"), RemoteLookup::Missing));
        assert!(matches!(service.lookup("b"), RemoteLookup::Ready(_, 10)));

        service.insert_ready_with_budget("big", Rc::new(content(120)), 10, 100);
        assert!(service.is_oversized("big"));
        assert!(matches!(service.lookup("big"), RemoteLookup::Ready(_, 10)));
        assert_eq!(service.ready_count(), 1);
    }

    #[test]
    fn pending_failed_and_upgrade_state() {
        let mut service = RemoteImageService::default();
        assert!(matches!(service.lookup("x"), RemoteLookup::Missing));
        service.mark_pending("x");
        assert!(matches!(service.lookup("x"), RemoteLookup::Pending));
        service.mark_failed("x");
        assert!(service.is_failed("x"));
        service.insert_ready("x", content(40), 100);
        assert!(matches!(service.lookup("x"), RemoteLookup::Ready(_, 100)));
        assert!(service.needs_upgrade("x", 120));
        assert!(!service.needs_upgrade("x", 80));
        service.clear();
        assert!(matches!(service.lookup("x"), RemoteLookup::Missing));
    }

    #[test]
    fn mark_pending_releases_bytes_of_the_replaced_ready_entry() {
        // 审计 43·19：变宽升级链路重新 mark_pending 时必须扣减旧 Ready 字节，
        // 否则预算虚高，其他在屏图片被提前淘汰、反复重载。
        let mut service = RemoteImageService {
            budget: 100,
            ..RemoteImageService::default()
        };
        service.insert_ready_with_budget("a", Rc::new(content(60)), 10, 100);
        assert_eq!(service.bytes(), 60);
        service.mark_pending("a");
        assert_eq!(
            service.bytes(),
            0,
            "replaced Ready entry must release bytes"
        );
        assert!(matches!(service.lookup("a"), RemoteLookup::Pending));
    }

    #[test]
    fn retry_delay_backs_off_then_stops_at_attempt_limit() {
        assert_eq!(retry_delay(0), None);
        assert_eq!(retry_delay(1), Some(std::time::Duration::from_millis(500)));
        assert_eq!(retry_delay(2), Some(std::time::Duration::from_millis(1500)));
        assert_eq!(retry_delay(3), Some(std::time::Duration::from_millis(4000)));
        assert_eq!(retry_delay(REMOTE_IMAGE_MAX_ATTEMPTS), None);
        assert_eq!(retry_delay(REMOTE_IMAGE_MAX_ATTEMPTS + 1), None);
    }

    /// 审计 33·10：lookup 刷新「最近使用」——被查询过的条目比同批插入但未被
    /// 查询的条目更晚被淘汰，不再是插入序 FIFO。
    #[test]
    fn lookup_touches_recent_use_before_eviction() {
        let mut service = RemoteImageService {
            budget: 150,
            ..RemoteImageService::default()
        };
        service.insert_ready_with_budget("a", Rc::new(content(60)), 10, 150);
        service.insert_ready_with_budget("b", Rc::new(content(60)), 10, 150);
        assert_eq!(service.ready_count(), 2);
        // 查询 a:a 成为最近使用;b 变成最久未用。
        assert!(matches!(service.lookup("a"), RemoteLookup::Ready(_, 10)));
        service.insert_ready_with_budget("c", Rc::new(content(60)), 10, 150);
        assert!(
            matches!(service.lookup("a"), RemoteLookup::Ready(_, 10)),
            "touched entry survives the eviction"
        );
        assert!(
            matches!(service.lookup("b"), RemoteLookup::Missing),
            "untouched entry is evicted instead"
        );
        assert!(matches!(service.lookup("c"), RemoteLookup::Ready(_, 10)));
    }
}
