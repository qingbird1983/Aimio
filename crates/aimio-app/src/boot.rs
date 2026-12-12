//! 启动与配置：命令行参数、配置读取、provider 构建。
//!
//! 窗口与渲染在 `app.rs`；文档载入与切换在 `document.rs`；侧栏在 `sidebar.rs`；
//! 翻译控制在 `translate.rs`。

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use std::borrow::Cow;

use aimio_config::{Config, Language as UiLanguage, Theme, TranslationEngine};
use aimio_i18n::Locale;
use aimio_translate::{EchoProvider, FreeSource, OpenAiCompatible, TranslationProvider};
use gpui_kit::AppContext as _;
use gpui_kit::assets::AllAssets;
use gpui_kit::component::{Theme as KitTheme, ThemeMode};
use gpui_kit::gpui::{
    Anchor, AssetSource, Bounds, KeyBinding, Result as AssetResult, SharedString, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, px, size,
};

use crate::app::App;
use crate::menu::DismissMenu;
use crate::settings_view::kit_locale;

/// 主窗口初始尺寸。
const WINDOW_WIDTH: f32 = 1400.;
const WINDOW_HEIGHT: f32 = 900.;
/// 窗口最小尺寸：与 quiet-md 一致（480×480）。
pub(crate) const WINDOW_MIN_WIDTH: f32 = 480.;
const WINDOW_MIN_HEIGHT: f32 = 480.;

/// Markdown 文件图标：lucide 目录里没有 M↓ 专用图标，随应用内嵌。
const MARKDOWN_ICON: &str = "icons/markdown.svg";

/// 模型商彩色标志（Simple Icons，CC0；来源见 `assets/provider-logos/LICENSE.md`）。
const PROVIDER_LOGOS: &[(&str, &[u8])] = &[
    (
        "provider-logos/alibabacloud.svg",
        include_bytes!("../assets/provider-logos/alibabacloud.svg"),
    ),
    (
        "provider-logos/anthropic.svg",
        include_bytes!("../assets/provider-logos/anthropic.svg"),
    ),
    (
        "provider-logos/baidu.svg",
        include_bytes!("../assets/provider-logos/baidu.svg"),
    ),
    (
        "provider-logos/bytedance.svg",
        include_bytes!("../assets/provider-logos/bytedance.svg"),
    ),
    (
        "provider-logos/cloudflare.svg",
        include_bytes!("../assets/provider-logos/cloudflare.svg"),
    ),
    (
        "provider-logos/deepseek.svg",
        include_bytes!("../assets/provider-logos/deepseek.svg"),
    ),
    (
        "provider-logos/googlegemini.svg",
        include_bytes!("../assets/provider-logos/googlegemini.svg"),
    ),
    (
        "provider-logos/google.svg",
        include_bytes!("../assets/provider-logos/google.svg"),
    ),
    (
        "provider-logos/meta.svg",
        include_bytes!("../assets/provider-logos/meta.svg"),
    ),
    (
        "provider-logos/microsoft.svg",
        include_bytes!("../assets/provider-logos/microsoft.svg"),
    ),
    (
        "provider-logos/minimax.svg",
        include_bytes!("../assets/provider-logos/minimax.svg"),
    ),
    (
        "provider-logos/mistralai.svg",
        include_bytes!("../assets/provider-logos/mistralai.svg"),
    ),
    (
        "provider-logos/modelscope.svg",
        include_bytes!("../assets/provider-logos/modelscope.svg"),
    ),
    (
        "provider-logos/moonshotai.svg",
        include_bytes!("../assets/provider-logos/moonshotai.svg"),
    ),
    (
        "provider-logos/nvidia.svg",
        include_bytes!("../assets/provider-logos/nvidia.svg"),
    ),
    (
        "provider-logos/ollama.svg",
        include_bytes!("../assets/provider-logos/ollama.svg"),
    ),
    (
        "provider-logos/openai.svg",
        include_bytes!("../assets/provider-logos/openai.svg"),
    ),
    (
        "provider-logos/opencode.svg",
        include_bytes!("../assets/provider-logos/opencode.svg"),
    ),
    (
        "provider-logos/openrouter.svg",
        include_bytes!("../assets/provider-logos/openrouter.svg"),
    ),
    (
        "provider-logos/perplexity.svg",
        include_bytes!("../assets/provider-logos/perplexity.svg"),
    ),
    (
        "provider-logos/qwen.svg",
        include_bytes!("../assets/provider-logos/qwen.svg"),
    ),
];

/// KaTeX 字体（MIT，来源见 `assets/fonts/katex/LICENSE`），公式排版用。
const KATEX_FONTS: &[(&str, &[u8])] = &[
    (
        "fonts/katex/KaTeX_AMS-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_AMS-Regular.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Caligraphic-Bold.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Caligraphic-Bold.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Caligraphic-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Caligraphic-Regular.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Fraktur-Bold.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Fraktur-Bold.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Fraktur-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Fraktur-Regular.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Main-Bold.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Main-Bold.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Main-BoldItalic.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Main-BoldItalic.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Main-Italic.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Main-Italic.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Main-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Main-Regular.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Math-BoldItalic.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Math-BoldItalic.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Math-Italic.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Math-Italic.ttf"),
    ),
    (
        "fonts/katex/KaTeX_SansSerif-Bold.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_SansSerif-Bold.ttf"),
    ),
    (
        "fonts/katex/KaTeX_SansSerif-Italic.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_SansSerif-Italic.ttf"),
    ),
    (
        "fonts/katex/KaTeX_SansSerif-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_SansSerif-Regular.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Script-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Script-Regular.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Size1-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Size1-Regular.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Size2-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Size2-Regular.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Size3-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Size3-Regular.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Size4-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Size4-Regular.ttf"),
    ),
    (
        "fonts/katex/KaTeX_Typewriter-Regular.ttf",
        include_bytes!("../assets/fonts/katex/KaTeX_Typewriter-Regular.ttf"),
    ),
];

pub(crate) fn katex_fonts() -> &'static [(&'static str, &'static [u8])] {
    KATEX_FONTS
}

/// 应用资产：gpui-kit 的完整 lucide 目录 + 自家图标。
struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> AssetResult<Option<Cow<'static, [u8]>>> {
        if path == MARKDOWN_ICON {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/markdown.svg"
            ))));
        }
        if let Some((_, bytes)) = PROVIDER_LOGOS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(*bytes)));
        }
        if let Some(bytes) = crate::math::svg_asset(path) {
            return Ok(Some(Cow::Owned(bytes)));
        }
        if let Some((_, bytes)) = KATEX_FONTS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(*bytes)));
        }
        AllAssets.load(path)
    }

    fn list(&self, path: &str) -> AssetResult<Vec<SharedString>> {
        let mut paths = AllAssets.list(path)?;
        if MARKDOWN_ICON.starts_with(path) {
            paths.push(MARKDOWN_ICON.into());
        }
        for (name, _) in PROVIDER_LOGOS {
            if name.starts_with(path) {
                paths.push((*name).into());
            }
        }
        Ok(paths)
    }
}

/// 命令行参数。
struct Args {
    path: Option<PathBuf>,
    /// 用假 provider 演示翻译闭环（无 API key 时端到端验证用）。
    mock_translator: bool,
}

fn parse_args() -> Args {
    let mut path = None;
    let mut mock_translator = false;
    for arg in std::env::args_os().skip(1) {
        if arg == std::ffi::OsStr::new("--mock-translator") {
            mock_translator = true;
        } else if arg == std::ffi::OsStr::new("--help") || arg == std::ffi::OsStr::new("-h") {
            println!("用法: aimio [文档.md 或 文件夹] [--mock-translator]");
            println!("  不带参数时按配置里的「启动时打开」恢复上次状态。");
            std::process::exit(0);
        } else if path.is_none() {
            path = Some(PathBuf::from(arg));
        }
    }
    Args {
        path,
        mock_translator,
    }
}

/// 启动主窗口；命令行第一个非开关参数作为要打开的路径（Markdown 文件或文件夹）。
pub fn run() {
    let args = parse_args();
    let (config, config_file, config_error) = load_config();
    // 缓存目录布局迁移（Q-076）：纯文件 IO，赶在应用启动前跑一次（幂等）。
    crate::document::migrate_cache_layout();
    let engine = build_engine(args.mock_translator, &config);
    // 完整图标目录（1830 个）：默认子集缺 languages / trash / save / download / ellipsis 等，
    // 而顶栏与设置页都要用它们（Q-016）。`AppAssets` 再叠应用自己的图标。
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            // 公式字体要在第一次排版前注册（KaTeX 家族名由 ttf 自带）。
            crate::math::load_fonts(cx);
            // 快捷键由 `shortcuts::DEFS` 统一生成（Q-053）：默认键 + 配置覆盖。
            let mut keys = crate::shortcuts::bindings(&config, &*cx);
            // 菜单打开时焦点在菜单上（key_context 见 `menu.rs`），Esc 只关菜单。
            keys.push(KeyBinding::new("escape", DismissMenu, Some("aimio-menu")));
            cx.bind_keys(keys);
            // gpui-kit 默认亮色；按配置切到暗色（全局切换会自动刷新所有窗口）。
            KitTheme::change(ui_theme_mode(config.theme), None, cx);
            // 界面字体与文档一致：系统 UI 字体（文档主题正文也是这套）。
            KitTheme::update(cx, |theme| {
                theme.font_family = ".SystemUIFont".into();
                // 通知贴窗口底部居中；滑动进场与多条堆叠由通知组件自带。
                theme.notification.placement = Anchor::BottomCenter;
                theme.notification.margins.bottom = px(16.);
            });
            // 文档主题（飞书）的链接色在主题 token 上，切主题会重载默认值，所以每次切完再覆写。
            crate::document_theme::apply(cx);
            // 设置页组件自带的文案（搜索框、Reset All 等）走 gpui-kit 自己的语言表。
            gpui_kit::component::set_locale(kit_locale(config.language));
            cx.activate(true);

            let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
            // 窗口图标：任务栏与 Alt+Tab 用同一张品牌图标（与 exe 资源同源）。
            let icon =
                image::load_from_memory(include_bytes!("../assets/brand/png/aimio-icon-256.png"))
                    .ok()
                    .map(|image| Arc::new(image.to_rgba8()));
            let options = WindowOptions {
                icon,
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(WINDOW_MIN_WIDTH), px(WINDOW_MIN_HEIGHT))),
                // 隐藏系统标题栏：客户区铺满标题栏区域，窗口拖拽 / 双击最大化 / 最小化 /
                // 最大化 / 关闭全部自绘（见 `title_bar.rs`）。这些区域靠 `window_control_area`
                // 让系统在 `WM_NCHITTEST` 里认领——拖拽区返回 `HTCAPTION`，双击最大化由系统处理。
                titlebar: Some(TitlebarOptions {
                    appears_transparent: true,
                    ..Default::default()
                }),
                app_owns_titlebar_drag: true,
                // 窗口层毛玻璃：同 quiet-md 的 Windows DWM Acrylic。运行时改设置由
                // `App::render` 里的 `set_background_appearance` 即时切换。
                window_background: if config.rail_glass {
                    WindowBackgroundAppearance::Blurred
                } else {
                    WindowBackgroundAppearance::Opaque
                },
                ..WindowOptions::default()
            };
            let path = args.path.clone();
            let engine = engine.clone();
            // 0.13 起窗口异步打开：返回 Task，落位后 resolve。主窗开不出来
            // 等同启动失败，保持原 `.expect` 语义——等待结果，失败即 panic。
            let opened = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| {
                    App::new(
                        path.clone(),
                        config.clone(),
                        config_file.clone(),
                        config_error.clone(),
                        engine.clone(),
                        window,
                        cx,
                    )
                })
            });
            cx.spawn(async move |_| {
                if opened.await.is_err() {
                    panic!("aimio: failed to open window");
                }
            })
            .detach();
        });
}

/// 配置里的主题 → gpui-kit 的主题模式。
pub(crate) fn ui_theme_mode(theme: Theme) -> ThemeMode {
    match theme {
        Theme::Light => ThemeMode::Light,
        Theme::Dark => ThemeMode::Dark,
    }
}

/// 配置里的语言 → 界面文案语言。
pub(crate) fn ui_locale(language: UiLanguage) -> Locale {
    match language {
        UiLanguage::ZhCn => Locale::ZhCn,
        UiLanguage::EnUs => Locale::EnUs,
    }
}

/// 配置读取失败的原因；文案按界面语言生成，所以这里只存结构化信息。
#[derive(Clone)]
pub(crate) enum ConfigFailure {
    DirUnavailable,
    Read(String),
}

/// 读取配置：配置目录不可用或文件损坏时退回默认值，并把原因交给界面提示。
fn load_config() -> (Config, Option<PathBuf>, Option<ConfigFailure>) {
    let Some(path) = aimio_config::default_path() else {
        return (Config::default(), None, Some(ConfigFailure::DirUnavailable));
    };
    load_config_from(&path)
}

/// 按给定路径读配置。读取失败时退回默认值，但**不覆盖坏文件**：
/// 先把它改名为 `config.json.bad` 保留现场（供事后排查 / 手工恢复）；改名失败
/// （如文件被占用）则本次会话不写盘——否则一次普通操作（切文档就写配置）就会用
/// 默认配置把坏文件盖掉，API key / 工作区 / 最近文档全部丢失且不可恢复。
fn load_config_from(path: &std::path::Path) -> (Config, Option<PathBuf>, Option<ConfigFailure>) {
    match Config::load(path) {
        Ok(config) => (config, Some(path.to_path_buf()), None),
        Err(error) => {
            let bad = path.with_extension("json.bad");
            let _ = std::fs::rename(path, &bad);
            let writable = !path.exists();
            (
                Config::default(),
                writable.then(|| path.to_path_buf()),
                Some(ConfigFailure::Read(error.to_string())),
            )
        }
    }
}

/// 启动时构建好的翻译引擎，以及它是否来自 `--mock-translator`。
#[derive(Clone)]
pub(crate) struct Engine {
    pub(crate) provider: Option<Arc<dyn TranslationProvider>>,
    pub(crate) mock: bool,
}

/// 构建 provider：`--mock-translator` 用假实现；否则优先免费源，其次环境变量 / 默认模型。
fn build_engine(mock: bool, config: &Config) -> Engine {
    if mock {
        return Engine {
            provider: Some(Arc::new(EchoProvider::with_delay(Duration::from_millis(
                120,
            )))),
            mock: true,
        };
    }
    let proxy = crate::settings_proxy::static_proxy_from_config(&config.proxy);
    if config.features.translation.engine == TranslationEngine::Free {
        let source = config
            .features
            .translation
            .free_source
            .as_deref()
            .and_then(FreeSource::from_id)
            .unwrap_or(FreeSource::ALL[0]);
        let provider: Arc<dyn TranslationProvider> =
            Arc::from(aimio_translate::build_free(source, proxy.as_deref()));
        return Engine {
            provider: Some(provider),
            mock: false,
        };
    }
    let disable_reasoning = config.translation_disable_reasoning();
    let built = match config.translation_selection() {
        Some((provider, model)) => {
            let api_key = provider.effective_api_key();
            OpenAiCompatible::from_sources(
                Some(&provider.base_url),
                Some(&api_key),
                Some(&model.id),
                disable_reasoning,
            )
        }
        // 没有默认模型时仍允许纯环境变量启动（旧行为 / 无配置文件场景）。
        None => OpenAiCompatible::from_sources(None, None, None, false),
    };
    Engine {
        provider: built.ok().map(|provider| {
            Arc::new(provider.with_proxy(proxy.as_deref())) as Arc<dyn TranslationProvider>
        }),
        mock: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// 自清理的临时目录：测试结束即删，不留残留。
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system time")
                .as_nanos();
            let path = std::env::temp_dir()
                .join(format!("aimio-boot-{}-{name}-{nanos}", std::process::id()));
            fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn broken_config_is_preserved_and_path_stays_writable() {
        let temp = TempDir::new("bad-config");
        let path = temp.0.join("config.json");
        fs::write(&path, "{not json").expect("seed");

        let (config, file, error) = load_config_from(&path);

        // 退回默认值并给出原因；坏文件改名为 .bad 保留现场，原路径可安全写。
        assert_eq!(config, Config::default());
        assert!(error.is_some(), "失败原因要交给界面提示");
        assert_eq!(file.as_deref(), Some(path.as_path()));
        assert!(temp.0.join("config.json.bad").exists(), "坏文件保留供恢复");
        assert!(!path.exists());
    }

    #[test]
    fn unrenamable_broken_config_blocks_writes_for_this_session() {
        // `.bad` 被目录占住 → rename 失败 → 原文件还在 → 本次会话禁止写盘，
        // 否则一次切文档就会用默认配置覆盖掉原文件（API key / 工作区全丢）。
        let temp = TempDir::new("locked-config");
        let path = temp.0.join("config.json");
        fs::write(&path, "{not json").expect("seed");
        fs::create_dir(temp.0.join("config.json.bad")).expect("blocker");

        let (_, file, _) = load_config_from(&path);

        assert_eq!(file, None, "改不了名就不许写盘");
        assert!(path.exists(), "坏文件原地保留");
    }

    #[test]
    fn missing_config_is_a_clean_first_run() {
        let temp = TempDir::new("first-run");
        let path = temp.0.join("config.json");

        let (config, file, error) = load_config_from(&path);

        assert_eq!(config, Config::default());
        assert_eq!(file.as_deref(), Some(path.as_path()));
        assert!(error.is_none());
    }
}
