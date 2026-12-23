//! 提供商品牌标识:彩色 logo(Simple Icons,CC0)+ 无图首字回退。
//!
//! 匹配顺序与别名表逐条移植原项目 `provider_logo.rs`:名称 → 基址 → 首个模型 id;
//! 识别不到时用品牌色圆角块 + 首字,不猜 logo。资源:`assets/provider-logos/`(SVG 源 +
//! 128×128 PNG;cpui 没有 SVG 渲染,PNG 解码一次后缓存)。

use std::sync::OnceLock;

use cpui::{Bitmap, Color, Ui};

/// 打包的 PNG(编译期嵌入;体积合计 ~57KB)。
const ASSETS: &[(&str, &[u8])] = &[
    (
        "alibabacloud",
        include_bytes!("../../assets/provider-logos/alibabacloud.png"),
    ),
    (
        "anthropic",
        include_bytes!("../../assets/provider-logos/anthropic.png"),
    ),
    (
        "baidu",
        include_bytes!("../../assets/provider-logos/baidu.png"),
    ),
    (
        "bytedance",
        include_bytes!("../../assets/provider-logos/bytedance.png"),
    ),
    (
        "cloudflare",
        include_bytes!("../../assets/provider-logos/cloudflare.png"),
    ),
    (
        "deepseek",
        include_bytes!("../../assets/provider-logos/deepseek.png"),
    ),
    (
        "google",
        include_bytes!("../../assets/provider-logos/google.png"),
    ),
    (
        "googlegemini",
        include_bytes!("../../assets/provider-logos/googlegemini.png"),
    ),
    (
        "meta",
        include_bytes!("../../assets/provider-logos/meta.png"),
    ),
    (
        "microsoft",
        include_bytes!("../../assets/provider-logos/microsoft.png"),
    ),
    (
        "minimax",
        include_bytes!("../../assets/provider-logos/minimax.png"),
    ),
    (
        "mistralai",
        include_bytes!("../../assets/provider-logos/mistralai.png"),
    ),
    (
        "modelscope",
        include_bytes!("../../assets/provider-logos/modelscope.png"),
    ),
    (
        "moonshotai",
        include_bytes!("../../assets/provider-logos/moonshotai.png"),
    ),
    (
        "nvidia",
        include_bytes!("../../assets/provider-logos/nvidia.png"),
    ),
    (
        "ollama",
        include_bytes!("../../assets/provider-logos/ollama.png"),
    ),
    (
        "openai",
        include_bytes!("../../assets/provider-logos/openai.png"),
    ),
    (
        "opencode",
        include_bytes!("../../assets/provider-logos/opencode.png"),
    ),
    (
        "openrouter",
        include_bytes!("../../assets/provider-logos/openrouter.png"),
    ),
    (
        "perplexity",
        include_bytes!("../../assets/provider-logos/perplexity.png"),
    ),
    (
        "qwen",
        include_bytes!("../../assets/provider-logos/qwen.png"),
    ),
];

/// 名称 / 基址里的片段 → slug(小写包含匹配)。
const ALIASES: &[(&str, &str)] = &[
    ("anthropic", "anthropic"),
    ("claude", "anthropic"),
    ("alibabacloud", "alibabacloud"),
    ("aliyun", "alibabacloud"),
    ("dashscope", "alibabacloud"),
    ("baidu", "baidu"),
    ("ernie", "baidu"),
    ("wenxin", "baidu"),
    ("bytedance", "bytedance"),
    ("doubao", "bytedance"),
    ("volcengine", "bytedance"),
    ("cloudflare", "cloudflare"),
    ("deepseek", "deepseek"),
    ("gemini", "googlegemini"),
    ("google", "google"),
    ("kimi", "moonshotai"),
    ("moonshot", "moonshotai"),
    ("meta", "meta"),
    ("llama", "meta"),
    ("microsoft", "microsoft"),
    ("minimax", "minimax"),
    ("mistral", "mistralai"),
    ("modelscope", "modelscope"),
    ("nvidia", "nvidia"),
    ("ollama", "ollama"),
    ("openai", "openai"),
    ("chatgpt", "openai"),
    ("opencode", "opencode"),
    ("openrouter", "openrouter"),
    ("perplexity", "perplexity"),
    ("qwen", "qwen"),
    ("tongyi", "qwen"),
];

/// 品牌标识统一入口(模型页卡、添加服务、编辑器标题、翻译页下拉)。
pub(crate) fn show(
    ui: &mut Ui<'_>,
    name: &str,
    base_url: &str,
    model_hint: Option<&str>,
    size: f32,
) {
    match slug(name, base_url, model_hint) {
        Some(slug) => logo(ui, slug, size),
        None => monogram(ui, name, base_url, size),
    }
}

/// 已知品牌的彩色 logo:白底圆角块(α0.94),图形占 0.78(与原项目一致)。
fn logo(ui: &mut Ui<'_>, slug: &str, size: f32) {
    let image = size * 0.78;
    let white = Color::hex(0xffffff).alpha(0.94);
    ui.column()
        .w(size)
        .h(size)
        .rounded(5.)
        .bg(white)
        .items_center()
        .justify_center()
        .children(|ui| {
            if let Some(bitmap) = bitmap(slug) {
                ui.image(bitmap).w(image).h(image);
            }
        });
}

/// 无 logo:品牌色圆角块 + 首字(白字,半字号,medium)。
fn monogram(ui: &mut Ui<'_>, name: &str, base_url: &str, size: f32) {
    let initial = initial_of(name);
    let color = brand_color(name, base_url);
    ui.column()
        .w(size)
        .h(size)
        .rounded(5.)
        .bg(color)
        .items_center()
        .justify_center()
        .children(|ui| {
            ui.text(initial)
                .text_size(size * 0.5)
                .font_medium()
                .text_color(Color::hex(0xffffff));
        });
}

/// 首字:第一个字母或数字(大写);没有时 `?`。
fn initial_of(name: &str) -> String {
    name.chars()
        .find(|ch| ch.is_alphanumeric())
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned())
}

/// 品牌匹配:名称 → 基址 → 首个模型 id。
/// 品牌标识位图（供官方 `menu_item(...).icon(&bitmap)` 使用）。
pub(crate) fn bitmap_for(
    name: &str,
    base_url: &str,
    model_hint: Option<&str>,
) -> Option<&'static Bitmap> {
    bitmap(slug(name, base_url, model_hint)?)
}

pub(crate) fn slug(name: &str, base_url: &str, model_hint: Option<&str>) -> Option<&'static str> {
    by_name(name)
        .or_else(|| by_name(base_url))
        .or_else(|| model_hint.and_then(by_name))
}

fn by_name(value: &str) -> Option<&'static str> {
    let key = value.to_ascii_lowercase();
    ALIASES
        .iter()
        .find(|(needle, _)| key.contains(needle))
        .map(|(_, slug)| *slug)
}

/// 首字块底色(原项目 HSL 折成 hex)。
fn brand_color(name: &str, base_url: &str) -> Color {
    let key = format!("{name} {base_url}").to_ascii_lowercase();
    let hex = if key.contains("deepseek") {
        0x588FFD
    } else if key.contains("openai") || key.contains("chatgpt") {
        0x1A1A1A
    } else if key.contains("anthropic") || key.contains("claude") {
        0x333333
    } else if key.contains("qwen") || key.contains("aliyun") || key.contains("dashscope") {
        0x8D52E0
    } else if key.contains("minimax") {
        0xE43A72
    } else if key.contains("moonshot") || key.contains("kimi") {
        0x367EE2
    } else if key.contains("zhipu") || key.contains("glm") || key.contains("bigmodel") {
        0x3C57DD
    } else if key.contains("ollama") {
        0x404040
    } else {
        0x737373
    };
    Color::hex(hex)
}

/// 打包 PNG 的解码缓存(每种 slug 只解一次)。
fn bitmap(slug: &str) -> Option<&'static Bitmap> {
    static CACHE: OnceLock<Vec<(&'static str, Bitmap)>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        ASSETS
            .iter()
            .filter_map(|(slug, png)| Bitmap::from_png(png).ok().map(|bitmap| (*slug, bitmap)))
            .collect()
    });
    cache
        .iter()
        .find(|(name, _)| *name == slug)
        .map(|(_, bitmap)| bitmap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_alias_points_at_a_packaged_logo() {
        for (_, slug) in ALIASES {
            assert!(
                ASSETS.iter().any(|(name, _)| name == slug),
                "missing asset {slug}"
            );
        }
        // slug 唯一:重复会命中错误的那张图。
        for (index, (slug, _)) in ASSETS.iter().enumerate() {
            assert!(
                !ASSETS[..index].iter().any(|(seen, _)| seen == slug),
                "duplicate asset {slug}"
            );
        }
    }

    #[test]
    fn matching_goes_name_then_url_then_model() {
        assert_eq!(slug("DeepSeek", "", None), Some("deepseek"));
        assert_eq!(
            slug("自定义", "https://api.moonshot.cn/v1", None),
            Some("moonshotai")
        );
        assert_eq!(
            slug("自定义", "https://example.com", Some("claude-sonnet")),
            Some("anthropic")
        );
        assert_eq!(slug("未知服务", "https://example.com", None), None);
    }

    #[test]
    fn monogram_falls_back_to_initial_and_brand_color() {
        assert_eq!(initial_of("deepseek"), "D");
        assert_eq!(initial_of("  智谱 GLM"), "智");
        assert_eq!(initial_of(""), "?");
        assert_eq!(brand_color("DeepSeek", ""), Color::hex(0x588FFD));
        assert_eq!(brand_color("未知", ""), Color::hex(0x737373));
    }
}
