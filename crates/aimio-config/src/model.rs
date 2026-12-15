//! 模型商 / 模型数据模型与 v1 → v2 迁移（Q-038）。
//!
//! 从 `lib.rs` 拆出以守 600 行硬上限；对外类型经 `lib.rs` re-export，路径不变。

use serde::{Deserialize, Serialize};

use crate::{
    BodyWidth, Config, DefaultLayout, DefaultTranslation, FORMAT_VERSION, Features, LocaleChoice,
    ProviderKind, RAIL_OPACITY_DEFAULT, RAIL_OPACITY_MAX, RAIL_OPACITY_MIN, RecentDocument,
    SIDEBAR_WIDTH_DEFAULT, Startup, Theme, TranslationEngine, clamp_sidebar_width,
};

/// 模型商接口协议。当前只支持 OpenAI 兼容；字段先落盘，后续加协议不必再改结构。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Protocol {
    #[default]
    #[serde(rename = "openai", alias = "open_ai")]
    OpenAi,
    #[serde(rename = "anthropic")]
    Anthropic,
}

/// 模型支持的附件类型（本期只落数据，UI 后续开放）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attachments {
    pub image: bool,
    pub pdf: bool,
    pub video: bool,
    pub audio: bool,
}

impl ProviderKind {
    /// 内部 ID 前缀：内置商固定，自定义商也用它生成实例 ID。
    pub fn slug(self) -> &'static str {
        match self {
            Self::DeepSeek => "deepseek",
            Self::OpenCodeGo => "opencode-go",
            Self::ZhipuGlm => "zhipu-glm",
            Self::Custom => "custom",
        }
    }

    /// 新建实例时的建议显示名（品牌名不随界面语言变化）。
    pub fn preset_name(self) -> &'static str {
        match self {
            Self::DeepSeek => "DeepSeek",
            Self::OpenCodeGo => "OpenCode Go",
            Self::ZhipuGlm => "Zhipu GLM",
            Self::Custom => "Custom",
        }
    }
}

/// 单个模型的可调参数。本期 UI 不暴露，只承接 v1 配置迁移来的「关闭推理」。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelParams {
    /// 是否请求关闭模型的思考 / 推理模式（`thinking: {type: disabled}`）。
    pub disable_reasoning: Option<bool>,
}

/// 模型商下的一个模型。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelProfile {
    /// 请求里使用的模型 ID（如 `deepseek-flash`），同一模型商内唯一。
    pub id: String,
    /// 显示名；默认等于 `id`。
    pub name: String,
    /// 是否出现在默认模型下拉里；缺省为 `true`。
    pub enabled: Option<bool>,
    /// 上下文窗口（token）；`None` 表示按目录 / 服务端默认。
    pub context_window: Option<u32>,
    /// 最大输出（token）。
    pub max_output: Option<u32>,
    /// 可选推理等级（如 `low` / `medium` / `high` / `max`）；空表示不区分。
    pub reasoning: Vec<String>,
    /// 支持的附件类型。
    pub attachments: Attachments,
    pub params: ModelParams,
}

impl ModelProfile {
    pub fn new(id: impl Into<String>) -> Self {
        let id = id.into();
        Self {
            name: id.clone(),
            id,
            ..Self::default()
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.unwrap_or(true)
    }
}

/// 一个模型商实例。
///
/// **预设不是单例**：同一内置商可以建多个实例（如两个 DeepSeek 账号各用各的 key），
/// `kind` 相同但 `id` / `name` / key / 模型清单互相独立。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderProfile {
    /// 内部稳定标识：内置商取预设 slug（`deepseek`），第二个实例自动加 `-2`；不可编辑。
    pub id: String,
    /// 用户看到的名称；全表唯一、可改。默认模型下拉用它识别实例。
    pub name: String,
    /// 预设来源，只用于展示与新建时回填。
    pub kind: ProviderKind,
    /// 接口基址，不带结尾斜杠。
    pub base_url: String,
    pub protocol: Protocol,
    /// API key（存配置目录，不入库）。
    pub api_key: String,
    /// 环境变量名（如 `DEEPSEEK_API_KEY`）；当 `api_key` 为空时从该环境变量读取。
    pub key_env: Option<String>,
    /// 整个实例是否启用；缺省为 `true`。禁用后不参与默认模型选择。
    pub enabled: Option<bool>,
    /// 该实例下已选的模型。
    pub models: Vec<ModelProfile>,
}

impl ProviderProfile {
    pub fn model(&self, id: &str) -> Option<&ModelProfile> {
        self.models.iter().find(|model| model.id == id)
    }

    /// 实际生效的 API key：已填写的 `api_key` 优先，为空时按 `key_env` 读环境变量。
    pub fn effective_api_key(&self) -> String {
        if !self.api_key.trim().is_empty() {
            return self.api_key.trim().to_owned();
        }
        self.key_env
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .and_then(|name| std::env::var(name).ok())
            .map(|value| value.trim().to_owned())
            .unwrap_or_default()
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.unwrap_or(true)
    }

    /// 可变访问指定模型(设置页调参用)。
    pub fn model_mut(&mut self, id: &str) -> Option<&mut ModelProfile> {
        self.models.iter_mut().find(|model| model.id == id)
    }
}

/// 默认翻译模型的引用；改名不影响引用，删模型才失效。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelRef {
    pub provider_id: String,
    pub model_id: String,
}

/// v1 配置里的单 provider 结构，只用于读旧文件迁移（Q-038）。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct ProviderConfigV1 {
    kind: ProviderKind,
    base_url: Option<String>,
    model: Option<String>,
    api_key: Option<String>,
    disable_reasoning: Option<bool>,
}

/// v1 配置文件结构；字段与 v2 相同，区别只在 `provider`。
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub(crate) struct ConfigV1 {
    #[allow(dead_code)]
    version: u32,
    theme: Theme,
    language: LocaleChoice,
    provider: ProviderConfigV1,
    workspaces: Vec<String>,
    recent: Vec<RecentDocument>,
    startup: Startup,
    rail_glass: bool,
    rail_opacity: u8,
    default_layout: DefaultLayout,
    default_translation: DefaultTranslation,
    body_width: BodyWidth,
    sidebar_width: u32,
}

impl Default for ConfigV1 {
    fn default() -> Self {
        Self {
            version: 1,
            theme: Theme::default(),
            language: LocaleChoice::default(),
            provider: ProviderConfigV1::default(),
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

/// 名称唯一性比较口径：去首尾空格、忽略 ASCII 大小写。
fn normalize_provider_name(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

impl Config {
    /// v1 迁移：一个扁平 provider → 一个实例 + 一个模型 + 翻译功能的模型引用。
    ///
    /// 旧字段全空时不凭空造实例（首次运行写下的默认配置就是这种）。
    /// `legacy_scope_model` 记住迁移出来的模型，只有它读旧缓存作用域。
    pub(crate) fn from_v1(v1: ConfigV1) -> Self {
        let mut config = Self {
            version: FORMAT_VERSION,
            theme: v1.theme,
            language: v1.language,
            providers: Vec::new(),
            features: Features::default(),
            workspaces: v1.workspaces,
            recent: v1.recent,
            startup: v1.startup,
            rail_glass: v1.rail_glass,
            rail_opacity: v1.rail_opacity.clamp(RAIL_OPACITY_MIN, RAIL_OPACITY_MAX),
            default_layout: v1.default_layout,
            default_translation: v1.default_translation,
            body_width: v1.body_width,
            reading_font_size: crate::READING_FONT_SIZE_DEFAULT,
            reading_line_height: crate::READING_LINE_HEIGHT_DEFAULT,
            sidebar_width: clamp_sidebar_width(v1.sidebar_width),
            outline_side: crate::OutlineSide::default(),
            shortcuts: std::collections::BTreeMap::new(),
            opened_file_hides_sidebar: true,
            scroll_sync: None,
            updates: crate::UpdateSettings::default(),
            proxy: crate::ProxySettings::default(),
            show_status_bar: false,
            reduce_motion: false,
        };

        let old = v1.provider;
        let base_url = old.base_url.unwrap_or_default().trim().to_owned();
        let api_key = old.api_key.unwrap_or_default();
        let model = old.model.unwrap_or_default().trim().to_owned();
        if base_url.is_empty() && api_key.is_empty() && model.is_empty() {
            return config;
        }

        let id = config.next_provider_id(old.kind);
        let name = config.unique_provider_name(old.kind.preset_name());
        let mut provider = ProviderProfile {
            id: id.clone(),
            name,
            kind: old.kind,
            base_url: base_url.trim_end_matches('/').to_owned(),
            api_key,
            models: Vec::new(),
            ..ProviderProfile::default()
        };
        if !model.is_empty() {
            let mut profile = ModelProfile::new(model);
            profile.params.disable_reasoning = old.disable_reasoning;
            let disable_reasoning = profile.params.disable_reasoning;
            provider.models.push(profile);
            let reference = ModelRef {
                provider_id: id,
                model_id: provider.models[0].id.clone(),
            };
            config.features.translation.model = Some(reference.clone());
            config.features.translation.legacy_scope_model = Some(reference);
            config.features.translation.engine = TranslationEngine::Model;
            config.features.translation.disable_reasoning = disable_reasoning;
        }
        config.providers.push(provider);
        config
    }

    /// 可变访问指定基座(设置页编辑用)。
    pub fn provider_mut(&mut self, id: &str) -> Option<&mut ProviderProfile> {
        self.providers.iter_mut().find(|provider| provider.id == id)
    }

    pub fn provider(&self, id: &str) -> Option<&ProviderProfile> {
        self.providers.iter().find(|provider| provider.id == id)
    }

    /// 翻译使用的实例与模型；实例 / 模型被删或被禁用时为 `None`。
    pub fn translation_selection(&self) -> Option<(&ProviderProfile, &ModelProfile)> {
        let reference = self.features.translation.model.as_ref()?;
        let provider = self.provider(&reference.provider_id)?;
        if !provider.is_enabled() {
            return None;
        }
        let model = provider.model(&reference.model_id)?;
        model.is_enabled().then_some((provider, model))
    }

    /// 设置翻译使用的模型；实例或模型不存在 / 被禁用时返回 `false` 且不改配置。
    pub fn set_translation_model(&mut self, provider_id: &str, model_id: &str) -> bool {
        let Some(provider) = self.provider(provider_id) else {
            return false;
        };
        if !provider.is_enabled()
            || !provider
                .model(model_id)
                .is_some_and(ModelProfile::is_enabled)
        {
            return false;
        }
        self.features.translation.model = Some(ModelRef {
            provider_id: provider_id.to_owned(),
            model_id: model_id.to_owned(),
        });
        true
    }

    /// 翻译的模型引用失效时回退到第一个启用的可用模型；返回是否改了配置。
    pub fn ensure_translation_model(&mut self) -> bool {
        if self.translation_selection().is_some() {
            return false;
        }
        let next = self
            .providers
            .iter()
            .filter(|provider| provider.is_enabled())
            .find_map(|provider| {
                provider
                    .models
                    .iter()
                    .find(|model| model.is_enabled())
                    .map(|model| ModelRef {
                        provider_id: provider.id.clone(),
                        model_id: model.id.clone(),
                    })
            });
        let changed = self.features.translation.model != next;
        self.features.translation.model = next;
        changed
    }

    /// 翻译是否关闭思考模式：功能设置优先，其次模型默认，最后 `false`。
    pub fn translation_disable_reasoning(&self) -> bool {
        self.features
            .translation
            .disable_reasoning
            .or_else(|| {
                self.translation_selection()
                    .and_then(|(_, model)| model.params.disable_reasoning)
            })
            .unwrap_or(false)
    }

    /// 并发翻译段数：配置值钳到 1~8，缺省 3；`1` 即逐段串行。
    pub fn translation_concurrency(&self) -> u32 {
        self.features
            .translation
            .concurrency
            .unwrap_or(3)
            .clamp(1, 8)
    }

    /// 分屏滚动同步开关（Q-069）：缺字段默认开。
    pub fn scroll_sync_enabled(&self) -> bool {
        self.scroll_sync.unwrap_or(true)
    }

    /// 实例 / 模型是否被占用（名称全表唯一，去首尾空格、忽略 ASCII 大小写）。
    pub fn name_taken(&self, name: &str, except_id: Option<&str>) -> bool {
        let target = normalize_provider_name(name);
        !target.is_empty()
            && self.providers.iter().any(|provider| {
                Some(provider.id.as_str()) != except_id
                    && normalize_provider_name(&provider.name) == target
            })
    }

    /// 新建实例的内部 ID：预设 slug，重名时追加 `-2`、`-3`。
    pub fn next_provider_id(&self, kind: ProviderKind) -> String {
        let base = kind.slug();
        if self.provider(base).is_none() {
            return base.to_owned();
        }
        let mut index = 2;
        loop {
            let candidate = format!("{base}-{index}");
            if self.provider(&candidate).is_none() {
                return candidate;
            }
            index += 1;
        }
    }

    /// 保存实例时的名字：被别的实例占用才生成唯一名，自己沿用原名。
    pub fn resolve_provider_name(&self, name: &str, except_id: Option<&str>) -> String {
        if self.name_taken(name, except_id) {
            self.unique_provider_name(name)
        } else {
            name.to_owned()
        }
    }

    /// 新建实例的建议显示名：预设名，重名时追加「 2」「 3」。
    pub fn unique_provider_name(&self, base: &str) -> String {
        let base = base.trim();
        if !self.name_taken(base, None) {
            return base.to_owned();
        }
        let mut index = 2;
        loop {
            let candidate = format!("{base} {index}");
            if !self.name_taken(&candidate, None) {
                return candidate;
            }
            index += 1;
        }
    }

    /// 新增或覆盖一个实例（按 `id` 匹配）。
    pub fn upsert_provider(&mut self, profile: ProviderProfile) {
        match self
            .providers
            .iter_mut()
            .find(|provider| provider.id == profile.id)
        {
            Some(existing) => *existing = profile,
            None => self.providers.push(profile),
        }
        self.ensure_translation_model();
    }

    /// 删除实例；翻译的模型引用落在它身上时回退到其余实例的第一个模型。
    pub fn remove_provider(&mut self, id: &str) -> bool {
        let before = self.providers.len();
        self.providers.retain(|provider| provider.id != id);
        if self.providers.len() == before {
            return false;
        }
        if self
            .features
            .translation
            .model
            .as_ref()
            .is_some_and(|reference| reference.provider_id == id)
        {
            self.features.translation.model = None;
            self.ensure_translation_model();
        }
        if self
            .features
            .translation
            .legacy_scope_model
            .as_ref()
            .is_some_and(|reference| reference.provider_id == id)
        {
            self.features.translation.legacy_scope_model = None;
        }
        true
    }
}

/// 应用内更新的用户偏好（Q-062，ADR-0012）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateSettings {
    /// 启动时自动检查更新；debug 构建不自动查，设置页可手动检查。
    pub auto_check: bool,
    /// 用户选择「跳过此版本」的版本号（如 `"0.2.0"`）；该版本不再提示。
    pub skip_version: Option<String>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            auto_check: true,
            skip_version: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_with_deepseek() -> Config {
        let mut config = Config::default();
        config.providers.push(ProviderProfile {
            id: "deepseek".to_owned(),
            name: "DeepSeek".to_owned(),
            ..ProviderProfile::default()
        });
        config
    }

    #[test]
    fn saving_an_existing_provider_keeps_its_name() {
        let config = config_with_deepseek();
        assert_eq!(
            config.resolve_provider_name("DeepSeek", Some("deepseek")),
            "DeepSeek"
        );
    }

    #[test]
    fn a_name_taken_by_another_provider_gets_a_suffix() {
        let config = config_with_deepseek();
        assert_eq!(config.resolve_provider_name("DeepSeek", None), "DeepSeek 2");
    }
}
