//! 启动:命令行参数 → 配置 → 翻译引擎 → 窗口选项 → cpui 运行 → 首帧启动恢复。
//!
//! 逻辑与原 Aimio `boot.rs` 对齐;资产注册(provider logo / KaTeX 字体)随 M5/M4
//! 渲染阶段按 cpui 的方式落位。

use aimio_i18n::t;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aimio_config::{Config, ProxyMode, ProxySettings, Theme, TranslationEngine};
use aimio_translate::{EchoProvider, FreeSource, OpenAiCompatible, TranslationProvider};

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::workspace::document::ConfigFailure;

/// 主窗口初始尺寸(与原 Aimio 一致)。
const WINDOW_WIDTH: f64 = 1400.;
const WINDOW_HEIGHT: f64 = 900.;
/// 窗口最小尺寸(480×480,原版口径)。
const WINDOW_MIN_WIDTH: f64 = 480.;
const WINDOW_MIN_HEIGHT: f64 = 480.;

/// 启动主窗口;命令行第一个非开关参数作为要打开的路径(Markdown 文件或文件夹)。
///
/// # 错误
/// 窗口系统或渲染器初始化失败时返回 [`cpui::Error`]。
pub fn run() -> Result<(), cpui::Error> {
    let args = parse_args();
    // 单实例：第二个实例把路径转交给已运行实例（文件关联双击/右键打开），成功即退出。
    let _instance = match crate::single_instance::acquire() {
        crate::single_instance::Launch::First(guard) => guard,
        crate::single_instance::Launch::AlreadyRunning => {
            if let Some(path) = &args.path {
                let path = crate::workspace::absolute(&crate::workspace::native(path));
                if path.exists() && crate::single_instance::send_to_running(&path.to_string_lossy())
                {
                    return Ok(());
                }
            } else if crate::single_instance::send_focus_to_running() {
                // 双击桌面图标：已有实例把窗口恢复并置前，不再弹「已在运行」提示框。
                return Ok(());
            }
            crate::single_instance::notify_running();
            return Ok(());
        }
    };
    crate::single_instance::start_incoming();
    // 启动一次性：确保配置目录存在，顺带清掉上次崩溃残留的原子写临时文件（发现 20d）。
    let _ = aimio_config::ensure_config_dir();
    let (config, config_file, config_error) = load_config();
    let provider = build_provider(args.mock_translator, &config, None);
    // 界面语言在构建 App 前生效（catalog 与框架内建文案共用同一选择）。
    let locale = crate::i18n::apply(config.language);

    let options = cpui::Options::new(crate::workspace::document::APP_NAME)
        .size(WINDOW_WIDTH, WINDOW_HEIGHT)
        .min_size(WINDOW_MIN_WIDTH, WINDOW_MIN_HEIGHT)
        .centered()
        // 自绘标题栏(顶栏面包屑 + 拖拽区),与原 Aimio 的窗口形态一致。
        // `integrated_title_bar` 仅 macOS 生效,其他平台必须关系统装饰边框(Windows 保留边缘缩放)。
        .decorations(false)
        // 启动主题按配置:亮/暗两套 + 外观（System 跟随系统）；运行时切换在设置页。
        .themes(
            crate::ui::tokens::app_theme(false, config.reduce_motion),
            crate::ui::tokens::app_theme(true, config.reduce_motion),
        )
        .appearance(crate::ui::tokens::appearance(config.theme))
        // cpui 组件自带文案（对话框、编辑菜单等）跟随界面语言。
        .locale(crate::i18n::cpui_locale(locale))
        // 文档字体栈:系统默认 UI/等宽字体 + 随包 KaTeX 字体(preview::fonts)。
        .fonts(crate::preview::fonts::document_fonts())
        // 快捷键:DEFS 默认键 + 配置覆盖(shortcuts.rs 单一真源)。
        .keymap(crate::shell::shortcuts::keymap(&config.shortcuts))
        .app_id("Aimio-MD");
    // 窗口图标（cpui 分发文档）：与 exe/安装包图标同源的小尺寸 PNG；损坏不妨碍启动。
    let options = match cpui::Bitmap::from_png(include_bytes!("../assets/brand/aimio-md.png")) {
        Ok(icon) => options.icon(icon),
        Err(_) => options,
    };
    let app = App::new(
        args.path,
        args.mock_translator,
        config,
        config_file,
        config_error,
        provider,
    );
    cpui::run(options, app)
}

/// 命令行参数。
struct Args {
    path: Option<PathBuf>,
    /// 用假 provider 演示翻译闭环(无 API key 时端到端验证用)。
    mock_translator: bool,
}

fn parse_args() -> Args {
    let mut path = None;
    let mut mock_translator = false;
    for arg in std::env::args_os().skip(1) {
        if arg == std::ffi::OsStr::new("--mock-translator") {
            mock_translator = true;
        } else if arg == std::ffi::OsStr::new("--help") || arg == std::ffi::OsStr::new("-h") {
            println!("用法: aimio-md [文档.md 或 文件夹] [--mock-translator]");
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

/// 读取配置:配置目录不可用或文件损坏时退回默认值,并把原因交给界面提示。
fn load_config() -> (Config, Option<PathBuf>, Option<ConfigFailure>) {
    let Some(path) = aimio_config::default_path() else {
        return (Config::default(), None, Some(ConfigFailure::DirUnavailable));
    };
    load_config_from(&path)
}

/// 按给定路径读配置。读取失败时退回默认值,但**不覆盖坏文件**:
/// 先把它改名为 `config.json.bad` 保留现场(供事后排查 / 手工恢复);改名失败
/// (如文件被占用)则本次会话不写盘——否则一次普通操作(切文档就写配置)就会用
/// 默认配置把坏文件盖掉,API key / 工作区 / 最近文档全部丢失且不可恢复。
pub(crate) fn load_config_from(
    path: &std::path::Path,
) -> (Config, Option<PathBuf>, Option<ConfigFailure>) {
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

/// 配置里的手动代理 URL(自动探测随 M5 设置页;启动期只认手动)。
pub(crate) fn static_proxy_from_config(
    proxy: &ProxySettings,
    detected: Option<&str>,
) -> Option<String> {
    if !proxy.enabled {
        return None;
    }
    match proxy.mode {
        ProxyMode::Auto => detected.map(str::to_owned),
        // 手动模式地址非法时不能悄悄退回直连：指向必然连不上的本地端口，失败但不泄露流量。
        ProxyMode::Manual => Some(
            aimio_config::normalize_proxy_address(&proxy.address)
                .unwrap_or_else(|_| "http://127.0.0.1:1".to_owned()),
        ),
    }
}

/// 构建 provider:`--mock-translator` 用假实现;否则优先免费源,其次环境变量 / 默认模型。
///
/// 与原版 `build_engine` 一致;返回值同时携带 mock 标志会重复 `App.mock`,
/// 所以这里只返回 provider(mock 标志由调用方直接传递)。
pub(crate) fn build_provider(
    mock: bool,
    config: &Config,
    detected_proxy: Option<&str>,
) -> Option<Arc<dyn TranslationProvider>> {
    if mock {
        return Some(Arc::new(EchoProvider::with_delay(Duration::from_millis(
            120,
        ))));
    }
    let proxy = static_proxy_from_config(&config.proxy, detected_proxy);
    if config.features.translation.engine == TranslationEngine::Free {
        let source = config
            .features
            .translation
            .free_source
            .as_deref()
            .and_then(FreeSource::from_id)
            .unwrap_or(FreeSource::ALL[0]);
        return Some(Arc::from(aimio_translate::build_free(
            source,
            proxy.as_deref(),
        )));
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
        // 没有默认模型时仍允许纯环境变量启动(旧行为 / 无配置文件场景)。
        None => OpenAiCompatible::from_sources(None, None, None, false),
    };
    built.ok().map(|provider| {
        Arc::new(provider.with_proxy(proxy.as_deref())) as Arc<dyn TranslationProvider>
    })
}

/// 首帧启动恢复:命令行路径 → 文件夹加工作区 / 文档直接打开;无效路径与无参数走
/// `config.startup` 的「启动时打开」。只跑一次(`startup_done` 置位)。
pub(crate) fn apply_startup(app: &mut App) {
    if app.startup_done {
        return;
    }
    app.startup_done = true;
    // 启动期一次性:配置里的路径规范化(workspaces/recent),有变化写回。
    normalize_and_save(app);
    // 已登记的工作区要扫一遍,否则侧栏只有工作区名、内容树是空的。
    if app.scanned.is_empty() && !app.workspaces.is_empty() {
        crate::workspace::sidebar::rescan(app);
    }
    startup_notice(app);
    let Some(path) = app.startup_path.take() else {
        // 没有命令行参数:按配置恢复上次文档 / 上次工作区。
        apply_startup_policy(app);
        return;
    };
    let path = crate::workspace::absolute(&crate::workspace::native(&path));
    if path.is_dir() {
        crate::workspace::sidebar::add_workspace(app, path);
        return;
    }
    if path.is_file() {
        app.open_external_file(path);
        return;
    }
    apply_startup_policy(app);
}

/// 启动状态提示(原版口径):配置错误优先;其次 provider 未配置给出指引
/// (配置文件路径 / 环境变量),mock 模式不打扰。
fn startup_notice(app: &mut App) {
    if let Some(failure) = &app.config_error {
        app.message = Some(match failure {
            ConfigFailure::DirUnavailable => t!("errors-config-dir-unavailable").to_string(),
            ConfigFailure::Read(error) => {
                t!("errors-config-read-failed", error = error.to_string()).to_string()
            }
        });
        return;
    }
    if app.provider.is_none() && !app.mock {
        let where_text = match aimio_translate::env_overrides() {
            Some(_) => t!("errors-provider-where-env").to_string(),
            None => match aimio_config::default_path() {
                Some(path) => t!(
                    "errors-provider-where-config-file",
                    path = path.display().to_string()
                )
                .to_string(),
                None => t!("errors-provider-where-env").to_string(),
            },
        };
        app.message = Some(t!("errors-provider-unconfigured", where = where_text).to_string());
    }
}

/// 按 `config.startup` 打开对应侧栏分组(主页 / 资料库概览);目录树保持一级分组折叠态。
fn apply_startup_policy(app: &mut App) {
    use aimio_config::Startup;
    match app.config.startup {
        Startup::Home => {}
        Startup::Library => app.enter_library_roots(),
    }
}

/// 启动期把配置里的路径规范化(原版 `App::new` 里 normalize_config_paths 的落位);
/// 有变化时写回。
pub(crate) fn normalize_and_save(app: &mut App) {
    let changed = crate::workspace::normalize_config_paths(&mut app.config);
    if changed {
        save_config(app);
    }
}

/// 离屏自检(`examples/shot.rs`)用的 App:默认配置 + mock provider,不读不写真实配置。
/// `page`:`empty` / `fresh` / `fresh-library` / `document` / `preview` / `settings[.分区]` /
/// `gallery` / `home` / `library-roots` / `editor`（纯源码布局）;`path` 对 document/preview/editor 是文档、对 gallery 是目录、
/// 对 home 可给最近打开样本文档。`workspace` 给侧栏准备一个工作区(离屏下同步扫描,不走后台线程;
/// `fresh` / `fresh-library` 不展开树,分别模拟启动时打开主页 / 资料库的折叠态)。`dark` 同时决定
/// cpui 主题与文档色板。
pub(crate) fn offscreen(
    page: &str,
    path: Option<PathBuf>,
    workspace: Option<PathBuf>,
    dark: bool,
) -> App {
    // 离屏与实机共用一套文案：catalog 必须先安装。
    // 自检后缀:`document+translation` 直接进入译文视图;`+translate-run` 就绪后自动开译;
    // `+both` 用对照模式(原始 + 引用译文);`+full` 用全宽正文;`+status` 显示状态栏内容。
    let (page, proxy_mode) = if let Some(page) = page.strip_suffix("+proxy-manual") {
        (page, Some(ProxyMode::Manual))
    } else if let Some(page) = page.strip_suffix("+proxy") {
        (page, Some(ProxyMode::Auto))
    } else {
        (page, None)
    };
    let (page, reading_large) = page
        .strip_suffix("+reading-large")
        .map_or((page, false), |page| (page, true));
    let (page, both) = page
        .strip_suffix("+both")
        .map_or((page, false), |page| (page, true));
    let (page, run_translate) = page
        .strip_suffix("+translate-run")
        .map_or((page, false), |page| (page, true));
    let (page, translation) = page
        .strip_suffix("+translation")
        .map_or((page, false), |page| (page, true));
    let (page, full_width) = page
        .strip_suffix("+full")
        .map_or((page, false), |page| (page, true));
    let (page, show_status) = page
        .strip_suffix("+status")
        .map_or((page, false), |page| (page, true));
    // 自检后缀 `+formats-empty`：资料库格式全不选（设置页提示 / 侧栏与宫格空态）。
    let (page, formats_empty) = page
        .strip_suffix("+formats-empty")
        .map_or((page, false), |page| (page, true));
    // 自检后缀 `+list`：文档库列表视图（Phase-16）。
    let (page, list_view) = page
        .strip_suffix("+list")
        .map_or((page, false), |page| (page, true));
    let (page, section) = page.split_once('/').unwrap_or((page, ""));
    let mut config = Config {
        theme: if dark { Theme::Dark } else { Theme::Light },
        // 离屏测试固定中文，避免随机器系统语言漂移。
        language: aimio_i18n::LocaleChoice::Fixed(aimio_i18n::Locale::ZhCn),
        // 打开文档会按 config.default_layout 重置布局,所以预览/源码页要在配置里指定。
        default_layout: match page {
            "preview" | "wysiwyg" => aimio_config::DefaultLayout::Preview,
            "editor" => aimio_config::DefaultLayout::Source,
            _ => aimio_config::DefaultLayout::Split,
        },
        body_width: if full_width {
            aimio_config::BodyWidth::Full
        } else {
            aimio_config::BodyWidth::default()
        },
        show_status_bar: show_status,
        // 分组首页/概览自检：启动策略默认主页；fresh-library 自检「启动时打开=资料库」。
        startup: if page == "fresh-library" {
            aimio_config::Startup::Library
        } else {
            aimio_config::Startup::Home
        },
        // 自检后缀 `+reading-large`：大字号/大行距，对照阅读排版偏好生效。
        reading_font_size: if reading_large {
            22
        } else {
            Config::default().reading_font_size
        },
        reading_line_height: if reading_large {
            1.9
        } else {
            Config::default().reading_line_height
        },
        // 自检时侧栏保持可见(实机默认打开文档收起侧栏)。
        opened_file_hides_sidebar: false,
        ..Config::default()
    };
    if formats_empty {
        config.display.library.formats.clear();
    }
    if list_view {
        config.gallery.view = aimio_config::GalleryView::List;
    }
    if let Some(mode) = proxy_mode {
        config.proxy = ProxySettings {
            enabled: true,
            mode,
            address: if mode == ProxyMode::Manual {
                "7890".to_owned()
            } else {
                String::new()
            },
        };
    }
    let provider = build_provider(true, &config, None);
    let startup = match page {
        "document" | "preview" | "editor" | "wysiwyg" => path.clone(),
        _ => None,
    };
    let mut app = App::new(startup, true, config, None, None, provider);
    // 离屏/自检不弹真实系统文件对话框；测试经公开钩子注入选择（ADR-0022）。
    app.dialogs.enable_mock();
    app.offscreen_unlock = page == "wysiwyg";
    // Q-158：离屏自检不读取真实用户缓存（测试稳定/不把个人目录带进截图）；目录视为已处理=空。
    app.catalog_loaded = true;
    // 打开文档会重置 translation_on，所以译文视图在文档就绪后再切（`App::ui` 里兑现）。
    app.translation_side_by_side = both;
    if both {
        app.offscreen_translation = Some(true);
    } else if translation {
        app.offscreen_translation = Some(false);
    }
    app.debug_translate = run_translate;
    let roots: Vec<PathBuf> = workspace
        .as_ref()
        .map(|dir| {
            dir.to_string_lossy()
                .split(';')
                .filter(|part| !part.is_empty())
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default();
    if matches!(page, "fresh" | "fresh-library") {
        // 自检：模拟真实启动（配置里已有工作区，但树全部折叠到一级分组、停在启动分组）。
        app.active_workspace = roots.first().cloned();
        app.workspaces = roots;
    } else {
        // 自检可以给多个工作区(分号分隔),验证多行布局;实机由文件对话框逐个添加。
        for root in &roots {
            crate::workspace::sidebar::add_workspace(&mut app, root.clone());
        }
    }
    if !app.workspaces.is_empty() {
        // 离屏没有后台线程的调度,直接同步扫描一次。
        app.scanned = app
            .workspaces
            .iter()
            .map(|root| (root.clone(), crate::workspace::scan(root)))
            .collect();
        app.scan_rx = None;
    }
    match page {
        "settings" => {
            app.open_settings();
            app.settings_section = match section {
                "appearance" => crate::settings::Section::Appearance,
                "display" => crate::settings::Section::Display,
                "model" | "models" => {
                    // 截图/自检:三个真实品牌,核对 logo、卡片高度与右缘对齐(不联网)。
                    for (id, name, base, kind, count) in [
                        (
                            "deepseek",
                            "DeepSeek",
                            "https://api.deepseek.com",
                            aimio_config::ProviderKind::DeepSeek,
                            1,
                        ),
                        (
                            "minimax",
                            "minimax.cn",
                            "https://api.minimax.io/v1",
                            aimio_config::ProviderKind::Custom,
                            4,
                        ),
                        (
                            "opencode",
                            "opencode.ai",
                            "https://opencode.ai/zen/go/v1",
                            aimio_config::ProviderKind::OpenCodeGo,
                            3,
                        ),
                    ] {
                        app.config.providers.push(aimio_config::ProviderProfile {
                            id: id.to_owned(),
                            name: name.to_owned(),
                            kind,
                            base_url: base.to_owned(),
                            protocol: aimio_config::Protocol::OpenAi,
                            api_key: String::new(),
                            key_env: None,
                            enabled: Some(true),
                            models: (0..count)
                                .map(|index| {
                                    aimio_config::ModelProfile::new(format!("model-{index}"))
                                })
                                .collect(),
                        });
                    }
                    crate::settings::Section::Models
                }
                "translation" => crate::settings::Section::Translation,
                // 自检:翻译页「大模型」分支要一个可用基座(本地端点,不联网)。
                "translation-model" => {
                    app.config.providers.push(aimio_config::ProviderProfile {
                        id: "demo".to_owned(),
                        name: "本地 Ollama".to_owned(),
                        kind: aimio_config::ProviderKind::Custom,
                        base_url: "http://127.0.0.1:11434/v1".to_owned(),
                        protocol: aimio_config::Protocol::OpenAi,
                        api_key: String::new(),
                        key_env: None,
                        enabled: Some(true),
                        models: vec![
                            aimio_config::ModelProfile::new("llama3.2"),
                            aimio_config::ModelProfile::new("qwen2.5"),
                        ],
                    });
                    app.config.set_translation_model("demo", "llama3.2");
                    app.config.features.translation.engine = TranslationEngine::Model;
                    crate::settings::Section::Translation
                }
                "library" => crate::settings::Section::Library,
                "shortcuts" => crate::settings::Section::Shortcuts,
                "about" => crate::settings::Section::About,
                _ => crate::settings::Section::General,
            };
        }
        "gallery" => {
            if let Some(dir) = path {
                crate::gallery::open(&mut app, dir);
            }
        }
        "home" | "quick-open" => {
            // 自检：`--path` 给最近打开样本文档（`home`/`quick-open` 共用；`--workspace` 经添加工作区
            // 自动记最近工作区）。`quick-open` 额外打开弹层面板（空查询显示最近）。
            if let Some(doc) = path.clone()
                && doc.is_file()
            {
                app.config.recent.insert(
                    0,
                    aimio_config::RecentDocument {
                        path: doc.display().to_string(),
                        opened_at: 1,
                    },
                );
            }
            app.enter_home();
            if page == "quick-open" {
                crate::shell::quick_open::open_state(&mut app);
            }
        }
        "library-roots" => app.enter_library_roots(),
        _ => {}
    }
    app
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_follows_the_configured_free_source() {
        let mut config = Config::default();
        let provider = build_provider(false, &config, None).expect("free provider");
        assert_eq!(provider.name(), "free:microsoft");

        // 设置页换免费源后重建 provider 必须换源，不能等重启。
        config.features.translation.free_source = Some("google".to_owned());
        let provider = build_provider(false, &config, None).expect("free provider");
        assert_eq!(provider.name(), "free:google");
    }

    /// 坏配置的最后一道数据保护闸(审计 18·14):读失败 → 原文件改名 `.json.bad`
    /// 保留现场、本会话可写;好文件不动。缺这条测试,把 rename 挪动 / 删掉的
    /// 回归不会有任何警报。
    #[test]
    fn a_broken_config_is_backed_up_and_the_session_stays_writable() {
        let dir = std::env::temp_dir().join(format!("aimio-boot-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, "{not json").unwrap();

        let (config, config_file, failure) = load_config_from(&path);
        assert!(config_file.is_some(), "session must stay writable");
        assert!(matches!(failure, Some(ConfigFailure::Read(_))));
        assert_eq!(config, Config::default(), "fall back to defaults");
        let bad = path.with_extension("json.bad");
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), "{not json");
        assert!(!path.exists(), "original must be renamed away");

        // 好文件不触发改名(先清掉前半段留下的备份)。
        std::fs::remove_file(&bad).unwrap();
        std::fs::write(&path, r#"{"version":7}"#).unwrap();
        let (_config, config_file, failure) = load_config_from(&path);
        assert!(failure.is_none());
        assert!(config_file.is_some());
        assert!(!bad.exists(), "no backup for a good file");
        std::fs::remove_dir_all(&dir).ok();
    }
}
