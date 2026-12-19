//! 图片解码缓存与异步状态机（Q-154）：键 `(来源, 目标显示像素宽)`，本地文件
//! 后台线程解码、UI 帧内只轮询结果；预算按条目与字节双封顶（LRU 淘汰）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use cpui::Waker;

use super::decode::DecodedImage;
use super::{ImageContent, ImageError};

/// 缓存条目上限（含在途 Pending）：只约束陈旧条目；同一渲染 pass 正在使用的
/// 活动图片允许在字节预算内超出（一屏 >16 张图不产生淘汰瀑布）。
pub(crate) const IMAGE_CACHE_MAX_ENTRIES: usize = 16;
/// 缓存字节上限：只存显示尺寸位图后，16 MiB 足够覆盖一屏图片；单张超限时独占一条。
pub(crate) const IMAGE_CACHE_MAX_BYTES: usize = 16 * 1024 * 1024;
/// 单帧活动集硬上限（防止一帧声明上百张图时条目数无界增长）；正常一屏远小于此值。
const IMAGE_CACHE_MAX_ACTIVE_ENTRIES: usize = IMAGE_CACHE_MAX_ENTRIES * 8;
/// 同时进行的本地位图解码上限：避免一屏多张大图并行解码造成瞬时内存尖峰。
const MAX_CONCURRENT_DECODES: usize = 2;
static DECODE_SLOTS: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
static DECODE_SLOTS_READY: std::sync::Condvar = std::sync::Condvar::new();

/// 解码槽位守卫：线程拿到槽位才读盘/解码，离场时释放并唤醒等待者。
struct DecodeSlot;

impl DecodeSlot {
    fn acquire() -> Self {
        let mut running = DECODE_SLOTS.lock().unwrap_or_else(|e| e.into_inner());
        while *running >= MAX_CONCURRENT_DECODES {
            running = DECODE_SLOTS_READY
                .wait(running)
                .unwrap_or_else(|e| e.into_inner());
        }
        *running += 1;
        Self
    }
}

impl Drop for DecodeSlot {
    fn drop(&mut self) {
        let mut running = DECODE_SLOTS.lock().unwrap_or_else(|e| e.into_inner());
        *running = running.saturating_sub(1);
        DECODE_SLOTS_READY.notify_one();
    }
}

struct CachedImage {
    slot: Slot,
    bytes: usize,
    tick: u64,
    /// 最近一次被 `lookup`/`store` 触碰的渲染 pass（帧）号；淘汰先动陈旧条目。
    pass: u64,
}

enum Slot {
    /// 后台线程解码中；完成结果经通道回传，帧内 `try_recv` 收割。
    Pending(Receiver<Result<DecodedImage, ImageError>>),
    Ready(Result<ImageContent, ImageError>),
}

/// 单次查询结果（渲染侧据此决定绘制、占位或启动后台解码）。
pub(crate) enum CacheLookup {
    Ready(Result<ImageContent, ImageError>),
    Pending,
    Miss,
}

/// 本地/内嵌图片解码缓存（挂 `CodeCtx.images`；App 与 ThumbStore 各持一份）。
#[derive(Default)]
pub(crate) struct ImageCache {
    base: PathBuf,
    entries: HashMap<(String, u32), CachedImage>,
    bytes: usize,
    tick: u64,
    pass: u64,
}

impl ImageCache {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// 每帧开头推进渲染 pass（同帧内所有图片查询/插入共用同一 pass）；
    /// 帧末/帧首统一收割在途解码并按预算淘汰上一帧活动集（同帧新条目不在插入时被挤掉）。
    pub(crate) fn begin_frame(&mut self) {
        self.harvest_pending();
        self.trim_active();
        self.pass = self.pass.wrapping_add(1);
    }

    /// 文档目录变化时整体清空，旧文档的位图不留在内存里。
    pub(crate) fn clear_for(&mut self, base: &Path) {
        if self.base.as_path() != base {
            self.entries.clear();
            self.bytes = 0;
            self.tick = 0;
            self.base = base.to_path_buf();
        }
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// 查询 / 收割 `(key, max_px)`：Pending 命中时顺带轮询后台结果。
    pub(crate) fn lookup(&mut self, key: &str, max_px: u32) -> CacheLookup {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        let entry_key = (key.to_owned(), max_px);
        let mut delta: i64 = 0;
        let result = {
            let Some(entry) = self.entries.get_mut(&entry_key) else {
                return CacheLookup::Miss;
            };
            entry.tick = tick;
            entry.pass = self.pass;
            match &mut entry.slot {
                Slot::Ready(result) => CacheLookup::Ready(result.clone()),
                Slot::Pending(rx) => match rx.try_recv() {
                    Ok(Ok(decoded)) => {
                        let content = decoded.into_content();
                        let bytes = content.bytes();
                        delta = bytes as i64 - entry.bytes as i64;
                        entry.bytes = bytes;
                        entry.slot = Slot::Ready(Ok(content.clone()));
                        CacheLookup::Ready(Ok(content))
                    }
                    Ok(Err(error)) => {
                        delta = -(entry.bytes as i64);
                        entry.bytes = 0;
                        entry.slot = Slot::Ready(Err(error.clone()));
                        CacheLookup::Ready(Err(error))
                    }
                    Err(TryRecvError::Empty) => CacheLookup::Pending,
                    Err(TryRecvError::Disconnected) => {
                        let error = ImageError::Decode("image decode interrupted".into());
                        delta = -(entry.bytes as i64);
                        entry.bytes = 0;
                        entry.slot = Slot::Ready(Err(error.clone()));
                        CacheLookup::Ready(Err(error))
                    }
                },
            }
        };
        if delta < 0 {
            self.bytes = self.bytes.saturating_sub((-delta) as usize);
        } else if delta > 0 {
            self.bytes = self.bytes.saturating_add(delta as usize);
            self.enforce_bounds();
        }
        result
    }

    /// 同步来源（SVG / data URL）的取或解码；错误结果同样入缓存避免逐帧重试。
    pub(crate) fn sync_load(
        &mut self,
        key: &str,
        max_px: u32,
        load: impl FnOnce() -> Result<ImageContent, ImageError>,
    ) -> Result<ImageContent, ImageError> {
        match self.lookup(key, max_px) {
            CacheLookup::Ready(result) => result,
            CacheLookup::Pending => Err(ImageError::Decode("image decode in progress".into())),
            CacheLookup::Miss => {
                let result = load();
                self.insert_result((key.to_owned(), max_px), result.clone());
                result
            }
        }
    }

    /// 异步来源：缺失时起后台线程解码并在完成后 `waker.wake()`；返回 Pending。
    pub(crate) fn spawn_load<F>(
        &mut self,
        key: &str,
        max_px: u32,
        waker: Waker,
        job: F,
    ) -> CacheLookup
    where
        F: FnOnce() -> Result<DecodedImage, ImageError> + Send + 'static,
    {
        match self.lookup(key, max_px) {
            CacheLookup::Miss => {
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    let result = {
                        let _slot = DecodeSlot::acquire();
                        job()
                    };
                    let _ = tx.send(result);
                    waker.wake();
                });
                self.store((key.to_owned(), max_px), Slot::Pending(rx), 0);
                CacheLookup::Pending
            }
            other => other,
        }
    }

    fn insert_result(&mut self, key: (String, u32), result: Result<ImageContent, ImageError>) {
        let bytes = result.as_ref().map_or(0, ImageContent::bytes);
        self.store(key, Slot::Ready(result), bytes);
    }

    fn store(&mut self, key: (String, u32), slot: Slot, bytes: usize) {
        if let Some(old) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        let pass = self.pass;
        self.entries.insert(
            key,
            CachedImage {
                slot,
                bytes,
                tick,
                pass,
            },
        );
        self.bytes = self.bytes.saturating_add(bytes);
        self.enforce_bounds();
    }

    /// 淘汰顺序：插入/查询时只逐出旧 pass 的已完成条目（条目数或字节超限时），
    /// 本帧新插入/访问的活动条目不参与逐出；帧首再由 [`Self::trim_active`] 按 LRU
    /// 统一收回上一帧活动集（字节预算/活动上限），在途 Pending 不逐出（完成后再收，
    /// 避免同帧/跨帧淘汰瀑布与 `spawn_load` 重复起线程）。
    fn enforce_bounds(&mut self) {
        loop {
            let over_entries = self.entries.len() > IMAGE_CACHE_MAX_ENTRIES;
            let over_bytes = self.entries.len() > 1 && self.bytes > IMAGE_CACHE_MAX_BYTES;
            if !over_entries && !over_bytes {
                break;
            }
            let Some(oldest) = self
                .entries
                .iter()
                .filter(|(_, cached)| {
                    cached.pass != self.pass && !matches!(cached.slot, Slot::Pending(_))
                })
                .min_by_key(|(_, cached)| cached.tick)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(removed.bytes);
            }
        }
    }

    /// 收割全部在途解码结果（帧首统一轮询，避免离屏 Pending 条目滞留结果通道）。
    fn harvest_pending(&mut self) {
        let mut delta: i64 = 0;
        for entry in self.entries.values_mut() {
            let harvested = match &mut entry.slot {
                Slot::Pending(rx) => match rx.try_recv() {
                    Ok(Ok(decoded)) => Some(Ok(decoded.into_content())),
                    Ok(Err(error)) => Some(Err(error)),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => {
                        Some(Err(ImageError::Decode("image decode interrupted".into())))
                    }
                },
                Slot::Ready(_) => None,
            };
            let Some(result) = harvested else {
                continue;
            };
            let bytes = result.as_ref().map_or(0, ImageContent::bytes);
            delta += bytes as i64 - entry.bytes as i64;
            entry.bytes = bytes;
            entry.slot = Slot::Ready(result);
        }
        if delta < 0 {
            self.bytes = self.bytes.saturating_sub((-delta) as usize);
        } else if delta > 0 {
            self.bytes = self.bytes.saturating_add(delta as usize);
        }
    }

    /// 帧首收回上一帧活动集：按 LRU 逐出已完成条目直到字节预算与活动上限内；
    /// 仍 Pending 的条目保留（完成收割后下一帧再收，避免重复起解码线程）。
    fn trim_active(&mut self) {
        while self.entries.len() > 1
            && (self.bytes > IMAGE_CACHE_MAX_BYTES
                || self.entries.len() > IMAGE_CACHE_MAX_ACTIVE_ENTRIES)
        {
            let Some(oldest) = self
                .entries
                .iter()
                .filter(|(_, cached)| !matches!(cached.slot, Slot::Pending(_)))
                .min_by_key(|(_, cached)| cached.tick)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(removed.bytes);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::md_image::Raster;
    use crate::preview::md_image::decode::DecodedImage;
    use crate::preview::md_image::gif::GifAnimation;
    use cpui::Bitmap;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    fn tiny() -> ImageContent {
        ImageContent::Bitmap(Raster::new(
            Bitmap::from_rgba(1, 1, vec![0, 0, 0, 255]).expect("bitmap"),
        ))
    }

    fn fake_gif(bytes: usize) -> ImageContent {
        ImageContent::Gif(Rc::new(GifAnimation {
            width: 1,
            height: 1,
            frames: Vec::new(),
            total_bytes: bytes,
        }))
    }

    #[test]
    fn cache_evicts_least_recently_used_entry() {
        let mut cache = ImageCache::new();
        for index in 0..IMAGE_CACHE_MAX_ENTRIES {
            cache
                .sync_load(&index.to_string(), 100, || Ok(tiny()))
                .expect("load tiny");
        }
        // 下一帧再命中 / 插入：陈旧条目按 LRU 淘汰，刚用过的 0 保留。
        cache.begin_frame();
        cache
            .sync_load("0", 100, || panic!("must hit cache"))
            .expect("hit");
        cache
            .sync_load("new", 100, || Ok(tiny()))
            .expect("load new");
        assert!(matches!(cache.lookup("0", 100), CacheLookup::Ready(Ok(_))));
        assert!(matches!(cache.lookup("1", 100), CacheLookup::Miss));
        assert!(matches!(
            cache.lookup("new", 100),
            CacheLookup::Ready(Ok(_))
        ));
        assert!(cache.len() <= IMAGE_CACHE_MAX_ENTRIES);
    }

    #[test]
    fn same_frame_more_than_cache_capacity_does_not_thrash() {
        let mut cache = ImageCache::new();
        let mut loads = [0usize; 2];
        for count in &mut loads {
            cache.begin_frame();
            for index in 0..17 {
                cache
                    .sync_load(&format!("img-{index}"), 100, || {
                        *count += 1;
                        Ok(tiny())
                    })
                    .expect("load");
            }
        }
        assert_eq!(loads[0], 17);
        assert_eq!(loads[1], 0, "visible images must stay cached across frames");
        assert_eq!(
            cache.len(),
            17,
            "same-frame active working set may exceed the stale-entry cap within budget"
        );
    }

    #[test]
    fn bytes_budget_evicts_within_one_frame_boundary() {
        let mut cache = ImageCache::new();
        cache.begin_frame();
        cache
            .sync_load("big1", 100, || Ok(fake_gif(IMAGE_CACHE_MAX_BYTES)))
            .expect("first");
        cache
            .sync_load("big2", 100, || Ok(fake_gif(IMAGE_CACHE_MAX_BYTES)))
            .expect("second");
        // 同帧新插入条目不立即互斥；下一帧首统一按 LRU 收回预算。
        cache.begin_frame();
        assert!(matches!(
            cache.lookup("big2", 100),
            CacheLookup::Ready(Ok(_))
        ));
        assert!(matches!(cache.lookup("big1", 100), CacheLookup::Miss));
        assert_eq!(
            cache.len(),
            1,
            "byte budget evicts oldest active entry at frame trim"
        );
    }

    #[test]
    fn single_image_over_budget_is_kept_alone() {
        let mut cache = ImageCache::new();
        let big = || Ok(fake_gif(IMAGE_CACHE_MAX_BYTES + 1));
        cache.sync_load("big", 100, big).expect("big");
        cache.sync_load("small", 100, || Ok(tiny())).expect("small");
        cache.begin_frame();
        assert!(
            matches!(cache.lookup("big", 100), CacheLookup::Miss),
            "over-budget entry yields to later image"
        );
        assert!(matches!(
            cache.lookup("small", 100),
            CacheLookup::Ready(Ok(_))
        ));
        // 再把超预算的图放回来：它会挤掉其他条目并独占缓存。
        cache.sync_load("big", 100, big).expect("big again");
        cache.begin_frame();
        assert!(matches!(
            cache.lookup("big", 100),
            CacheLookup::Ready(Ok(_))
        ));
        assert!(matches!(cache.lookup("small", 100), CacheLookup::Miss));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn entries_are_keyed_by_target_pixel_width() {
        let mut cache = ImageCache::new();
        let mut loads = 0;
        for width in [100u32, 50] {
            cache
                .sync_load("same.png", width, || {
                    loads += 1;
                    Ok(tiny())
                })
                .expect("load");
        }
        assert_eq!(loads, 2, "different target sizes decode separately");
        assert!(matches!(
            cache.lookup("same.png", 100),
            CacheLookup::Ready(Ok(_))
        ));
        assert!(matches!(
            cache.lookup("same.png", 50),
            CacheLookup::Ready(Ok(_))
        ));
    }

    #[test]
    fn clear_for_resets_only_when_base_changes() {
        let mut cache = ImageCache::new();
        cache.clear_for(Path::new("a"));
        cache.sync_load("img", 100, || Ok(tiny())).expect("load");
        cache.clear_for(Path::new("a"));
        assert!(matches!(
            cache.lookup("img", 100),
            CacheLookup::Ready(Ok(_))
        ));
        cache.clear_for(Path::new("b"));
        assert!(matches!(cache.lookup("img", 100), CacheLookup::Miss));
    }

    #[test]
    fn pending_background_decode_completes_on_poll() {
        let mut cache = ImageCache::new();
        let (result_tx, result_rx) = mpsc::channel();
        cache.store(("slow.png".to_owned(), 100), Slot::Pending(result_rx), 0);
        assert!(matches!(
            cache.lookup("slow.png", 100),
            CacheLookup::Pending
        ));
        let bitmap = Bitmap::from_rgba(2, 2, vec![7u8; 16]).expect("bitmap");
        let decoded = DecodedImage::Bitmap(Raster::from_parts(bitmap, (4, 4)));
        result_tx.send(Ok(decoded)).expect("send");
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match cache.lookup("slow.png", 100) {
                CacheLookup::Ready(Ok(content)) => {
                    assert_eq!(content.bytes(), 16);
                    break;
                }
                CacheLookup::Pending if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                _ => panic!("unexpected decode state"),
            }
        }
    }

    #[test]
    fn more_than_active_cap_in_one_frame_is_trimmed_only_at_next_frame() {
        let mut cache = ImageCache::new();
        cache.begin_frame();
        for index in 0..(IMAGE_CACHE_MAX_ACTIVE_ENTRIES + 22) {
            cache
                .sync_load(&format!("img-{index}"), 100, || Ok(tiny()))
                .expect("load");
        }
        assert_eq!(
            cache.len(),
            IMAGE_CACHE_MAX_ACTIVE_ENTRIES + 22,
            "same-frame entries are not evicted during sequential inserts"
        );
        cache.begin_frame();
        assert_eq!(
            cache.len(),
            IMAGE_CACHE_MAX_ACTIVE_ENTRIES,
            "next frame trims active work set to hard cap"
        );
        assert!(matches!(
            cache.lookup(&format!("img-{}", IMAGE_CACHE_MAX_ACTIVE_ENTRIES + 21), 100),
            CacheLookup::Ready(Ok(_))
        ));
        assert!(matches!(cache.lookup("img-0", 100), CacheLookup::Miss));
    }

    #[test]
    fn pending_entries_survive_frame_trim_until_completed() {
        let mut cache = ImageCache::new();
        cache.begin_frame();
        let (result_tx, result_rx) = mpsc::channel();
        cache.store(("slow.png".to_owned(), 100), Slot::Pending(result_rx), 0);
        for _ in 0..3 {
            cache.begin_frame();
            assert!(matches!(
                cache.lookup("slow.png", 100),
                CacheLookup::Pending
            ));
            assert_eq!(
                cache.len(),
                1,
                "pending entry must not be evicted into a respawn"
            );
        }
        drop(result_tx);
        cache.begin_frame();
        assert!(matches!(
            cache.lookup("slow.png", 100),
            CacheLookup::Ready(Err(_))
        ));
    }
}
