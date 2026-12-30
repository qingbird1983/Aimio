//! 查看器图集切换的后台加载（Q-245）：本地源 / data URL / 远程图统一走既有解码与缓存管线，
//! 线程回传 `DecodedImage`（不含 `Rc`），UI 线程 `poll_loading` 收割后 `into_content`。

use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use aimio_markdown::media::image::decode::{self, DecodedImage, ScaleTo};
use aimio_markdown::semantic::ImageGalleryItem;
use cpui::Waker;

use crate::md_base::CpuiCodec;

/// 查看器按需解码的像素上限（长边；与旧 lightbox 高清档一致）。
pub(crate) const VIEWER_EDGE: u32 = 2560;

/// 起后台线程加载图集项；结果经通道回传并唤醒 UI。
pub(crate) fn spawn_load(
    waker: Waker,
    item: ImageGalleryItem,
    cache_root: Option<std::path::PathBuf>,
    proxy: Option<String>,
) -> Receiver<Result<DecodedImage, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = load(&item, cache_root.as_deref(), proxy.as_deref());
        let _ = tx.send(result);
        waker.wake();
    });
    rx
}

fn load(
    item: &ImageGalleryItem,
    cache_root: Option<&Path>,
    proxy: Option<&str>,
) -> Result<DecodedImage, String> {
    load_for_actions(item.source.as_deref(), &item.url, cache_root, proxy)
}

/// 按需高清加载一个图片源（本地源 / data URL / 远程，长边上限 2560）：
/// 查看器图集切换与右键「复制图片 / 另存为」共用（审计 45 附录：不再复制/另存
/// 预览显示分辨率的低清位图）。
pub(crate) fn load_for_actions(
    source: Option<&Path>,
    url: &str,
    cache_root: Option<&Path>,
    proxy: Option<&str>,
) -> Result<DecodedImage, String> {
    use aimio_markdown::media::image::{is_data_url, is_remote_url};
    let limit = Some(ScaleTo::Edge(VIEWER_EDGE));
    if let Some(path) = source {
        return decode::load_file_scaled_raw(path, limit, &CpuiCodec)
            .map_err(|_| "decode failed".to_owned());
    }
    let url = url.trim();
    if is_data_url(url) {
        return decode::decode_data_url_scaled_raw(url, limit, &CpuiCodec)
            .map_err(|_| "decode failed".to_owned());
    }
    if is_remote_url(url) {
        let root = cache_root.ok_or_else(|| "no remote cache directory".to_owned())?;
        return crate::md_base::remote::load_remote_image_raw(url, VIEWER_EDGE, root, proxy)
            .map_err(|_| "remote image unavailable".to_owned());
    }
    Err("unsupported image source".to_owned())
}
