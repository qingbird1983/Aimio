//! 配置与状态文件：配置目录定位与 JSON 读写。
//!
//! 依赖边界（standards/01 §2）：零 UI、零网络。
//! 密钥存配置目录（用户主目录下），永不进入仓库——收尾的 `scripts/check-secrets` 会拦。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

mod atomic;
mod model;
mod proxy;

pub use atomic::write_atomic;
use model::ConfigV1;
pub use model::{
    Attachments, ModelParams, ModelProfile, ModelRef, Protocol, ProviderProfile, UpdateSettings,
};
pub use proxy::{ProxyAddressError, ProxyMode, ProxySettings, normalize_proxy_address};

/// 配置文件格式版本；读到其他版本即拒绝，避免按新格式误解旧文件。
///
/// v2（Q-038）：单 provider 扁平结构 → `providers` 列表 + `default_model` 引用；
/// v3（Q-038 对齐 Loom）：每个模型增加启用开关与参数（上下文 / 输出 / 推理 / 附件）；
/// v4（Q-039）：新增 `free_translation`（免费翻译源）；
/// v5（Q-039）：新增 `translation_engine`（免费源 / 大模型）；
/// v6（Q-039）：模型基座与功能配置分离——`providers` 是基座，`features.translation`
/// 保存翻译自己的引擎 / 免费源 / 模型引用 / 调用参数。
/// 读到旧版本时在 [`Config::load`] 里迁移，保存一律写当前版本。
pub const FORMAT_VERSION: u32 = 6;

/// 配置目录名（Windows 用 `Aimio-MD`，其余平台用小写 `aimio-md`）。
/// 与原 Aimio 的 `Aimio` 目录隔离：两个应用可并存，配置互不覆盖。
const APP_DIR: &str = "Aimio-MD";

/// 配置文件名。
const FILE_NAME: &str = "config.json";

/// 界面主题。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

/// 界面语言（只影响界面文案，不影响文档内容与译文目标语言）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en-US")]
    EnUs,
}

/// 内置模型商预设。`Custom` 表示用户自己填地址与模型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    #[default]
    DeepSeek,
    OpenCodeGo,
    ZhipuGlm,
    Custom,
}

/// 模型商的默认连接参数。
pub struct ProviderPreset {
    pub base_url: &'static str,
    pub model: &'static str,
}

impl ProviderKind {
    /// 全部预设（设置页下拉顺序）。
    pub const ALL: [Self; 4] = [
        Self::DeepSeek,
        Self::OpenCodeGo,
        Self::ZhipuGlm,
        Self::Custom,
    ];

    /// 选中模型商时填入的默认 base_url / 模型；`Custom` 不覆盖用户输入。
    pub fn preset(self) -> ProviderPreset {
        match self {
            // DeepSeek：根域名，不带 /v1（官方 OpenAI 兼容接口）。
            Self::DeepSeek => ProviderPreset {
                base_url: "https://api.deepseek.com",
                model: "deepseek-flash",
            },
            // OpenCode Go：OpenAI 兼容网关（官方文档 console/go 与 docker-agent 均为 zen/go/v1）。
            Self::OpenCodeGo => ProviderPreset {
                base_url: "https://opencode.ai/zen/go/v1",
                model: "deepseek-v4-pro",
            },
            // 智谱 GLM：OpenAI 兼容入口；GLM-5.2 是仍支持 thinking.type = disabled 的最新模型
            // （GLM-5.3 起传 disabled 会报错）。
            Self::ZhipuGlm => ProviderPreset {
                base_url: "https://open.bigmodel.cn/api/paas/v4",
                model: "glm-5.2",
            },
            Self::Custom => ProviderPreset {
                base_url: "",
                model: "",
            },
        }
    }
}

/// 最近打开的文档条数上限。
pub const RECENT_LIMIT: usize = 50;

/// 侧栏宽度（Q-022）：默认、下限、上限（像素）。
///
/// 上限 800 与下限 240 照 Quiet 基准；再宽就挤正文，再窄侧栏里的深层文件名只剩省略号。
pub const SIDEBAR_WIDTH_DEFAULT: u32 = 280;
pub const SIDEBAR_WIDTH_MIN: u32 = 240;
pub const SIDEBAR_WIDTH_MAX: u32 = 800;

/// 主区保底宽度：侧栏拖到再宽也不能把正文挤得比这个更窄。
pub const BODY_WIDTH_MIN: u32 = 540;

/// 侧栏不透明度下限（百分比）：再低侧栏文字就压不住底下的内容。
pub const RAIL_OPACITY_MIN: u8 = 40;
/// 侧栏不透明度上限（百分比）。
pub const RAIL_OPACITY_MAX: u8 = 100;
/// 侧栏不透明度默认值（百分比）。
pub const RAIL_OPACITY_DEFAULT: u8 = 72;

/// 文档默认布局：打开文档时正文默认怎么摆。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DefaultLayout {
    /// 只编辑器。
    Source,
    /// 编辑器 + 右栏。
    #[default]
    Split,
    /// 只右栏。
    Preview,
}

/// 译文默认呈现方式：译文视图里原文与译文怎么摆。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DefaultTranslation {
    /// 译文替换原文（只显示译文）。
    #[default]
    Replace,
    /// 原文 + 译文逐段对照。
    SideBySide,
}

/// 单栏正文列宽（Q-019）：只作用于预览 / 仅译文 / 仅原文这三处单栏视图。
///
/// 档位与像素照参考项目 quiet-md `PageWidth`（`Standard` / `Wide` / `Full`，820 / 1020 / 铺满），
/// 像素值本身在界面层（`aimio-app::body_width`）——本 crate 是零 UI 的，只存枚举。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BodyWidth {
    /// 标准列宽（820）。
    #[default]
    Standard,
    /// 较宽列宽（1020）。
    Wide,
    /// 铺满可用宽度。
    Full,
}

/// 启动时打开什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Startup {
    /// 上次打开的文档；没有记录时停在空态。
    #[default]
    LastDocument,
    /// 只展开上次添加的文件夹，不打开文档。
    LastWorkspace,
    /// 空态窗口。
    Empty,
}

/// 当前生效的翻译引擎。具体免费源 / 模型的选择另存，切换引擎不丢。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TranslationEngine {
    /// 内置免费源（开箱即用）。
    #[default]
    Free,
    /// 用户配置的大模型。
    Model,
}

/// 翻译功能：引擎 + 免费源 + 模型调用设置。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TranslationSettings {
    pub engine: TranslationEngine,
    /// 记住的免费源 id；为空时运行时回退第一个内置源。
    pub free_source: Option<String>,
    /// 翻译使用的模型；与免费源选择互不覆盖。
    pub model: Option<ModelRef>,
    /// 翻译是否关闭思考；`None` = 用模型默认。
    pub disable_reasoning: Option<bool>,
    /// 并发翻译段数；`None` = 默认 3（见 [`Config::translation_concurrency`]），`1` 即串行。
    pub concurrency: Option<u32>,
    /// v1 迁移出来的模型：只有它额外读旧缓存作用域（`{model}/prompt-v{N}`）。
    pub legacy_scope_model: Option<ModelRef>,
}

/// 各功能的配置。模型基座在 [`Config::providers`]；功能只引用它并决定调用方式。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Features {
    pub translation: TranslationSettings,
}

/// 最近打开的文档。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentDocument {
    /// 文档路径。
    pub path: String,
    /// 打开时刻（Unix 秒）。
    pub opened_at: u64,
}

/// 大纲面板靠哪一侧（Q-044）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutlineSide {
    #[default]
    Left,
    Right,
}

/// 应用配置。字段全部带默认值，配置文件缺字段时按默认值补齐。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub theme: Theme,
    pub language: Language,
    /// 模型商基座：已保存的模型商实例与模型（Q-038）。
    pub providers: Vec<ProviderProfile>,
    /// 各功能自己的模型引用与调用参数（Q-039）；不写回模型基座。
    pub features: Features,
    /// 已添加的工作区文件夹（Q-012）。
    pub workspaces: Vec<String>,
    /// 最近打开的文档，最新在前（Q-012；「启动时打开」与「最近访问」共用）。
    pub recent: Vec<RecentDocument>,
    /// 启动时打开什么（Q-012）。
    pub startup: Startup,
    /// 侧栏是否启用毛玻璃（Q-016；Q-017 返工改为窗口层真模糊）。
    ///
    /// 窗口背景走 `WindowBackgroundAppearance::Blurred`（Windows DWM Acrylic，同 quiet-md 源码
    /// `gpui_windows/src/window.rs::apply_background_appearance`）：系统模糊窗口背后的内容，
    /// 主区铺不透明底色，只有侧栏用半透明底色叠上去透出模糊。关闭时窗口回到 `Opaque`。
    pub rail_glass: bool,
    /// 侧栏底色不透明度，百分比，范围 `RAIL_OPACITY_MIN..=RAIL_OPACITY_MAX`（Q-016）。
    pub rail_opacity: u8,
    /// 打开文档时的默认布局（Q-016）。
    pub default_layout: DefaultLayout,
    /// 译文视图的默认呈现方式（Q-016）。
    pub default_translation: DefaultTranslation,
    /// 单栏正文列宽（Q-019）。分栏与逐段对照不套这个上限。
    pub body_width: BodyWidth,
    /// 侧栏宽度（像素，Q-022）：拖拽右边缘调整，范围 `SIDEBAR_WIDTH_MIN..=SIDEBAR_WIDTH_MAX`，
    /// 且始终为正文留出 `BODY_WIDTH_MIN`。读到范围外的值按范围收进来。
    pub sidebar_width: u32,
    /// 大纲面板靠左 / 靠右（Q-044）。
    pub outline_side: OutlineSide,
    /// 自定义快捷键：动作 id → keystroke（如 `"ctrl-s"`）；缺省用 `aimio-app` 的默认表（Q-053）。
    pub shortcuts: BTreeMap<String, String>,
    /// 单独打开文档（命令行 / 文件关联双击）时收起侧栏；侧栏工作区只记录用户主动添加的目录。
    pub opened_file_hides_sidebar: bool,
    /// 分屏时编辑 ↔ 预览/译文 双向滚动跟随（Q-069；缺字段按默认值补齐，不升格式版本）。
    pub scroll_sync: Option<bool>,
    /// 应用内更新偏好（Q-062；缺字段按默认值补齐，不升格式版本）。
    pub updates: UpdateSettings,
    /// 全局网络代理设置（Q-064；缺字段按默认值补齐，不升格式版本）。
    pub proxy: ProxySettings,
    /// 阅读区底部状态栏的**内容**（字数 / 行数）：默认关；状态栏条本身常驻、无底色。
    pub show_status_bar: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            theme: Theme::default(),
            language: Language::default(),
            providers: Vec::new(),
            features: Features::default(),
            workspaces: Vec::new(),
            recent: Vec::new(),
            startup: Startup::default(),
            rail_glass: true,
            rail_opacity: RAIL_OPACITY_DEFAULT,
            default_layout: DefaultLayout::default(),
            default_translation: DefaultTranslation::default(),
            body_width: BodyWidth::default(),
            sidebar_width: SIDEBAR_WIDTH_DEFAULT,
            outline_side: OutlineSide::default(),
            shortcuts: BTreeMap::new(),
            opened_file_hides_sidebar: true,
            scroll_sync: None,
            updates: UpdateSettings::default(),
            proxy: ProxySettings::default(),
            show_status_bar: false,
        }
    }
}

/// v2–v5 配置结构（迁移读取用）：字段是旧版本的超集，缺字段按 v6 的默认值补齐。
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct LegacyConfig {
    version: u32,
    theme: Theme,
    language: Language,
    providers: Vec<ProviderProfile>,
    /// v5 才有；v2–v4 缺失时按下面的规则推断。
    translation_engine: Option<TranslationEngine>,
    /// v2–v5 的“默认模型”，实际只服务翻译。
    default_model: Option<ModelRef>,
    /// v4–v5 的免费源选择。
    free_translation: Option<String>,
    /// v1 迁移出来的旧缓存回退模型。
    legacy_scope_model: Option<ModelRef>,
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

impl Default for LegacyConfig {
    fn default() -> Self {
        Self {
            version: 0,
            theme: Theme::default(),
            language: Language::default(),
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

/// 配置读写失败原因。
#[derive(Debug)]
pub enum ConfigError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Version { found: u32, expected: u32 },
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Io(error) => write!(f, "读写配置文件失败：{error}"),
            ConfigError::Json(error) => write!(f, "配置文件格式错误：{error}"),
            ConfigError::Version { found, expected } => {
                write!(f, "配置文件版本不符：读到 {found}，期望 {expected}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<std::io::Error> for ConfigError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for ConfigError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// 侧栏宽度的静态范围：手改配置写歪了也不至于把界面挤坏。
pub fn clamp_sidebar_width(width: u32) -> u32 {
    width.clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX)
}

impl Config {
    /// v2–v5 → v6：把全局的 `default_model` / `translation_engine` / `free_translation`
    /// 搬进 `features.translation`；模型基座本身不动。
    fn from_legacy(legacy: LegacyConfig) -> Self {
        let engine = legacy.translation_engine.unwrap_or_else(|| {
            if legacy.free_translation.is_some() {
                TranslationEngine::Free
            } else if legacy.default_model.is_some() {
                TranslationEngine::Model
            } else {
                TranslationEngine::Free
            }
        });
        // 旧的模型级“关闭思考”只迁移一次，变成翻译功能的初始值；模型参数保留作默认。
        let disable_reasoning = legacy.default_model.as_ref().and_then(|reference| {
            legacy
                .providers
                .iter()
                .find(|provider| provider.id == reference.provider_id)
                .and_then(|provider| provider.model(&reference.model_id))
                .and_then(|model| model.params.disable_reasoning)
        });
        Self {
            version: FORMAT_VERSION,
            theme: legacy.theme,
            language: legacy.language,
            providers: legacy.providers,
            features: Features {
                translation: TranslationSettings {
                    engine,
                    free_source: legacy.free_translation,
                    model: legacy.default_model,
                    disable_reasoning,
                    concurrency: None,
                    legacy_scope_model: legacy.legacy_scope_model,
                },
            },
            workspaces: legacy.workspaces,
            recent: legacy.recent,
            startup: legacy.startup,
            rail_glass: legacy.rail_glass,
            rail_opacity: legacy
                .rail_opacity
                .clamp(RAIL_OPACITY_MIN, RAIL_OPACITY_MAX),
            default_layout: legacy.default_layout,
            default_translation: legacy.default_translation,
            body_width: legacy.body_width,
            sidebar_width: clamp_sidebar_width(legacy.sidebar_width),
            outline_side: OutlineSide::default(),
            shortcuts: BTreeMap::new(),
            opened_file_hides_sidebar: true,
            scroll_sync: None,
            updates: UpdateSettings::default(),
            proxy: ProxySettings::default(),
            show_status_bar: false,
        }
    }

    /// 读取配置；文件不存在（首次运行）视为默认配置。
    ///
    /// v1–v5 在这里迁移成 v6；其他版本拒绝。
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(ConfigError::Io(error)),
        };
        let value: serde_json::Value = serde_json::from_str(&text)?;
        // 缺 version 的老文件按 v1 处理（v1 之前写出的文件都带 version，这里只是兜底）；
        // version 存在但不是数字（手改写坏 / 文件损坏）必须拒绝——静默按 v1 迁移会丢掉
        // v1 结构之外的全部字段并立即覆盖写盘。返回 Err 让调用方走 `.json.bad` 备份路径。
        let version = match value.get("version") {
            None => 1,
            Some(found) => {
                let found = found.as_u64().ok_or(ConfigError::Version {
                    found: 0,
                    expected: FORMAT_VERSION,
                })?;
                // 超出 u32 的版本号必然不匹配当前版本，钳到最大值走拒绝分支。
                u32::try_from(found).unwrap_or(u32::MAX)
            }
        };
        let mut config = match version {
            1 => Config::from_v1(serde_json::from_value::<ConfigV1>(value)?),
            // v2–v5：旧结构读取后搬进功能配置；引擎 / 模型归属在 `from_legacy` 里判断。
            2..=5 => Config::from_legacy(serde_json::from_value::<LegacyConfig>(value)?),
            FORMAT_VERSION => serde_json::from_value::<Config>(value)?,
            found => {
                return Err(ConfigError::Version {
                    found,
                    expected: FORMAT_VERSION,
                });
            }
        };
        config.sidebar_width = clamp_sidebar_width(config.sidebar_width);
        // 手改配置 / 停用模型后，翻译的模型引用可能失效：读入时回退到第一个启用模型。
        config.ensure_translation_model();
        if version < FORMAT_VERSION {
            // 迁移后立即落盘为当前版本：下次启动不必再走一遍。写失败不阻塞本次会话。
            config.version = FORMAT_VERSION;
            let _ = config.save(path);
        }
        Ok(config)
    }

    /// 写入配置；父目录不存在时创建。写出的版本号恒为当前格式版本。
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let current = Self {
            version: FORMAT_VERSION,
            ..self.clone()
        };
        write_atomic(path, serde_json::to_string_pretty(&current)?.as_bytes())?;
        Ok(())
    }

    /// 记一次打开：同路径去重、移到最前、超出上限截断。
    pub fn remember_document(&mut self, path: &str, opened_at: u64) {
        self.recent.retain(|item| item.path != path);
        self.recent.insert(
            0,
            RecentDocument {
                path: path.to_owned(),
                opened_at,
            },
        );
        self.recent.truncate(RECENT_LIMIT);
    }

    /// 添加工作区文件夹；已存在时返回 `false`。
    pub fn add_workspace(&mut self, path: &str) -> bool {
        if self.workspaces.iter().any(|item| item == path) {
            return false;
        }
        self.workspaces.push(path.to_owned());
        true
    }

    /// 移除工作区文件夹；不存在时返回 `false`。
    pub fn remove_workspace(&mut self, path: &str) -> bool {
        let before = self.workspaces.len();
        self.workspaces.retain(|item| item != path);
        self.workspaces.len() != before
    }

    /// 最近打开的文档。
    pub fn last_document(&self) -> Option<&RecentDocument> {
        self.recent.first()
    }

    /// 侧栏底色的 alpha（`0.40..=1.0`）；关掉毛玻璃时恒为 1。
    pub fn rail_alpha(&self) -> f32 {
        if !self.rail_glass {
            return 1.;
        }
        f32::from(self.rail_opacity.clamp(RAIL_OPACITY_MIN, RAIL_OPACITY_MAX)) / 100.
    }

    /// 设置侧栏不透明度（越界值收敛到范围内）。
    pub fn set_rail_opacity(&mut self, value: u8) {
        self.rail_opacity = value.clamp(RAIL_OPACITY_MIN, RAIL_OPACITY_MAX);
    }
}

/// 配置目录解析核心（纯函数，便于单测两条分支的对照行为；不读环境变量）。
///
/// Windows：`<appdata>\Aimio-MD`；其余平台：`<xdg>/aimio-md`（缺失或**空值**时退
/// `<home>/.config/aimio-md`）。两条分支对空值的行为一致：视同缺失，绝不产生相对路径。
fn config_dir_from(
    windows: bool,
    appdata: Option<std::ffi::OsString>,
    xdg_config_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    if windows {
        appdata
            .filter(|value| !value.is_empty())
            .map(|base| PathBuf::from(base).join(APP_DIR))
    } else if let Some(base) = xdg_config_home.filter(|value| !value.is_empty()) {
        Some(PathBuf::from(base).join("aimio-md"))
    } else {
        home.map(|home| PathBuf::from(home).join(".config").join("aimio-md"))
    }
}

/// 配置目录：Windows 为 `%APPDATA%\Aimio-MD`，其余平台为 `$XDG_CONFIG_HOME/aimio-md`
/// 或 `~/.config/aimio-md`。环境变量缺失或为**空值**时返回 `None`（调用方退回内置默认值），
/// 空值不产生相对路径（发现 18a）。
pub fn config_dir() -> Option<PathBuf> {
    config_dir_from(
        cfg!(windows),
        std::env::var_os("APPDATA"),
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

/// 默认配置文件路径。
pub fn default_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(FILE_NAME))
}

/// 译文缓存目录（配置目录下的 `cache/`）；配置目录不可用时返回 `None`。
pub fn cache_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("cache"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_dir_branches_agree_on_empty_and_missing_env() {
        // 发现 18a：两条分支对「环境变量为空」的行为必须一致——视同缺失，绝不产生相对路径。
        let appdata = std::ffi::OsString::from(r"C:\Users\u\AppData\Roaming");
        let home = std::ffi::OsString::from(r"/home/u");

        // Windows 分支：缺失 / 空值 → None；有值 → 基址 + Aimio-MD。
        assert_eq!(config_dir_from(true, None, None, None), None);
        assert_eq!(
            config_dir_from(true, Some(std::ffi::OsString::new()), None, None),
            None
        );
        assert_eq!(
            config_dir_from(true, Some(appdata.clone()), None, None),
            Some(PathBuf::from(&appdata).join(APP_DIR))
        );

        // XDG 分支：缺失 / 空值 → 退 HOME；HOME 也没有才 None（行为对照基准）。
        assert_eq!(
            config_dir_from(
                false,
                None,
                Some(std::ffi::OsString::new()),
                Some(home.clone())
            ),
            Some(PathBuf::from(&home).join(".config").join("aimio-md"))
        );
        assert_eq!(
            config_dir_from(false, None, None, Some(home)),
            Some(PathBuf::from("/home/u/.config/aimio-md"))
        );
        assert_eq!(config_dir_from(false, None, None, None), None);
    }
}
