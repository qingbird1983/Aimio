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
    /// 与 [`RemoteImageService::clear`] 同口径：会话内条目丢弃，同 URL 再次出现
    /// 时从磁盘缓存或重新下载恢复。
    pub fn clear_remote(&mut self) {
        self.remote.clear();
        self.remote_used.clear();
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
mod tests {
    use super::*;

    fn svg_url(width: u32, height: u32) -> String {
        format!(
            "data:image/svg+xml,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%20width%3D%22{width}%22%20height%3D%22{height}%22%3E%3Crect%20width%3D%22{width}%22%20height%3D%22{height}%22%20fill%3D%22red%22%2F%3E%3C%2Fsvg%3E"
        )
    }

    fn stored_of(content: Option<Rc<ImageContent>>) -> f32 {
        content.expect("content").stored_width()
    }

    fn request<'a>(url: &'a str, max_px: u32) -> ImageRequest<'a> {
        ImageRequest {
            url,
            max_px,
            base_path: None,
        }
    }

    #[test]
    fn trim_below_reclaims_least_recently_used_remote_first() {
        let content = || {
            Rc::new(ImageContent::Bitmap(
                crate::media::image::RasterImage::from_rgba(
                    10,
                    1,
                    std::sync::Arc::<[u8]>::from(vec![255u8; 40]),
                )
                .expect("raster"),
            ))
        };
        let mut cache = ImageCache::default();
        for url in ["a", "b", "c"] {
            cache.remote.insert(url.to_owned(), content());
            cache.touch_remote(url);
        }
        // 最近又访问了 a（当前页）；回收 40 字节时最久未用的 b 先出。
        cache.touch_remote("a");
        cache.trim_below(80);
        assert!(cache.remote.contains_key("a"), "recent page image kept");
        assert!(cache.remote.contains_key("c"));
        assert!(!cache.remote.contains_key("b"), "farthest image reclaimed");
    }

    #[test]
    fn deferred_local_decode_waits_for_background_outcome() {
        let mut cache = ImageCache::default();
        cache.set_deferred(true);
        let codec = crate::media::image::decode::tests::NoCodec;
        let url = svg_url(40, 20);
        assert!(
            cache.load_image(&request(&url, 40), &codec).is_none(),
            "deferred mode never decodes on the calling frame"
        );
        assert!(!cache.local_settled(&url, 40));
        let outcome = decode_local_outcome(&url, 40, None, &codec);
        assert!(cache.insert_local_outcome(&url, 40, outcome));
        assert!(cache.local_settled(&url, 40));
        let content = cache
            .load_image(&request(&url, 40), &codec)
            .expect("background outcome is served from cache");
        assert_eq!(stored_of(Some(content)), 40.0);
    }

    /// 审计 33·3：上一代复用判定必须比较**存储位图宽**。逻辑宽 200 的 SVG 先按
    /// 50px 解码，拉宽到 150px 请求时不得复用 50px 旧位图（逻辑宽恒 ≥ 请求宽，
    /// 旧判定 `content.size()` 会永远误判「已满足」）。
    #[test]
    fn width_reset_redecodes_when_previous_bitmap_is_smaller_than_new_request() {
        let mut cache = ImageCache::default();
        let url = svg_url(200, 100);
        let codec = crate::media::image::decode::tests::NoCodec;

        let first = cache.load_image(&request(&url, 50), &codec);
        assert_eq!(stored_of(first), 50.0, "decodes at the requested width");
        cache.reset_for_width();
        assert_eq!(cache.previous_len(), 1, "first decode moved to previous");

        let second = cache.load_image(&request(&url, 150), &codec);
        assert_eq!(
            stored_of(second),
            150.0,
            "smaller previous bitmap must not satisfy a wider request"
        );

        // 反向（拉窄）：大位图满足小请求，直接复用不重解码。
        cache.reset_for_width();
        let third = cache.load_image(&request(&url, 100), &codec);
        assert_eq!(
            stored_of(third),
            150.0,
            "wider bitmap is reused for a narrower request"
        );
    }

    /// 审计 33·4：解码失败的错误进负缓存，`image_error` 不再重复读盘解码。
    #[test]
    fn image_error_is_served_from_the_negative_cache() {
        let mut cache = ImageCache::default();
        let codec = crate::media::image::decode::tests::NoCodec;
        let url = "data:image/png;base64,notValidBase64!";

        assert!(
            cache.load_image(&request(url, 16), &codec).is_none(),
            "broken data url fails to load"
        );
        let first = cache.image_error(&request(url, 16), &codec);
        assert!(first.is_some(), "failure reason is reported");
        // 文件不存在/内容变化都无法再影响已负缓存的错误：这里换一个必然成功
        // 解码的同键场景不可构造（键含 max_px），改为直接验证负缓存命中路径
        // ——errors 里有条目时即使 codec 全部失败也返回同一错误。
        let second = cache.image_error(&request(url, 16), &codec);
        let text = |error: Option<ImageError>| match error {
            Some(ImageError::Decode(text)) | Some(ImageError::SvgUnsupported(text)) => text,
            None => String::new(),
        };
        assert_eq!(
            text(first),
            text(second),
            "same cached failure reason on repeat"
        );
    }

    /// 审计 33·2：注入条目按存储位图宽判可用；升级覆盖返回 true；清空后回到
    /// 未就绪（让调用方登记 media_request 走下载/升级链路）。
    #[test]
    fn injected_remote_images_cover_upgrades_and_clear() {
        let mut cache = ImageCache::default();
        let codec = crate::media::image::decode::tests::NoCodec;
        let url = "https://example.com/pic.svg";

        let small = Rc::new(
            decode::decode_data_url_scaled(&svg_url(200, 100), Some(ScaleTo::Width(50)), &codec)
                .unwrap(),
        );
        let large = Rc::new(
            decode::decode_data_url_scaled(&svg_url(200, 100), Some(ScaleTo::Width(150)), &codec)
                .unwrap(),
        );

        assert!(cache.set_remote_image(url.to_owned(), small.clone()));
        assert!(
            cache.load_image(&request(url, 30), &codec).is_some(),
            "small request is covered by the injected bitmap"
        );
        assert!(
            cache.load_image(&request(url, 150), &codec).is_none(),
            "wider request is not covered: upgrade path must be triggered"
        );
        assert!(
            !cache.set_remote_image(url.to_owned(), small),
            "same-size re-injection is not an upgrade"
        );
        assert!(
            cache.set_remote_image(url.to_owned(), large.clone()),
            "larger injection counts as an upgrade"
        );
        assert!(
            cache.load_image(&request(url, 150), &codec).is_some(),
            "upgraded injection satisfies the wider request"
        );

        cache.clear_remote();
        assert!(
            cache.load_image(&request(url, 30), &codec).is_none(),
            "cleared injections fall back to the session (empty) service"
        );
    }
}
