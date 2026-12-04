//! 启动与配置：命令行参数、配置读取、provider 构建、文档载入。
//!
//! 窗口与渲染在 `app.rs`；翻译控制在 `translate.rs`。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::AppContext as _;
use gpui_kit::assets::Assets;
use gpui_kit::component::{Theme as KitTheme, ThemeMode};
use gpui_kit::gpui::{Bounds, KeyBinding, WindowBounds, WindowOptions, px, size};
use loommd_config::{Config, Language as UiLanguage, ProviderConfig, Theme};
use loommd_i18n::{Locale, Text, tr};
use loommd_translate::{EchoProvider, OpenAiCompatible, TranslationProvider};

use crate::app::App;
use crate::save::Save;

/// 主窗口初始尺寸。
const WINDOW_WIDTH: f32 = 1400.;
const WINDOW_HEIGHT: f32 = 900.;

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
        if arg == "--mock-translator" {
            mock_translator = true;
        } else if path.is_none() {
            path = Some(PathBuf::from(arg));
        }
    }
    Args {
        path,
        mock_translator,
    }
}

/// 载入的文档。
pub(crate) enum Document {
    Loaded { name: String, text: String },
    Failed { name: String, error: String },
    None,
}

/// 启动主窗口；命令行第一个非开关参数作为要打开的文档路径。
pub fn run() {
    let args = parse_args();
    let (config, config_file, config_error) = load_config();
    let provider = build_provider(args.mock_translator, &config.provider);
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        cx.bind_keys([KeyBinding::new("ctrl-s", Save, None)]);
        // gpui-kit 默认亮色；按配置切到暗色（全局切换会自动刷新所有窗口）。
        KitTheme::change(ui_theme_mode(config.theme), None, cx);
        cx.activate(true);

        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        let path = args.path.clone();
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                App::new(
                    path.clone(),
                    config.clone(),
                    config_file.clone(),
                    config_error.clone(),
                    provider.clone(),
                    window,
                    cx,
                )
            })
        })
        .expect("loommd: failed to open window");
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
    let Some(path) = loommd_config::default_path() else {
        return (Config::default(), None, Some(ConfigFailure::DirUnavailable));
    };
    match Config::load(&path) {
        Ok(config) => (config, Some(path), None),
        Err(error) => (
            Config::default(),
            Some(path),
            Some(ConfigFailure::Read(error.to_string())),
        ),
    }
}

/// 构建 provider：`--mock-translator` 用假实现，否则环境变量优先、配置文件回落。
fn build_provider(mock: bool, provider: &ProviderConfig) -> Option<Arc<dyn TranslationProvider>> {
    if mock {
        return Some(Arc::new(EchoProvider::with_delay(Duration::from_millis(
            120,
        ))));
    }
    OpenAiCompatible::from_sources(
        provider.base_url.as_deref(),
        provider.api_key.as_deref(),
        provider.model.as_deref(),
        provider.disable_reasoning.unwrap_or(false),
    )
    .ok()
    .map(|provider| Arc::new(provider) as Arc<dyn TranslationProvider>)
}

/// 同步读入文档；路径为空或读取失败都只是状态，不 panic。
pub(crate) fn load(path: Option<&Path>) -> Document {
    let Some(path) = path else {
        return Document::None;
    };
    let name = path.display().to_string();
    match std::fs::read_to_string(path) {
        Ok(text) => Document::Loaded { name, text },
        Err(error) => Document::Failed {
            name,
            error: error.to_string(),
        },
    }
}

/// 窗口标题：文档名 + 应用名；读取失败时加后缀。
pub(crate) fn window_title(document: &Document, locale: Locale) -> String {
    match document {
        Document::Loaded { name, .. } => format!("{name} — LoomMD"),
        Document::Failed { name, .. } => {
            format!("{name} — LoomMD{}", tr(locale, Text::TitleReadFailed))
        }
        Document::None => "LoomMD".to_owned(),
    }
}
