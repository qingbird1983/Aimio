//! 模型商品牌标识：本地彩色 SVG（Simple Icons，CC0）+ 首字母兜底。
//!
//! 匹配顺序：显示名 → 接口地址 → 模型 ID 前缀；识别不到时用带品牌色的首字母块，
//! 不猜图标。深色品牌图标放在浅色圆角底上，亮 / 暗主题都看得见。

use gpui_kit::gpui::{
    AnyElement, App as GpuiApp, Hsla, IntoElement, ParentElement as _, SharedString, Styled as _,
    div, hsla, img, px,
};
use loommd_config::ProviderProfile;
use loommd_translate::FreeSource;

/// 与 `assets/provider-logos/` 下的文件一一对应。
const SLUGS: &[&str] = &[
    "alibabacloud",
    "anthropic",
    "baidu",
    "bytedance",
    "cloudflare",
    "deepseek",
    "google",
    "googlegemini",
    "meta",
    "microsoft",
    "minimax",
    "mistralai",
    "modelscope",
    "moonshotai",
    "nvidia",
    "ollama",
    "openai",
    "opencode",
    "openrouter",
    "perplexity",
    "qwen",
];

/// 名称 / 域名里的品牌片段 → 图标 slug。
const NAME_ALIASES: &[(&str, &str)] = &[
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

pub(crate) fn provider_logo(provider: &ProviderProfile, size: f32, cx: &GpuiApp) -> AnyElement {
    let model_hint = provider.models.first().map(|model| model.id.as_str());
    logo_from(&provider.name, &provider.base_url, model_hint, size, cx)
}

/// 内置免费翻译源的服务商标识（Microsoft / Google）。
pub(crate) fn free_source_logo(source: FreeSource, size: f32) -> AnyElement {
    let slug = match source {
        FreeSource::Microsoft => "microsoft",
        FreeSource::Google => "google",
    };
    logo_slug(slug, size)
}

/// 弹窗里还没保存成 `ProviderProfile` 时用：按当前输入的名称 / 地址 / 模型 ID 取图标。
pub(crate) fn logo_from(
    name: &str,
    base_url: &str,
    model_hint: Option<&str>,
    size: f32,
    _cx: &GpuiApp,
) -> AnyElement {
    match slug_for_parts(name, base_url, model_hint) {
        Some(slug) => logo_slug(slug, size),
        None => div()
            .w(px(size))
            .h(px(size))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .child(monogram(name, base_url, size))
            .into_any_element(),
    }
}

/// 已知 slug 的彩色标志：浅色圆角底保证深色标志在暗色主题下仍可见。
fn logo_slug(slug: &str, size: f32) -> AnyElement {
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .bg(hsla(0., 0., 1., 0.94))
        .child(
            img(SharedString::from(format!("provider-logos/{slug}.svg")))
                .w(px(size * 0.78))
                .h(px(size * 0.78)),
        )
        .into_any_element()
}

/// 首字母块（无品牌资产时）。
fn monogram(name: &str, base_url: &str, size: f32) -> AnyElement {
    let initial = name
        .chars()
        .find(|ch| ch.is_alphanumeric())
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned());
    let color = brand_color(name, base_url);
    div()
        .w(px(size))
        .h(px(size))
        .rounded(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .bg(color)
        .text_size(px(size * 0.5))
        .font_weight(gpui_kit::gpui::FontWeight::SEMIBOLD)
        .text_color(hsla(0., 0., 1., 1.))
        .child(initial)
        .into_any_element()
}

fn brand_color(name: &str, base_url: &str) -> Hsla {
    let key = format!("{name} {base_url}").to_ascii_lowercase();
    if key.contains("deepseek") {
        hsla(220. / 360., 0.98, 0.67, 1.)
    } else if key.contains("openai") || key.contains("chatgpt") {
        hsla(0., 0., 0.10, 1.)
    } else if key.contains("anthropic") || key.contains("claude") {
        hsla(0., 0., 0.20, 1.)
    } else if key.contains("qwen") || key.contains("aliyun") || key.contains("dashscope") {
        hsla(265. / 360., 0.70, 0.60, 1.)
    } else if key.contains("minimax") {
        hsla(340. / 360., 0.76, 0.56, 1.)
    } else if key.contains("moonshot") || key.contains("kimi") {
        hsla(215. / 360., 0.75, 0.55, 1.)
    } else if key.contains("zhipu") || key.contains("glm") || key.contains("bigmodel") {
        hsla(230. / 360., 0.70, 0.55, 1.)
    } else if key.contains("ollama") {
        hsla(0., 0., 0.25, 1.)
    } else {
        hsla(0., 0., 0.45, 1.)
    }
}

/// 匹配品牌图标；识别不到返回 `None`。
fn slug_for_parts(name: &str, base_url: &str, model_hint: Option<&str>) -> Option<&'static str> {
    by_name(name)
        .or_else(|| by_name(base_url))
        .or_else(|| model_hint.and_then(by_name))
}

fn by_name(value: &str) -> Option<&'static str> {
    let key = value.to_ascii_lowercase();
    NAME_ALIASES
        .iter()
        .find(|(needle, _)| key.contains(needle))
        .map(|(_, slug)| *slug)
        .filter(|slug| SLUGS.contains(slug))
}

/// 给测试用：确认资产与别名表一致。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_alias_points_at_a_packaged_logo() {
        for (_, slug) in NAME_ALIASES {
            assert!(SLUGS.contains(slug), "missing logo for {slug}");
        }
    }
}
