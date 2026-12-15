//! 块级图片:相对路径 / data URL 解析 + cpui 位图解码(帧间缓存,不进 App)。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// 解码缓存上限：一张 4K 图解码后可达几十 MB，按条目与字节双封顶。
const IMAGE_CACHE_MAX_ENTRIES: usize = 32;
const IMAGE_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;

struct ImageCache {
    base: PathBuf,
    entries: HashMap<String, Option<cpui::Bitmap>>,
    bytes: usize,
}

impl ImageCache {
    fn new() -> Self {
        Self {
            base: PathBuf::new(),
            entries: HashMap::new(),
            bytes: 0,
        }
    }

    /// 文档目录变化时整体清空，旧文档的位图不留在内存里。
    fn clear_for(&mut self, base: &Path) {
        if self.base.as_path() != base {
            self.entries.clear();
            self.bytes = 0;
            self.base = base.to_path_buf();
        }
    }

    /// 命中就复用；未命中先解码，超预算时随机淘汰旧条目。
    fn load(
        &mut self,
        key: &str,
        load: impl FnOnce() -> Option<cpui::Bitmap>,
    ) -> Option<cpui::Bitmap> {
        if let Some(bitmap) = self.entries.get(key) {
            return bitmap.clone();
        }
        let bitmap = load();
        let size = bitmap.as_ref().map_or(0, bitmap_bytes);
        // 单张就超预算：只用不缓存，避免一进来就清空全部。
        if size > IMAGE_CACHE_MAX_BYTES {
            return bitmap;
        }
        while self.bytes + size > IMAGE_CACHE_MAX_BYTES
            || self.entries.len() >= IMAGE_CACHE_MAX_ENTRIES
        {
            let Some(oldest) = self.entries.keys().next().cloned() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.bytes = self
                    .bytes
                    .saturating_sub(removed.as_ref().map_or(0, bitmap_bytes));
            }
        }
        self.bytes += size;
        self.entries.insert(key.to_owned(), bitmap.clone());
        bitmap
    }
}

fn bitmap_bytes(bitmap: &cpui::Bitmap) -> usize {
    let (width, height) = bitmap.size();
    width as usize * height as usize * 4
}

use cpui::IconName;

use crate::preview::document_theme::{DocumentColors, TYPOGRAPHY};
use crate::preview::md_inline::resolve_image;

/// 块级图片:相对路径 / data URL 解析 + 解码缓存(cpui 帧间 `local`,不进 App)。
/// 远程 http(s) 图片按链接占位(网络只在 translate/update,standards/01 §2);SVG 同样占位。
pub(crate) fn render_image(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    url: &str,
    alt: &str,
    colors: &DocumentColors,
) {
    let url = url.trim();
    // 文档目录变化时清空缓存：旧文档的解码位图不再留着占内存。
    let cache_base = base;
    let loaded = if url.starts_with("data:") {
        Some(
            ui.local_mut("aimio-md-image-cache", ImageCache::new, |cache| {
                cache.clear_for(cache_base);
                cache.load(url, || decode_data_url(url))
            }),
        )
    } else {
        resolve_image(base, url).map(|path| {
            let key = path.display().to_string();
            ui.local_mut("aimio-md-image-cache", ImageCache::new, |cache| {
                cache.clear_for(cache_base);
                cache.load(&key, || load_bitmap(&path))
            })
        })
    };
    let Some(loaded) = loaded else {
        ui.text(format!("🔗 {url}")).muted();
        return;
    };
    match loaded {
        Some(bitmap) => {
            // 飞书基准:块级图片水平居中,按正文列宽等比收缩(只缩小不放大),alt 作 12px 题注。
            let available = ui.available_width();
            let (bw, bh) = bitmap.size();
            let max = TYPOGRAPHY.image_max_width.min(available);
            let scale = (max / bw as f32).min(1.0);
            let caption = TYPOGRAPHY.caption_size;
            ui.column().w_fill().items_center().gap(6).children(|ui| {
                ui.image(&bitmap)
                    .size(bw as f32 * scale, bh as f32 * scale)
                    .alt(alt.to_owned());
                if !alt.is_empty() {
                    ui.text(alt.to_owned()).muted().text_size(caption);
                }
            });
        }
        None => {
            ui.row().gap(6).children(|ui| {
                ui.icon(IconName::FileImage);
                ui.text(format!(
                    "{}({url})",
                    if alt.is_empty() { "图片" } else { alt }
                ))
                .text_color(colors.caption);
            });
        }
    }
}

/// 解码:按扩展名选 png / jpeg / webp。
fn load_bitmap(path: &PathBuf) -> Option<cpui::Bitmap> {
    let bytes = std::fs::read(path).ok()?;
    let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case("png") {
        cpui::Bitmap::from_png(&bytes).ok()
    } else if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
        cpui::Bitmap::from_jpeg(&bytes).ok()
    } else if ext.eq_ignore_ascii_case("webp") {
        cpui::Bitmap::from_webp(&bytes).ok()
    } else {
        None
    }
}

/// `data:image/png;base64,...` → 位图;只收 base64 的 png / jpeg / webp。
fn decode_data_url(url: &str) -> Option<cpui::Bitmap> {
    let rest = url.strip_prefix("data:")?;
    let (meta, payload) = rest.split_once(',')?;
    if !meta.contains(";base64") {
        return None;
    }
    let mime = meta.split(';').next().unwrap_or("");
    let bytes = decode_base64(payload)?;
    if mime.eq_ignore_ascii_case("image/png") {
        cpui::Bitmap::from_png(&bytes).ok()
    } else if mime.eq_ignore_ascii_case("image/jpeg") {
        cpui::Bitmap::from_jpeg(&bytes).ok()
    } else if mime.eq_ignore_ascii_case("image/webp") {
        cpui::Bitmap::from_webp(&bytes).ok()
    } else {
        None
    }
}

/// 标准 base64 解码(忽略空白;缺省补 `=`;遇到非法字符返回 None)。
fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u8> {
        match byte {
            b'A'..=b'Z' => Some(byte - b'A'),
            b'a'..=b'z' => Some(byte - b'a' + 26),
            b'0'..=b'9' => Some(byte - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        if byte.is_ascii_whitespace() {
            continue;
        }
        let digit = value(byte)?;
        buffer = (buffer << 6) | digit as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decodes_padded_and_unpadded_input() {
        assert_eq!(
            decode_base64("aGVsbG8=").as_deref(),
            Some(b"hello".as_slice())
        );
        assert_eq!(
            decode_base64("aGVsbG8").as_deref(),
            Some(b"hello".as_slice())
        );
        assert_eq!(decode_base64("8J+RjQ==").as_deref(), Some("👍".as_bytes()));
        assert!(decode_base64("not base64!").is_none());
    }

    #[test]
    fn image_cache_evicts_instead_of_growing() {
        let mut cache = ImageCache::new();
        for index in 0..IMAGE_CACHE_MAX_ENTRIES {
            cache.load(&format!("k{index}"), || None);
        }
        assert_eq!(cache.entries.len(), IMAGE_CACHE_MAX_ENTRIES);

        cache.load("new", || None);
        assert_eq!(cache.entries.len(), IMAGE_CACHE_MAX_ENTRIES);
        assert!(cache.entries.contains_key("new"));
    }

    #[test]
    fn data_url_rejects_non_base64_and_unknown_mime() {
        // SVG data URL 与 URL 编码的 payload 都不解码(按链接占位)。
        assert!(decode_data_url("data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=").is_none());
        assert!(decode_data_url("data:image/png,%89PNG").is_none());
    }

    #[test]
    fn phase3_image_dependencies_link_for_w3() {
        // W0 只准入并链接依赖；实际 GIF/SVG 渲染在 W3。
        assert!(roxmltree::Document::parse("<svg/>").is_ok());
        let _options = gif::DecodeOptions::new();
    }
}
