//! 图片缓存（Phase-18；原 app `md_base/adapters.rs::Host` 的图片逻辑下沉）：
//! 本地/data 缓存两级（当前代 + 上一代按需复用）、远程注入缓存、失败/交接语义。
//! 零 UI：解码走 `RasterCodec`，缓存策略全部在核心。

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use crate::ports::{ImageRequest, RasterCodec};
use crate::typeset::image::resolve_image;

use super::decode::{self, DecodedImage, ScaleTo};
use super::remote::RemoteImageService;
use super::{ImageContent, ImageError};

/// 本地/data 图片后台解码结果（可跨线程送回 UI 线程后再 `into_content`）。
/// Clone 廉价（位图缓冲 `Arc` 共享；阅读/富编辑双宿主注入同一结果时用，审计 35·20）。
#[derive(Clone)]
pub enum LocalDecodeOutcome {
    Content(DecodedImage),
    Unresolved,
    Failed(ImageError),
}

/// 后台线程解码本地/data 图片（不触碰缓存与 UI；由调用方回传后注入）。
pub fn decode_local_outcome(
    url: &str,
    max_px: u32,
    base_path: Option<&Path>,
    codec: &dyn RasterCodec,
) -> LocalDecodeOutcome {
    let url = url.trim();
    if url.starts_with("data:") {
        return match decode::decode_data_url_scaled_raw(url, Some(ScaleTo::Width(max_px)), codec) {
            Ok(image) => LocalDecodeOutcome::Content(image),
            Err(error) => LocalDecodeOutcome::Failed(error),
        };
    }
    let Some(path) = base_path.and_then(|base| resolve_image(base, url)) else {
        return LocalDecodeOutcome::Unresolved;
    };
    match decode::load_file_scaled_raw(&path, Some(ScaleTo::Width(max_px)), codec) {
        Ok(image) => LocalDecodeOutcome::Content(image),
        Err(error) => LocalDecodeOutcome::Failed(error),
    }
}

/// 图片缓存（当前代 + 上一代 + 注入远程）内存上限：超过高水位后回收到低水位，
/// 预留 16MB 缓冲避免每插入一张图就触发淘汰（Q-211 内存回收）。
const CACHE_HIGH_BYTES: usize = 64 * 1024 * 1024;
const CACHE_LOW_BYTES: usize = 48 * 1024 * 1024;

/// 本地图片缓存的 url 键哈希（审计 27·19）：data URL 可达数 MB base64，整串
/// 作键会与位图并存常驻内存；哈希后键宽固定，64 位碰撞概率可忽略。
fn local_image_key(url: &str, max_px: u32) -> (u64, u32) {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    (hasher.finish(), max_px)
}

/// 图片缓存（本地/data 当前代 + 上一代；远程缓存由 `RemoteImageService` 会话表或外部注入提供）。
#[derive(Default)]
pub struct ImageCache {
    images: HashMap<(u64, u32), Option<Rc<ImageContent>>>,
    /// 上一代本地图片解码（宽度/缩放 reset 时移入）：拖拽窗口期间两级查找复用，
    /// 避免逐帧磁盘重读重解码；最多两代，内存仍有界（审计 27·8）。
    previous: HashMap<(u64, u32), Option<Rc<ImageContent>>>,
    /// 解码失败原因负缓存（审计 33·4）：失败图重排时不重复读盘解码，只取文案。
    errors: HashMap<(u64, u32), ImageError>,
    /// 外部注入的远程图片内容（url → 内容）。
    /// 预算与生命周期跟随会话：跨文档时由调用方 [`ImageCache::clear_remote`] 置换
    /// （审计 33·2——此前只增不删，内存随浏览无界增长且挡住变宽升级链路）。
    remote: HashMap<String, Rc<ImageContent>>,
    remote_service: RemoteImageService,
    /// UI 线程延迟本地/data 解码：只查缓存并登记需求，读盘/解码交给后台线程（Q-211）。
    defer_local: bool,
    /// 最近访问序（Q-211 内存回收）：回收时从最久未使用（离当前页最远）先淘汰。
    clock: u64,
    used: HashMap<(u64, u32), u64>,
    remote_used: HashMap<String, u64>,
}

impl ImageCache {
    /// 开启/关闭延迟本地解码（关闭 = 原有同步解码；缩略图/离屏快照/测试保持同步）。
    pub fn set_deferred(&mut self, defer: bool) {
        self.defer_local = defer;
    }

    /// 该本地/data 请求是否已有定论（成功/失败/悬空）——后台任务不重复发起。
    pub fn local_settled(&self, url: &str, max_px: u32) -> bool {
        let key = local_image_key(url.trim(), max_px);
        self.images.contains_key(&key) || self.errors.contains_key(&key)
    }

    /// 注入后台解码结果（UI 线程调用）；返回是否发生变化。
    pub fn insert_local_outcome(
        &mut self,
        url: &str,
        max_px: u32,
        outcome: LocalDecodeOutcome,
    ) -> bool {
        let key = local_image_key(url.trim(), max_px);
        match outcome {
            LocalDecodeOutcome::Unresolved => {
                self.images.insert(key, None);
                self.errors.remove(&key);
            }
            LocalDecodeOutcome::Failed(error) => {
                self.errors.insert(key, error);
                self.images.insert(key, None);
            }
            LocalDecodeOutcome::Content(decoded) => {
                self.errors.remove(&key);
                self.images
                    .insert(key, Some(Rc::new(decoded.into_content())));
                self.touch_local(key);
                self.trim_budget();
            }
        }
        true
    }
    /// 设置文档目录变化：两代本地解码全部作废（路径解析目标已变）。
    pub fn clear_local(&mut self) {
        self.images.clear();
        self.previous.clear();
        self.errors.clear();
        self.used.clear();
    }

    /// 宽度/缩放变化：当前代移入上一代供按需复用，清空当前代。
    pub fn reset_for_width(&mut self) {
        let current = std::mem::take(&mut self.images);
        self.previous = current;
        self.errors.clear();
        let previous = &self.previous;
        self.used.retain(|key, _| previous.contains_key(key));
    }

    /// 清空注入的远程图片（切文档/清文档时调用；磁盘缓存 LRU 保留）。
    /// 与 [`RemoteImageService::clear`] 同口径：会话内条目与远程状态机
    /// （退避计数、`Failed` 终态）一并丢弃，同 URL 在新文档里重新走完整
    /// 加载流程（审计 35·7：此前 Failed 跨文档滞留，同 URL 本会话永不再重试）。
    pub fn clear_remote(&mut self) {
        self.remote.clear();
        self.remote_used.clear();
        self.remote_service.clear();
    }

    /// 清空全部缓存（含远程会话）。
    pub fn clear(&mut self) {
        self.images.clear();
        self.previous.clear();
        self.errors.clear();
        self.remote.clear();
        self.used.clear();
        self.remote_used.clear();
        self.remote_service.clear();
    }

    /// 注入远程图片内容（覆盖式）：同 URL 的新内容（如变宽升级的高清重解码）
    /// 替换旧条目；返回 `true` 表示内容为首次出现或升级（存储位图更大），调用方
    /// 据此清块缓存以便下帧重排；同宽度重复注入返回 `false` 免去无谓重排（审计 33·2）。
    pub fn set_remote_image(&mut self, url: String, content: Rc<ImageContent>) -> bool {
        let upgraded = self
            .remote
            .get(&url)
            .is_none_or(|existing| existing.stored_width() < content.stored_width());
        self.remote.insert(url.clone(), content);
        self.touch_remote(&url);
        self.trim_budget();
        upgraded
    }

    fn touch_local(&mut self, key: (u64, u32)) {
        self.clock = self.clock.wrapping_add(1);
        self.used.insert(key, self.clock);
    }

    fn touch_remote(&mut self, url: &str) {
        self.clock = self.clock.wrapping_add(1);
        self.remote_used.insert(url.to_owned(), self.clock);
    }

    fn cached_bytes(&self) -> usize {
        self.images
            .values()
            .flatten()
            .map(|content| content.bytes())
            .sum::<usize>()
            + self
                .previous
                .values()
                .flatten()
                .map(|content| content.bytes())
                .sum::<usize>()
            + self
                .remote
                .values()
                .map(|content| content.bytes())
                .sum::<usize>()
    }

    /// 内存回收：超过高水位才触发，回收到低水位并预留缓冲；从最远的先回收——
    /// 上一代旧图 → 当前代最久未访问 → 注入远程最久未访问（服务端 LRU 源保留）。
    fn trim_budget(&mut self) {
        if self.cached_bytes() <= CACHE_HIGH_BYTES {
            return;
        }
        self.trim_below(CACHE_LOW_BYTES);
    }

    fn trim_below(&mut self, target: usize) {
        let mut total = self.cached_bytes();
        if total <= target {
            return;
        }
        let mut previous: Vec<((u64, u32), u64)> = self
            .previous
            .keys()
            .map(|key| (*key, self.used.get(key).copied().unwrap_or(0)))
            .collect();
        previous.sort_by_key(|(_, tick)| *tick);
        for (key, _) in previous {
            if total <= target {
                break;
            }
            if let Some(content) = self.previous.remove(&key).flatten() {
                total = total.saturating_sub(content.bytes());
            }
            self.used.remove(&key);
        }
        let mut current: Vec<((u64, u32), u64)> = self
            .images
            .keys()
            .map(|key| (*key, self.used.get(key).copied().unwrap_or(0)))
            .collect();
        current.sort_by_key(|(_, tick)| *tick);
        for (key, _) in current {
            if total <= target {
                break;
            }
            if let Some(content) = self.images.remove(&key).flatten() {
                total = total.saturating_sub(content.bytes());
            }
            self.used.remove(&key);
        }
        let mut remote: Vec<(String, u64)> = self
            .remote
            .keys()
            .map(|url| (url.clone(), self.remote_used.get(url).copied().unwrap_or(0)))
            .collect();
        remote.sort_by_key(|(_, tick)| *tick);
        for (url, _) in remote {
            if total <= target {
                break;
            }
            if let Some(content) = self.remote.remove(&url) {
                total = total.saturating_sub(content.bytes());
            }
            self.remote_used.remove(&url);
        }
    }

    /// 加载图片：远程只读缓存（未就绪返回 None，由调用方登记 `media_requests`）；
    /// data URL 与本地文件走解码缓存。
    pub fn load_image(
        &mut self,
        request: &ImageRequest<'_>,
        codec: &dyn RasterCodec,
    ) -> Option<Rc<ImageContent>> {
        let url = request.url.trim();
        if url.is_empty() {
            return None;
        }
        if url.starts_with("http://") || url.starts_with("https://") {
            // 注入条目按**存储位图宽**判可用（审计 33·2）：不足以满足本次请求
            // （拉宽后的更大 max_px）或尚未就绪时返回 None，调用方登记
            // media_request 走会话升级/下载链路；升级内容经 `set_remote_image`
            // 覆盖注入后下帧生效。
            if let Some(content) = self.remote.get(url)
                && content.covers(request.max_px)
            {
                let content = content.clone();
                self.touch_remote(url);
                return Some(content);
            }
            if let Some(ready) = self.remote_service.ready_content(url)
                && ready.covers(request.max_px)
            {
                self.touch_remote(url);
                return Some(ready);
            }
            return None;
        }
        let key = local_image_key(url, request.max_px);
        if let Some(cached) = self.images.get(&key).cloned() {
            self.touch_local(key);
            return cached;
        }
        // 上一代复用（审计 27·8）：**存储位图宽**已满足新上限，或解码未受旧上限
        // 约束（位图宽小于旧上限 = 已是原图全宽）时，重解码不会更清晰。
        // 比较对象是位图像素宽而非原图逻辑尺寸——逻辑尺寸恒满足，会错复用过小的
        // 旧位图（审计 33·3）。
        let carried = self
            .previous
            .iter()
            .find(|((previous_url, old_px), content)| {
                *previous_url == key.0
                    && content.as_ref().is_some_and(|content| {
                        let content_w = content.stored_width();
                        content_w >= request.max_px as f32 || content_w < *old_px as f32
                    })
            })
            .map(|(_, content)| content.clone());
        if let Some(carried) = carried {
            self.images.insert(key, carried.clone());
            self.touch_local(key);
            return carried;
        }
        if self.defer_local {
            // 延迟模式：不在这里读盘/解码，调用方登记 media_request 由后台线程完成。
            return None;
        }
        // Option 外层 = 相对路径解析失败（引用悬空）：按原口径不产错误文案；
        // Result 内层 = 已定位文件但解码失败（进错误负缓存）。
        let outcome = if url.starts_with("data:") {
            Some(decode::decode_data_url_scaled(
                url,
                Some(ScaleTo::Width(request.max_px)),
                codec,
            ))
        } else {
            request
                .base_path
                .and_then(|base| resolve_image(base, url))
                .map(|path| {
                    decode::load_file_scaled_raw(&path, Some(ScaleTo::Width(request.max_px)), codec)
                        .map(|image| image.into_content())
                })
        };
        match outcome {
            None => {
                self.images.insert(key, None);
                None
            }
            Some(Ok(content)) => {
                self.errors.remove(&key);
                let content = Rc::new(content);
                self.images.insert(key, Some(content.clone()));
                self.touch_local(key);
                self.trim_budget();
                Some(content)
            }
            Some(Err(error)) => {
                self.errors.insert(key, error);
                self.images.insert(key, None);
                None
            }
        }
    }

    /// 图片加载失败原因（仅本地/data 解码失败返回；远程/未解析为 None）。
    ///
    /// 走负缓存（审计 33·4）：失败结果在 [`Self::load_image`] 已记录，本函数不再
    /// 重复读盘解码，宽度变化清缓存时一并失效。
    pub fn image_error(
        &mut self,
        request: &ImageRequest<'_>,
        codec: &dyn RasterCodec,
    ) -> Option<ImageError> {
        let url = request.url.trim();
        if url.starts_with("http://") || url.starts_with("https://") {
            return None;
        }
        let key = local_image_key(url, request.max_px);
        if let Some(error) = self.errors.get(&key) {
            return Some(error.clone());
        }
        if self.defer_local {
            // 延迟模式：失败原因由后台解码结果注入负缓存，不在 UI 帧内重试解码。
            return None;
        }
        let result = if url.starts_with("data:") {
            decode::decode_data_url_scaled(url, Some(ScaleTo::Width(request.max_px)), codec)
        } else {
            let path = request
                .base_path
                .and_then(|base| resolve_image(base, url))?;
            decode::load_file_scaled_raw(&path, Some(ScaleTo::Width(request.max_px)), codec)
                .map(|image| image.into_content())
        };
        match result {
            Err(error) => {
                self.errors.insert(key, error.clone());
                Some(error)
            }
            Ok(content) => {
                // load_image 失败后此处又能成功：环境已变化（如文件被修复）。
                self.images.insert(key, Some(Rc::new(content)));
                self.errors.remove(&key);
                self.touch_local(key);
                self.trim_budget();
                None
            }
        }
    }

    /// 当前代本地缓存条数（测试/诊断）。
    pub fn local_len(&self) -> usize {
        self.images.len()
    }

    /// 上一代本地缓存条数（测试/诊断）。
    pub fn previous_len(&self) -> usize {
        self.previous.len()
    }

    /// 当前代中某源已解码条目（测试/诊断）。
    pub fn local_entry(&self, url: &str, max_px: u32) -> Option<Option<Rc<ImageContent>>> {
        self.images.get(&local_image_key(url, max_px)).cloned()
    }
}
#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
