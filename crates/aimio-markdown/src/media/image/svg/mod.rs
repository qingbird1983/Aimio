//! SVG 图片解码：`resvg` 完整解析并在后台光栅为 RGBA 位图，交 cpui `ui.image` 显示。
//!
//! 取代早期自研的“纯色路径 + 定位文字”子集：完整支持渐变、裁剪（clipPath）、蒙版、
//! 滤镜、内嵌 `<image>`（data URL）、CSS 样式与文本布局（tspan/textLength/rotate）。
//! 单张 SVG 以 2× 固有尺寸光栅化，受最大边长与像素上限约束；结果作为普通 `RasterImage`
//! 进入既有图片缓存/排版/绘制路径，主题切换与 `<picture>` 亮暗选择由上层处理。

use std::sync::{Arc, OnceLock};

use resvg::usvg;

use super::RasterImage;

/// 输入 SVG 字节上限（与旧子集同口径，4 MiB）。
const MAX_SVG_BYTES: usize = 4 * 1024 * 1024;
/// 固有色光栅倍率（覆盖 2× 屏幕；受下面上限约束）。
const RASTER_SCALE: f32 = 2.0;
/// 单边像素上限。
const MAX_EDGE: f32 = 4096.0;
/// 总像素上限（与位图解码 8M 上限一致）。
const MAX_PIXELS: f32 = 8_000_000.0;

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

/// 完整解码 SVG 字节为 RGBA 位图（逻辑尺寸 = SVG 声明尺寸）。
pub fn render(bytes: &[u8]) -> Result<RasterImage, SvgError> {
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
    let mut scale = RASTER_SCALE;
    scale = scale.min(MAX_EDGE / w.max(h));
    scale = scale.min((MAX_PIXELS / (w * h)).sqrt());
    let pw = (w * scale).round().max(1.0) as u32;
    let ph = (h * scale).round().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(pw, ph)
        .ok_or_else(|| SvgError::Invalid("bitmap allocation failed".into()))?;
    resvg::render(
        &tree,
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
    let logical_w = w.round().max(1.0) as u32;
    let logical_h = h.round().max(1.0) as u32;
    RasterImage::from_parts(rgba, pw, ph, logical_w, logical_h)
        .ok_or_else(|| SvgError::Invalid("bitmap size mismatch".into()))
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
        let image = render(svg.as_bytes()).expect("svg");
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
        assert!(render(b"<svg").is_err());
        let escaping = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
            <image width="10" height="10" href="C:/Windows/win.ini"/></svg>"##;
        let image = render(escaping).expect("file image ignored, canvas still renders");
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
}
