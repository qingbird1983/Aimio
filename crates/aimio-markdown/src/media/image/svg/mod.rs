//! SVG 图片解码：`resvg` 完整解析并光栅为 RGBA 位图，交 cpui `ui.image` 显示。
//!
//! 取代早期自研的“纯色路径 + 定位文字”子集：完整支持渐变、裁剪（clipPath）、蒙版、
//! 滤镜、内嵌 `<image>`（data URL）、CSS 样式与文本布局（tspan/textLength/rotate）。
//!
//! 性能：按请求显示宽度（`ScaleTo`）决定光栅尺寸，不再一律按 2× 固有尺寸放大；
//! 进程级 LRU 位图缓存按内容哈希复用已解码结果（缩略图后台预热、拖拽改宽与重复展示不再重复解析/光栅）。

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use resvg::usvg;

use super::RasterImage;
use super::decode::ScaleTo;

/// 输入 SVG 字节上限（4 MiB）。
const MAX_SVG_BYTES: usize = 4 * 1024 * 1024;
/// 最高光栅倍率（覆盖 2× 屏幕；受下面上限约束）。
const RASTER_SCALE: f32 = 2.0;
/// 单边像素上限。
const MAX_EDGE: f32 = 4096.0;
/// 总像素上限（与位图解码 8M 上限一致）。
const MAX_PIXELS: f32 = 8_000_000.0;
/// 进程级 SVG 位图缓存预算。
const CACHE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SvgError {
    /// 不可解析/尺寸非法/超出安全上限（映射为普通加载失败占位）。
    Invalid(String),
    /// 保留给上层兼容的“不支持特性”分类。
    Unsupported(String),
}

type FontDb = usvg::fontdb::Database;

fn system_fonts() -> Arc<FontDb> {
    static FONTS: OnceLock<Arc<FontDb>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = FontDb::new();
            db.load_system_fonts();
            Arc::new(db)
        })
        .clone()
}

fn default_font_family() -> String {
    if cfg!(target_os = "windows") {
        "Segoe UI".to_owned()
    } else if cfg!(target_os = "macos") {
        "Helvetica Neue".to_owned()
    } else {
        "DejaVu Sans".to_owned()
    }
}

/// 未知字体族回退到界面常用的无衬线体（默认解析器回退到 Serif，图表字体会变衬线）。
fn select_font(font: &usvg::Font, db: &mut Arc<FontDb>) -> Option<usvg::fontdb::ID> {
    use usvg::{FontFamily, FontStretch, FontStyle};
    let mut families: Vec<usvg::fontdb::Family<'_>> = font
        .families()
        .iter()
        .map(|family| match family {
            FontFamily::Serif => usvg::fontdb::Family::Serif,
            FontFamily::SansSerif => usvg::fontdb::Family::SansSerif,
            FontFamily::Cursive => usvg::fontdb::Family::Cursive,
            FontFamily::Fantasy => usvg::fontdb::Family::Fantasy,
            FontFamily::Monospace => usvg::fontdb::Family::Monospace,
            FontFamily::Named(name) => usvg::fontdb::Family::Name(name),
        })
        .collect();
    families.push(usvg::fontdb::Family::SansSerif);
    let stretch = match font.stretch() {
        FontStretch::UltraCondensed => usvg::fontdb::Stretch::UltraCondensed,
        FontStretch::ExtraCondensed => usvg::fontdb::Stretch::ExtraCondensed,
        FontStretch::Condensed => usvg::fontdb::Stretch::Condensed,
        FontStretch::SemiCondensed => usvg::fontdb::Stretch::SemiCondensed,
        FontStretch::Normal => usvg::fontdb::Stretch::Normal,
        FontStretch::SemiExpanded => usvg::fontdb::Stretch::SemiExpanded,
        FontStretch::Expanded => usvg::fontdb::Stretch::Expanded,
        FontStretch::ExtraExpanded => usvg::fontdb::Stretch::ExtraExpanded,
        FontStretch::UltraExpanded => usvg::fontdb::Stretch::UltraExpanded,
    };
    let style = match font.style() {
        FontStyle::Normal => usvg::fontdb::Style::Normal,
        FontStyle::Italic => usvg::fontdb::Style::Italic,
        FontStyle::Oblique => usvg::fontdb::Style::Oblique,
    };
    db.query(&usvg::fontdb::Query {
        families: &families,
        weight: usvg::fontdb::Weight(font.weight()),
        stretch,
        style,
    })
}

struct CacheEntry {
    image: RasterImage,
    bytes: usize,
    tick: u64,
}

#[derive(Default)]
struct RasterCache {
    entries: HashMap<u64, CacheEntry>,
    bytes: usize,
    tick: u64,
}

fn cache() -> &'static Mutex<RasterCache> {
    static CACHE: OnceLock<Mutex<RasterCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(RasterCache::default()))
}

fn lock_cache() -> std::sync::MutexGuard<'static, RasterCache> {
    cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// 限制后的光栅尺寸：不超过 2× 固有尺寸、请求宽度、单边 4096 与总像素 8M。
fn raster_dims(w: f32, h: f32, limit: Option<ScaleTo>) -> (u32, u32, f32) {
    let mut scale = RASTER_SCALE;
    match limit {
        Some(ScaleTo::Width(max_w)) => scale = scale.min(max_w.max(1) as f32 / w),
        Some(ScaleTo::Edge(max_e)) => scale = scale.min(max_e.max(1) as f32 / w.max(h)),
        None => {}
    }
    scale = scale.min(MAX_EDGE / w.max(h));
    scale = scale.min((MAX_PIXELS / (w * h)).sqrt());
    scale = scale.max(1.0 / w.max(h));
    let pw = (w * scale).round().max(1.0) as u32;
    let ph = (h * scale).round().max(1.0) as u32;
    (pw, ph, scale)
}

fn reusable(cached_width: u32, desired_width: u32) -> bool {
    let threshold = desired_width.saturating_sub(desired_width / 4).max(1);
    cached_width >= threshold
}

fn lookup(key: u64, limit: Option<ScaleTo>) -> Option<RasterImage> {
    let guard = lock_cache();
    let entry = guard.entries.get(&key)?;
    let (w, h) = entry.image.size();
    let (desired_w, _, _) = raster_dims(w, h, limit);
    if !reusable(entry.image.pixel_size().0, desired_w) {
        return None;
    }
    let mut cache = guard;
    cache.tick = cache.tick.wrapping_add(1);
    let tick = cache.tick;
    let entry = cache.entries.get_mut(&key)?;
    entry.tick = tick;
    Some(entry.image.clone())
}

fn store(key: u64, image: RasterImage) {
    let bytes = image.byte_len();
    let width = image.pixel_size().0;
    let mut cache = lock_cache();
    if let Some(existing) = cache.entries.get(&key)
        && existing.image.pixel_size().0 >= width
    {
        return;
    }
    cache.tick = cache.tick.wrapping_add(1);
    let tick = cache.tick;
    if let Some(old) = cache.entries.insert(key, CacheEntry { image, bytes, tick }) {
        cache.bytes = cache.bytes.saturating_sub(old.bytes);
    }
    cache.bytes = cache.bytes.saturating_add(bytes);
    while cache.bytes > CACHE_BYTES && cache.entries.len() > 1 {
        let Some(oldest) = cache
            .entries
            .iter()
            .min_by_key(|(_, entry)| entry.tick)
            .map(|(key, _)| *key)
        else {
            break;
        };
        if let Some(removed) = cache.entries.remove(&oldest) {
            cache.bytes = cache.bytes.saturating_sub(removed.bytes);
        }
    }
}

fn parse_tree(bytes: &[u8]) -> Result<(usvg::Tree, f32, f32), SvgError> {
    if bytes.len() > MAX_SVG_BYTES {
        return Err(SvgError::Invalid("file too large".into()));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| SvgError::Invalid("not utf-8".into()))?
        .trim_start_matches('\u{feff}');
    // 只允许 data URL 内嵌位图；不读本地文件、不联网（远程 SVG 不可探测本机路径）。
    let options = usvg::Options {
        fontdb: system_fonts(),
        font_family: default_font_family(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: usvg::ImageHrefResolver::default_data_resolver(),
            resolve_string: Box::new(|_, _| None),
        },
        font_resolver: usvg::FontResolver {
            select_font: Box::new(select_font),
            select_fallback: usvg::FontResolver::default_fallback_selector(),
        },
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(text, &options)
        .map_err(|error| SvgError::Invalid(error.to_string()))?;
    let size = tree.size();
    let (w, h) = (size.width(), size.height());
    if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
        return Err(SvgError::Invalid("bad size".into()));
    }
    Ok((tree, w, h))
}

fn rasterize(
    tree: &usvg::Tree,
    w: f32,
    h: f32,
    pw: u32,
    ph: u32,
    scale: f32,
) -> Result<RasterImage, SvgError> {
    let mut pixmap = resvg::tiny_skia::Pixmap::new(pw, ph)
        .ok_or_else(|| SvgError::Invalid("bitmap allocation failed".into()))?;
    resvg::render(
        tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // tiny-skia 输出预乘 RGBA；RasterImage 约定非预乘 RGBA。
    let data = pixmap.data();
    let mut rgba = Vec::with_capacity(data.len());
    for &[r, g, b, a] in data.as_chunks::<4>().0 {
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            rgba.extend_from_slice(&[r, g, b, a]);
        } else {
            let unreduce = |c: u8| ((u16::from(c) * 255 + u16::from(a) / 2) / u16::from(a)) as u8;
            rgba.extend_from_slice(&[unreduce(r), unreduce(g), unreduce(b), a]);
        }
    }
    RasterImage::from_parts(
        rgba,
        pw,
        ph,
        w.round().max(1.0) as u32,
        h.round().max(1.0) as u32,
    )
    .ok_or_else(|| SvgError::Invalid("bitmap size mismatch".into()))
}

/// 完整解码 SVG 字节为 RGBA 位图（逻辑尺寸 = SVG 声明尺寸；按 `limit` 决定光栅宽度）。
pub fn render(bytes: &[u8], limit: Option<ScaleTo>) -> Result<RasterImage, SvgError> {
    if bytes.len() > MAX_SVG_BYTES {
        return Err(SvgError::Invalid("file too large".into()));
    }
    let key = hash_bytes(bytes);
    if let Some(image) = lookup(key, limit) {
        return Ok(image);
    }
    let (tree, w, h) = parse_tree(bytes)?;
    let (pw, ph, scale) = raster_dims(w, h, limit);
    let image = rasterize(&tree, w, h, pw, ph, scale)?;
    store(key, image.clone());
    Ok(image)
}

/// 后台预热：按缩略图宽度光栅并放入进程级缓存；已有足够大的缓存时跳过。
pub fn warm(bytes: &[u8], target_width: u32) -> Result<(), SvgError> {
    if bytes.len() > MAX_SVG_BYTES {
        return Err(SvgError::Invalid("file too large".into()));
    }
    let key = hash_bytes(bytes);
    if let Some(existing) = lock_cache().entries.get(&key) {
        let (w, h) = existing.image.size();
        let (desired_w, _, _) = raster_dims(w, h, Some(ScaleTo::Width(target_width)));
        if existing.image.pixel_size().0 >= desired_w {
            return Ok(());
        }
    }
    let (tree, w, h) = parse_tree(bytes)?;
    let (pw, ph, scale) = raster_dims(w, h, Some(ScaleTo::Width(target_width)));
    let image = rasterize(&tree, w, h, pw, ph, scale)?;
    store(key, image);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_gradient_embedded_avatar_and_light_theme() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
            <style>.d{display:none}@media (prefers-color-scheme: dark){.d{display:inline}}</style>
            <defs><linearGradient id="g" x2="0" y2="100%">
                <stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#000000"/>
            </linearGradient></defs>
            <rect width="40" height="20" fill="url(#g)"/>
            <g class="d"><rect width="40" height="20" fill="#ff0000"/></g>
        </svg>"##;
        let image = render(svg.as_bytes(), None).expect("svg");
        assert_eq!(image.size(), (40.0, 20.0));
        let (w, _) = image.pixel_size();
        let pixel = |x: u32, y: u32| -> [u8; 4] {
            let at = ((y * w + x) * 4) as usize;
            image.pixels()[at..at + 4].try_into().unwrap()
        };
        let top = pixel(w / 2, 0);
        let bottom = pixel(w / 2, image.pixel_size().1 - 1);
        assert!(top[0] > 200 && top[1] > 200, "top gradient stop: {top:?}");
        assert!(
            bottom[0] < 60 && bottom[1] < 60,
            "bottom gradient stop: {bottom:?}"
        );
        assert!(
            !(top[0] > 200 && top[1] < 80),
            "@media dark group stays hidden in light: {top:?}"
        );
    }

    #[test]
    fn rejects_invalid_xml_and_local_file_images() {
        assert!(render(b"<svg", None).is_err());
        let escaping = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
            <image width="10" height="10" href="C:/Windows/win.ini"/></svg>"##;
        let image = render(escaping, None).expect("file image ignored, canvas still renders");
        assert_eq!(image.size(), (10.0, 10.0));
        assert!(
            image
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| px[3] == 0)
        );
    }

    #[test]
    fn display_width_limits_raster_and_warm_cache_is_reused() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="400">
            <rect width="800" height="400" fill="#3366cc"/></svg>"##;
        let normal = render(svg, Some(ScaleTo::Width(400))).expect("svg");
        assert_eq!(normal.size(), (800.0, 400.0));
        assert_eq!(normal.pixel_size(), (400, 200));
        warm(svg, 512).expect("warm");
        let thumb = render(svg, Some(ScaleTo::Width(300))).expect("thumbnail from cache");
        assert_eq!(thumb.pixel_size().0, 512, "reuses pre-warmed larger raster");
    }
}
