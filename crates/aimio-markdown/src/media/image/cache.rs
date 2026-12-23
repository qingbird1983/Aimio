//! 图片缓存（Phase-18；原 app `md_base/adapters.rs::Host` 的图片逻辑下沉）：
//! 本地/data 缓存两级（当前代 + 上一代按需复用）、远程注入缓存、失败/交接语义。
//! 零 UI：解码走 `RasterCodec`，缓存策略全部在核心。

use std::collections::HashMap;
use std::rc::Rc;

use crate::ports::{ImageRequest, RasterCodec};
use crate::typeset::image::resolve_image;

use super::decode::{self, ScaleTo};
use super::remote::RemoteImageService;
use super::{ImageContent, ImageError};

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
    remote: HashMap<String, Rc<ImageContent>>,
    remote_service: RemoteImageService,
}

impl ImageCache {
    /// 设置文档目录变化：两代本地解码全部作废（路径解析目标已变）。
    pub fn clear_local(&mut self) {
        self.images.clear();
        self.previous.clear();
    }

    /// 宽度/缩放变化：当前代移入上一代供按需复用，清空当前代。
    pub fn reset_for_width(&mut self) {
        let current = std::mem::take(&mut self.images);
        self.previous = current;
    }

    /// 清空全部缓存（含远程会话）。
    pub fn clear(&mut self) {
        self.images.clear();
        self.previous.clear();
        self.remote.clear();
        self.remote_service.clear();
    }

    /// 注入远程图片内容；首次出现返回 true（调用方据此清块缓存以便重排）。
    pub fn set_remote_image(&mut self, url: String, content: Rc<ImageContent>) -> bool {
        if self.remote.contains_key(&url) {
            return false;
        }
        self.remote.insert(url, content);
        true
    }

    pub fn remote_service(&self) -> &RemoteImageService {
        &self.remote_service
    }

    pub fn remote_service_mut(&mut self) -> &mut RemoteImageService {
        &mut self.remote_service
    }

    /// 读取远程图片（外部注入缓存或会话就绪缓存）。
    pub fn remote_image(&self, url: &str) -> Option<Rc<ImageContent>> {
        self.remote
            .get(url)
            .cloned()
            .or_else(|| self.remote_service.ready_content(url))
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
            return self.remote_image(url);
        }
        let key = local_image_key(url, request.max_px);
        if let Some(cached) = self.images.get(&key).cloned() {
            return cached;
        }
        // 上一代复用（审计 27·8）：位图宽度已满足新上限，或解码未受旧上限
        // 约束（位图宽小于旧上限 = 已是原图全宽）时，重解码不会更清晰。
        let carried = self
            .previous
            .iter()
            .find(|((previous_url, old_px), content)| {
                *previous_url == key.0
                    && content.as_ref().is_some_and(|content| {
                        let (content_w, _) = content.size();
                        content_w >= request.max_px as f32 || content_w < *old_px as f32
                    })
            })
            .map(|(_, content)| content.clone());
        if let Some(carried) = carried {
            self.images.insert(key, carried.clone());
            return carried;
        }
        let result: Option<Rc<ImageContent>> = if url.starts_with("data:") {
            decode::decode_data_url_scaled(url, Some(ScaleTo::Width(request.max_px)), codec)
                .ok()
                .map(Rc::new)
        } else {
            request
                .base_path
                .and_then(|base| resolve_image(base, url))
                .and_then(|path| {
                    let svg = path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
                    let limit = if svg {
                        None
                    } else {
                        Some(ScaleTo::Width(request.max_px))
                    };
                    decode::load_file_scaled_raw(&path, limit, codec)
                        .ok()
                        .map(|image| Rc::new(image.into_content()))
                })
        };
        self.images.insert(key, result.clone());
        result
    }

    /// 图片加载失败原因（仅本地/data 解码失败返回；远程/未解析为 None）。
    pub fn image_error(
        &mut self,
        request: &ImageRequest<'_>,
        codec: &dyn RasterCodec,
    ) -> Option<ImageError> {
        let url = request.url.trim();
        if url.starts_with("http://") || url.starts_with("https://") {
            return None;
        }
        if url.starts_with("data:") {
            return decode::decode_data_url_scaled(
                url,
                Some(ScaleTo::Width(request.max_px)),
                codec,
            )
            .err();
        }
        let path = request
            .base_path
            .and_then(|base| resolve_image(base, url))?;
        let svg = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
        let limit = if svg {
            None
        } else {
            Some(ScaleTo::Width(request.max_px))
        };
        decode::load_file_scaled_raw(&path, limit, codec).err()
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
