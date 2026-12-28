//! 配置与状态文件：配置目录定位与 JSON 读写。
//!
//! 依赖边界（standards/01 §2）：零 UI、零网络。
//! 密钥存配置目录（用户主目录下），永不进入仓库——收尾的 `scripts/check-secrets` 会拦。

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

mod atomic;
mod cancel;
mod display;
mod gallery;
mod legacy;
mod lenient;
mod model;
mod paths;
mod preset;
mod proxy;
mod reading;
mod recent;

pub use atomic::write_atomic;
pub use cancel::CancelToken;
pub use display::{ContentFormat, DisplaySettings, FormatCategory, SectionDisplay};
pub use gallery::{
    GallerySettings, GallerySort, GallerySortField, GallerySortOrder, GalleryView, folder_key,
};
use legacy::LegacyConfig;
use model::ConfigV1;
pub use model::{
    Attachments, ModelParams, ModelProfile, ModelRef, Protocol, ProviderProfile, UpdateSettings,
};
pub use paths::{
    cache_dir, config_dir, data_dir, default_path, ensure_config_dir, workspaces_data_dir,
};
pub use preset::{ProviderKind, ProviderPreset};
pub use proxy::{ProxyAddressError, ProxyMode, ProxySettings, normalize_proxy_address};
pub use reading::{
    ColumnWidth, NARROW, READING_FONT_SIZE_DEFAULT, READING_FONT_SIZE_LARGE, READING_FONT_SIZE_MAX,
    READING_FONT_SIZE_MIN, READING_FONT_SIZE_SMALL, READING_FONT_SIZE_XLARGE,
    READING_LINE_HEIGHT_COMPACT, READING_LINE_HEIGHT_DEFAULT, READING_LINE_HEIGHT_LOOSE,
    READING_LINE_HEIGHT_MAX, READING_LINE_HEIGHT_MIN, READING_PARAGRAPH_SPACING_COMPACT,
    READING_PARAGRAPH_SPACING_DEFAULT, READING_PARAGRAPH_SPACING_LOOSE,
    READING_PARAGRAPH_SPACING_MAX, READING_PARAGRAPH_SPACING_MIN, STANDARD, WIDE,
    clamp_reading_font_size, clamp_reading_line_height, clamp_reading_paragraph_spacing,
};
pub use recent::{RECENT_LIMIT, RECENT_WORKSPACE_LIMIT, RecentDocument, RecentWorkspace};

/// 配置文件格式版本；读到其他版本即拒绝，避免按新格式误解旧文件。
///
/// v2（Q-038）：单 provider 扁平结构 → `providers` 列表 + `default_model` 引用；
/// v3（Q-038 对齐 Loom）：每个模型增加启用开关与参数（上下文 / 输出 / 推理 / 附件）；
/// v4（Q-039）：新增 `free_translation`（免费翻译源）；
/// v5（Q-039）：新增 `translation_engine`（免费源 / 大模型）；
/// v6（Q-039）：模型基座与功能配置分离——`providers` 是基座，`features.translation`
/// 保存翻译自己的引擎 / 免费源 / 模型引用 / 调用参数；
/// v7（Phase-6 W0）：新增阅读偏好 `reading_font_size` / `reading_line_height` 与正文宽度窄档。
/// v8（Phase-27）：默认布局默认改预览并新增 `edit`；标准字号 15、标准行距 1.4、段落间距 8；
/// 新增 `reading_paragraph_spacing` / `reading_font` / `reading_code_font`；旧默认值迁到新默认。
/// 读到旧版本时在 [`Config::load`] 里迁移，保存一律写当前版本。
pub const FORMAT_VERSION: u32 = 8;

/// 界面主题。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// 跟随系统亮/暗外观（cpui `Appearance::System`）。
    #[default]
    System,
    Light,
    Dark,
}

lenient_enum!(Theme {
    "system" => Theme::System,
    "light" => Theme::Light,
    "dark" => Theme::Dark,
});

/// 界面语言选项（只影响界面文案，不影响文档内容与译文目标语言）。
pub use aimio_i18n::LocaleChoice;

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

use lenient::{lenient_enum, lenient_u8};

/// 文档默认布局：打开文档时正文默认怎么摆。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DefaultLayout {
    /// 只编辑器。
    Source,
    /// 编辑器 + 右栏。
    Split,
    /// 只右栏（阅读预览，Phase-27 起为默认）。
    #[default]
    Preview,
    /// 预览页的所见即所得编辑态（Preview 未锁；Phase-27）。
    Edit,
}

lenient_enum!(DefaultLayout {
    "source" => DefaultLayout::Source,
    "split" => DefaultLayout::Split,
    "preview" => DefaultLayout::Preview,
    "edit" => DefaultLayout::Edit,
});

/// 译文默认呈现方式：译文视图里原文与译文怎么摆。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DefaultTranslation {
    /// 译文替换原文（只显示译文）。
    #[default]
    Replace,
    /// 原文 + 译文逐段对照。
    SideBySide,
}

lenient_enum!(DefaultTranslation {
    "replace" => DefaultTranslation::Replace,
    "side_by_side" => DefaultTranslation::SideBySide,
});

/// 单栏正文列宽（Q-019）：只作用于预览 / 仅译文 / 仅原文这三处单栏视图。
///
/// 档位与像素照参考项目 ArcMD `columnWidth`（`Narrow` / `Standard` / `Wide` / `Full`，
/// 680 / 820 / 1040 / 铺满），像素值本身在界面层（`aimio-app::body_width`）——本 crate 是零 UI 的，只存枚举。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BodyWidth {
    /// 窄档列宽（680，Phase-6 W0）。
    Narrow,
    /// 标准列宽（820）。
    #[default]
    Standard,
    /// 较宽列宽（1040）。
    Wide,
    /// 铺满可用宽度。
    Full,
}

lenient_enum!(BodyWidth {
    "narrow" => BodyWidth::Narrow,
    "standard" => BodyWidth::Standard,
    "wide" => BodyWidth::Wide,
    "full" => BodyWidth::Full,
});

/// 启动时打开什么（对应侧栏顶级分组，后续加分组时同样扩展）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Startup {
    /// 侧栏分组：主页（默认）；树保持折叠。
    #[default]
    Home,
    /// 侧栏分组：资料库概览；树保持折叠。
    Library,
}

lenient_enum!(Startup {
    "home" => Startup::Home,
    "library" => Startup::Library,
    // 旧版「上次的文档 / 上次的文件夹 / 空窗口」统一迁到默认主页。
    "last_document" | "last_workspace" | "empty" => Startup::Home,
});

/// 当前生效的翻译引擎。具体免费源 / 模型的选择另存，切换引擎不丢。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TranslationEngine {
    /// 内置免费源（开箱即用）。
    #[default]
    Free,
    /// 用户配置的大模型。
    Model,
}

lenient_enum!(TranslationEngine {
    "free" => TranslationEngine::Free,
    "model" => TranslationEngine::Model,
});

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

/// 大纲面板靠哪一侧（Q-044）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OutlineSide {
    #[default]
    Left,
    Right,
}

lenient_enum!(OutlineSide {
    "left" => OutlineSide::Left,
    "right" => OutlineSide::Right,
});

/// 应用配置。字段全部带默认值，配置文件缺字段时按默认值补齐。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub theme: Theme,
    pub language: LocaleChoice,
    /// 模型商基座：已保存的模型商实例与模型（Q-038）。
    pub providers: Vec<ProviderProfile>,
    /// 各功能自己的模型引用与调用参数（Q-039）；不写回模型基座。
    pub features: Features,
    /// 已添加的工作区文件夹（Q-012）。
    pub workspaces: Vec<String>,
    /// 最近打开的文档，最新在前（Q-012；「启动时打开」与「最近访问」共用）。
    pub recent: Vec<RecentDocument>,
    /// 最近使用的工作区，最新在前（Phase-17；缺字段按空列表补齐）。
    pub recent_workspaces: Vec<RecentWorkspace>,
    /// 启动时打开什么（Q-012）。
    pub startup: Startup,
    /// 侧栏是否启用毛玻璃（Q-016；Q-017 返工改为窗口层真模糊）。
    ///
    /// 窗口背景走 `WindowBackgroundAppearance::Blurred`（Windows DWM Acrylic，同 quiet-md 源码
    /// `gpui_windows/src/window.rs::apply_background_appearance`）：系统模糊窗口背后的内容，
    /// 主区铺不透明底色，只有侧栏用半透明底色叠上去透出模糊。关闭时窗口回到 `Opaque`。
    pub rail_glass: bool,
    /// 侧栏底色不透明度，百分比，范围 `RAIL_OPACITY_MIN..=RAIL_OPACITY_MAX`（Q-016）。
    #[serde(deserialize_with = "lenient_u8")]
    pub rail_opacity: u8,
    /// 打开文档时的默认布局（Q-016）。
    pub default_layout: DefaultLayout,
    /// 译文视图的默认呈现方式（Q-016）。
    pub default_translation: DefaultTranslation,
    /// 单栏正文列宽（Q-019）。分栏与逐段对照不套这个上限。
    pub body_width: BodyWidth,
    /// 阅读区正文字号（Phase-6 W0；Phase-27 标准 15，12–28，默认 15）。
    #[serde(deserialize_with = "lenient_u8")]
    pub reading_font_size: u8,
    /// 阅读区正文行高比（Phase-6 W0；Phase-27 标准 1.4，1.2–2.2，默认 1.4）。
    pub reading_line_height: f32,
    /// 段落（块）间距基准值（Phase-27，0–24，默认 8 = 现状；实际 = 值 × 字号缩放 z）。
    pub reading_paragraph_spacing: f32,
    /// 文档字体名（Phase-27，None = 跟随主题）；`reading_code_font` 同。
    pub reading_font: Option<String>,
    /// 代码字体（行内代码与代码块；None = 跟随主题默认等宽）。
    pub reading_code_font: Option<String>,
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
    /// 编辑页显示 Markdown 源码标记（如 `#`、`**`、`[text](url)`）：默认关；
    /// 仅影响编辑视图外观，不改变文档内容（Phase-12 M4c）。
    pub show_markup: bool,
    /// 编辑页输入辅助（Phase-20 M1）：行内定界符自动转换、自动配对括号/引号、智能标点；
    /// 默认开，仅影响键入行为，不改变已有文档。
    pub input_assist: bool,
    /// 减少动效（Phase-2）：开启后界面动画与过渡直接到终态（含侧栏/目录、宫格弹簧、转场）。
    pub reduce_motion: bool,
    pub gallery: GallerySettings,
    /// 按功能类的显示筛选设置（Q-156；缺字段按默认补齐，不升格式版本）。
    pub display: DisplaySettings,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            theme: Theme::default(),
            language: LocaleChoice::default(),
            providers: Vec::new(),
            features: Features::default(),
            workspaces: Vec::new(),
            recent: Vec::new(),
            recent_workspaces: Vec::new(),
            startup: Startup::default(),
            rail_glass: true,
            rail_opacity: RAIL_OPACITY_DEFAULT,
            default_layout: DefaultLayout::default(),
            default_translation: DefaultTranslation::default(),
            body_width: BodyWidth::default(),
            reading_font_size: READING_FONT_SIZE_DEFAULT,
            reading_line_height: READING_LINE_HEIGHT_DEFAULT,
            reading_paragraph_spacing: READING_PARAGRAPH_SPACING_DEFAULT,
            reading_font: None,
            reading_code_font: None,
            sidebar_width: SIDEBAR_WIDTH_DEFAULT,
            outline_side: OutlineSide::default(),
            shortcuts: BTreeMap::new(),
            opened_file_hides_sidebar: true,
            scroll_sync: None,
            updates: UpdateSettings::default(),
            proxy: ProxySettings::default(),
            show_status_bar: false,
            show_markup: false,
            input_assist: true,
            reduce_motion: false,
            display: DisplaySettings::default(),
            gallery: GallerySettings::default(),
        }
    }
}

/// 配置读写失败原因。
#[derive(Debug)]
pub enum ConfigError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Version {
        found: u32,
        expected: u32,
    },
    /// version 字段存在但不是数字（手改写坏 / 文件损坏）。
    VersionNotANumber,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Io(error) => write!(f, "读写配置文件失败：{error}"),
            ConfigError::Json(error) => write!(f, "配置文件格式错误：{error}"),
            ConfigError::Version { found, expected } => {
                write!(f, "配置文件版本不符：读到 {found}，期望 {expected}")
            }
            ConfigError::VersionNotANumber => {
                write!(f, "配置文件版本号不是数字，期望 {FORMAT_VERSION}")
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
            // 其余字段迁移期恒等默认值；用结构更新语法免三处手写同步（审计 18·20）。
            ..Self::default()
        }
    }

    /// 读取配置；文件不存在（首次运行）视为默认配置。
    ///
    /// v1–v6 在这里迁移成 v7；其他版本拒绝。
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        Self::load_inner(path, true)
    }

    /// 只读校验（Q-206 `settings` CLI 等）：同 [`Config::load`] 的版本迁移与归一规则，
    /// 但绝不把迁移结果写回原文件。
    pub fn load_read_only(path: &Path) -> Result<Self, ConfigError> {
        Self::load_inner(path, false)
    }

    fn load_inner(path: &Path, persist_migration: bool) -> Result<Self, ConfigError> {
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
                let found = found.as_u64().ok_or(ConfigError::VersionNotANumber)?;
                // 超出 u32 的版本号必然不匹配当前版本，钳到最大值走拒绝分支。
                u32::try_from(found).unwrap_or(u32::MAX)
            }
        };
        let mut config = match version {
            1 => Config::from_v1(serde_json::from_value::<ConfigV1>(value)?),
            // v2–v5：旧结构读取后搬进功能配置；引擎 / 模型归属在 `from_legacy` 里判断。
            2..=5 => Config::from_legacy(serde_json::from_value::<LegacyConfig>(value)?),
            // v6、v7 与 v8 结构兼容（新字段走 `#[serde(default)]`）；旧默认值在下方迁移。
            6 | 7 | FORMAT_VERSION => serde_json::from_value::<Config>(value)?,
            found => {
                return Err(ConfigError::Version {
                    found,
                    expected: FORMAT_VERSION,
                });
            }
        };
        config.sidebar_width = clamp_sidebar_width(config.sidebar_width);
        // rail_opacity 只在 v1–v5 迁移路径 clamp 过,直接反序列化也要在入口收敛
        // (发现 18d);与 sidebar_width 同款。
        config.rail_opacity = config
            .rail_opacity
            .clamp(RAIL_OPACITY_MIN, RAIL_OPACITY_MAX);
        if version < 8 {
            // Phase-27：移除旧默认值——旧默认布局/字号/行距迁到新默认，其它自定义值保留。
            if config.default_layout == DefaultLayout::Split {
                config.default_layout = DefaultLayout::Preview;
            }
            if config.reading_font_size == 16 {
                config.reading_font_size = 15;
            }
            if (config.reading_line_height - 1.625).abs() < 1e-4 {
                config.reading_line_height = 1.4;
            }
        }
        config.reading_font_size = clamp_reading_font_size(config.reading_font_size);
        config.reading_line_height = clamp_reading_line_height(config.reading_line_height);
        config.reading_paragraph_spacing =
            clamp_reading_paragraph_spacing(config.reading_paragraph_spacing);
        // 旧配置下划线动作键归一为连字符（Q-205-A；升级不丢用户录制）。
        config.normalize_shortcut_ids();
        // 手改配置 / 停用模型后，翻译的模型引用可能失效：读入时回退到第一个启用模型。
        config.ensure_translation_model();
        if version < FORMAT_VERSION {
            config.version = FORMAT_VERSION;
            if persist_migration {
                // 迁移后立即落盘为当前版本：下次启动不必再走一遍。写失败不阻塞本次会话。
                let _ = config.save(path);
            }
        }
        Ok(config)
    }

    /// 写入配置；父目录不存在时创建。写出的版本号恒为当前格式版本。
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut current = Self {
            version: FORMAT_VERSION,
            ..self.clone()
        };
        // 写盘只写连字符动作键；旧下划线键在保存克隆上归一，内存配置保持不变（Q-205-A）。
        current.normalize_shortcut_ids();
        write_atomic(path, serde_json::to_string_pretty(&current)?.as_bytes())?;
        Ok(())
    }

    /// 旧配置兼容（Q-205-A）：动作 id 下划线 → 连字符；新旧键并存时新键优先，其余项保留。
    pub fn normalize_shortcut_ids(&mut self) {
        let legacy: Vec<(String, String)> = self
            .shortcuts
            .iter()
            .filter(|(id, _)| id.contains('_'))
            .map(|(id, stroke)| (id.clone(), stroke.clone()))
            .collect();
        for (old, stroke) in legacy {
            let new = aimio_actions::canonical_id(&old);
            self.shortcuts.remove(&old);
            self.shortcuts.entry(new).or_insert(stroke);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_clamps_an_out_of_range_rail_opacity() {
        // 发现 18d:v6 直接反序列化路径也要收敛,否则手改越界值原样落盘滞留。
        let dir = std::env::temp_dir().join(format!("aimio-config-rail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("config.json");

        std::fs::write(&path, r#"{"version":6,"rail_opacity":250}"#).expect("seed config");
        let config = Config::load(&path).expect("load");
        assert_eq!(config.rail_opacity, RAIL_OPACITY_MAX);

        std::fs::write(&path, r#"{"version":6,"rail_opacity":3}"#).expect("seed config");
        let config = Config::load(&path).expect("load");
        assert_eq!(config.rail_opacity, RAIL_OPACITY_MIN);

        std::fs::remove_dir_all(&dir).ok();
    }
}
