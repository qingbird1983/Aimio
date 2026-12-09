//! 设置页配置值与界面文案的转换（Q-017）。
//! 从 `settings_view.rs` 拆出以守 600 行硬上限；`settings_view` 再 re-export 出去。

use aimio_config::{
    BodyWidth, DefaultLayout, DefaultTranslation, Language, OutlineSide, ProxyMode, Startup, Theme,
    TranslationEngine,
};
use gpui_kit::gpui::SharedString;

/// 下拉项的值：与 `config.json` 里写入的字面量一致，改动时两处一起改。
pub(crate) const LANGUAGE_ZH: &str = "zh-CN";
pub(crate) const LANGUAGE_EN: &str = "en-US";
pub(crate) const THEME_LIGHT: &str = "light";
pub(crate) const THEME_DARK: &str = "dark";
pub(crate) const STARTUP_LAST_DOCUMENT: &str = "last_document";
pub(crate) const STARTUP_LAST_WORKSPACE: &str = "last_workspace";
pub(crate) const STARTUP_EMPTY: &str = "empty";
pub(crate) const LAYOUT_SOURCE: &str = "source";
pub(crate) const LAYOUT_SPLIT: &str = "split";
pub(crate) const LAYOUT_PREVIEW: &str = "preview";
pub(crate) const TRANSLATION_REPLACE: &str = "replace";
pub(crate) const TRANSLATION_SIDE_BY_SIDE: &str = "side_by_side";
pub(crate) const BODY_STANDARD: &str = "standard";
pub(crate) const BODY_WIDE: &str = "wide";
pub(crate) const BODY_FULL: &str = "full";
pub(crate) const OUTLINE_LEFT: &str = "left";
pub(crate) const OUTLINE_RIGHT: &str = "right";
pub(crate) const PROXY_AUTO: &str = "auto";
pub(crate) const PROXY_MANUAL: &str = "manual";

pub(crate) fn language_value(language: Language) -> SharedString {
    match language {
        Language::ZhCn => LANGUAGE_ZH,
        Language::EnUs => LANGUAGE_EN,
    }
    .into()
}

pub(crate) fn language_of(value: &str) -> Option<Language> {
    match value {
        LANGUAGE_ZH => Some(Language::ZhCn),
        LANGUAGE_EN => Some(Language::EnUs),
        _ => None,
    }
}

pub(crate) fn theme_value(theme: Theme) -> SharedString {
    match theme {
        Theme::Light => THEME_LIGHT,
        Theme::Dark => THEME_DARK,
    }
    .into()
}

pub(crate) fn theme_of(value: &str) -> Option<Theme> {
    match value {
        THEME_LIGHT => Some(Theme::Light),
        THEME_DARK => Some(Theme::Dark),
        _ => None,
    }
}

pub(crate) fn startup_value(startup: Startup) -> SharedString {
    match startup {
        Startup::LastDocument => STARTUP_LAST_DOCUMENT,
        Startup::LastWorkspace => STARTUP_LAST_WORKSPACE,
        Startup::Empty => STARTUP_EMPTY,
    }
    .into()
}

pub(crate) fn startup_of(value: &str) -> Option<Startup> {
    match value {
        STARTUP_LAST_DOCUMENT => Some(Startup::LastDocument),
        STARTUP_LAST_WORKSPACE => Some(Startup::LastWorkspace),
        STARTUP_EMPTY => Some(Startup::Empty),
        _ => None,
    }
}

pub(crate) fn default_layout_value(layout: DefaultLayout) -> SharedString {
    match layout {
        DefaultLayout::Source => LAYOUT_SOURCE,
        DefaultLayout::Split => LAYOUT_SPLIT,
        DefaultLayout::Preview => LAYOUT_PREVIEW,
    }
    .into()
}

pub(crate) fn default_layout_of(value: &str) -> Option<DefaultLayout> {
    match value {
        LAYOUT_SOURCE => Some(DefaultLayout::Source),
        LAYOUT_SPLIT => Some(DefaultLayout::Split),
        LAYOUT_PREVIEW => Some(DefaultLayout::Preview),
        _ => None,
    }
}

pub(crate) fn default_translation_value(translation: DefaultTranslation) -> SharedString {
    match translation {
        DefaultTranslation::Replace => TRANSLATION_REPLACE,
        DefaultTranslation::SideBySide => TRANSLATION_SIDE_BY_SIDE,
    }
    .into()
}

pub(crate) fn default_translation_of(value: &str) -> Option<DefaultTranslation> {
    match value {
        TRANSLATION_REPLACE => Some(DefaultTranslation::Replace),
        TRANSLATION_SIDE_BY_SIDE => Some(DefaultTranslation::SideBySide),
        _ => None,
    }
}

/// 并发段数的可选集合（Q-068）：与设置页 segmented 的段位一一对应，缺省 3。
pub(crate) const CONCURRENCY_CHOICES: [u32; 5] = [1, 2, 3, 4, 8];

pub(crate) fn concurrency_index(concurrency: u32) -> usize {
    CONCURRENCY_CHOICES
        .iter()
        .position(|choice| *choice >= concurrency)
        .unwrap_or(CONCURRENCY_CHOICES.len() - 1)
}

pub(crate) fn concurrency_of(value: &str) -> Option<u32> {
    CONCURRENCY_CHOICES
        .iter()
        .find(|choice| choice.to_string() == value)
        .copied()
}

pub(crate) fn body_width_value(width: BodyWidth) -> SharedString {
    match width {
        BodyWidth::Standard => BODY_STANDARD,
        BodyWidth::Wide => BODY_WIDE,
        BodyWidth::Full => BODY_FULL,
    }
    .into()
}

pub(crate) fn body_width_of(value: &str) -> Option<BodyWidth> {
    match value {
        BODY_STANDARD => Some(BodyWidth::Standard),
        BODY_WIDE => Some(BodyWidth::Wide),
        BODY_FULL => Some(BodyWidth::Full),
        _ => None,
    }
}

pub(crate) fn body_width_index(width: BodyWidth) -> usize {
    match width {
        BodyWidth::Standard => 0,
        BodyWidth::Wide => 1,
        BodyWidth::Full => 2,
    }
}

pub(crate) fn outline_side_value(side: OutlineSide) -> SharedString {
    match side {
        OutlineSide::Left => OUTLINE_LEFT,
        OutlineSide::Right => OUTLINE_RIGHT,
    }
    .into()
}

pub(crate) fn outline_side_of(value: &str) -> Option<OutlineSide> {
    match value {
        OUTLINE_LEFT => Some(OutlineSide::Left),
        OUTLINE_RIGHT => Some(OutlineSide::Right),
        _ => None,
    }
}

pub(crate) fn outline_side_index(side: OutlineSide) -> usize {
    match side {
        OutlineSide::Left => 0,
        OutlineSide::Right => 1,
    }
}

pub(crate) fn theme_index(theme: Theme) -> usize {
    match theme {
        Theme::Light => 0,
        Theme::Dark => 1,
    }
}

pub(crate) fn layout_index(layout: DefaultLayout) -> usize {
    match layout {
        DefaultLayout::Source => 0,
        DefaultLayout::Split => 1,
        DefaultLayout::Preview => 2,
    }
}

pub(crate) fn translation_index(translation: DefaultTranslation) -> usize {
    match translation {
        DefaultTranslation::Replace => 0,
        DefaultTranslation::SideBySide => 1,
    }
}

pub(crate) fn engine_index(engine: TranslationEngine) -> usize {
    match engine {
        TranslationEngine::Free => 0,
        TranslationEngine::Model => 1,
    }
}

pub(crate) fn proxy_mode_value(mode: ProxyMode) -> SharedString {
    match mode {
        ProxyMode::Auto => PROXY_AUTO,
        ProxyMode::Manual => PROXY_MANUAL,
    }
    .into()
}

pub(crate) fn proxy_mode_of(value: &str) -> Option<ProxyMode> {
    match value {
        PROXY_AUTO => Some(ProxyMode::Auto),
        PROXY_MANUAL => Some(ProxyMode::Manual),
        _ => None,
    }
}

pub(crate) fn proxy_mode_index(mode: ProxyMode) -> usize {
    match mode {
        ProxyMode::Auto => 0,
        ProxyMode::Manual => 1,
    }
}

/// 配置语言 → gpui-kit 自己的文案语言（它的键是 `zh-CN` / `en`）。
pub(crate) fn kit_locale(language: Language) -> &'static str {
    match language {
        Language::ZhCn => "zh-CN",
        Language::EnUs => "en",
    }
}
