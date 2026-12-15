//! v2–v5 配置结构（迁移读取用，Phase-6 W0 自 lib.rs 拆出）。

use serde::Deserialize;

use crate::{
    BodyWidth, DefaultLayout, DefaultTranslation, LocaleChoice, ModelRef, ProviderProfile,
    RAIL_OPACITY_DEFAULT, RecentDocument, SIDEBAR_WIDTH_DEFAULT, Startup, Theme, TranslationEngine,
};

/// v2–v5 配置结构（迁移读取用）：字段是旧版本的超集，缺字段按 v6 的默认值补齐。
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub(crate) struct LegacyConfig {
    pub(crate) version: u32,
    pub(crate) theme: Theme,
    pub(crate) language: LocaleChoice,
    pub(crate) providers: Vec<ProviderProfile>,
    /// v5 才有；v2–v4 缺失时按下面的规则推断。
    pub(crate) translation_engine: Option<TranslationEngine>,
    /// v2–v5 的“默认模型”，实际只服务翻译。
    pub(crate) default_model: Option<ModelRef>,
    /// v4–v5 的免费源选择。
    pub(crate) free_translation: Option<String>,
    /// v1 迁移出来的旧缓存回退模型。
    pub(crate) legacy_scope_model: Option<ModelRef>,
    pub(crate) workspaces: Vec<String>,
    pub(crate) recent: Vec<RecentDocument>,
    pub(crate) startup: Startup,
    pub(crate) rail_glass: bool,
    pub(crate) rail_opacity: u8,
    pub(crate) default_layout: DefaultLayout,
    pub(crate) default_translation: DefaultTranslation,
    pub(crate) body_width: BodyWidth,
    pub(crate) sidebar_width: u32,
}

impl Default for LegacyConfig {
    fn default() -> Self {
        Self {
            version: 0,
            theme: Theme::default(),
            language: LocaleChoice::default(),
            providers: Vec::new(),
            translation_engine: None,
            default_model: None,
            free_translation: None,
            legacy_scope_model: None,
            workspaces: Vec::new(),
            recent: Vec::new(),
            startup: Startup::default(),
            rail_glass: true,
            rail_opacity: RAIL_OPACITY_DEFAULT,
            default_layout: DefaultLayout::default(),
            default_translation: DefaultTranslation::default(),
            body_width: BodyWidth::default(),
            sidebar_width: SIDEBAR_WIDTH_DEFAULT,
        }
    }
}
