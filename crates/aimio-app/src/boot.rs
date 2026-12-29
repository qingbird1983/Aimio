//! 启动:命令行参数 → 配置 → 翻译引擎 → 窗口选项 → cpui 运行 → 首帧启动恢复。
//!
//! 逻辑与原 Aimio `boot.rs` 对齐;资产注册(provider logo / KaTeX 字体)随 M5/M4
//! 渲染阶段按 cpui 的方式落位。

use aimio_i18n::t;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aimio_config::{Config, ProxyMode, ProxySettings, TranslationEngine};
use aimio_translate::{EchoProvider, FreeSource, OpenAiCompatible, TranslationProvider};

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::workspace::document::ConfigFailure;

/// 主窗口初始尺寸(与原 Aimio 一致)。
pub(crate) const WINDOW_WIDTH: f64 = 1400.;
pub(crate) const WINDOW_HEIGHT: f64 = 900.;
/// 窗口最小尺寸(480×480,原版口径)。
pub(crate) const WINDOW_MIN_WIDTH: f64 = 480.;
pub(crate) const WINDOW_MIN_HEIGHT: f64 = 480.;

/// 启动主窗口;命令行第一个非开关参数作为要打开的路径(Markdown 文件或文件夹)。
///
/// # 错误
/// 窗口系统或渲染器初始化失败时返回 [`cpui::Error`]。
pub fn run() -> Result<(), cpui::Error> {
    let args = parse_args();
    if let Err(message) = validate_bridge_args(&args) {
        eprintln!("{message}");
        std::process::exit(2);
    }
    // 单实例：第二个实例把路径/桥接动作转交给已运行实例（文件关联双击/右键打开），成功即退出。
    let _instance = match crate::single_instance::acquire() {
        crate::single_instance::Launch::First(guard) => guard,
        crate::single_instance::Launch::AlreadyRunning => {
            if let Some(action) = args.bridge.as_deref() {
                // bridge 是脚本化调用：转交失败立即报错退出 2，绝不落 focus/notify——
                // 那会把已有窗口拉到前台、弹「已在运行」再以 0 谎报成功；正式版无
                // 控制台，退出码是脚本唯一的成败信号（审计 39 Should 5）。
                if !crate::single_instance::send_bridge_to_running(action) {
                    eprintln!("could not deliver bridge action `{action}` to the running instance");
                    std::process::exit(2);
                }
                return Ok(());
            }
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
        // 文档字体栈:系统默认 UI/等宽字体 + 随包 KaTeX 字体 + 配置的文档/代码字体(preview::fonts)。
        .fonts(crate::preview::fonts::document_fonts_for(
            config.reading_font.as_deref(),
            config.reading_code_font.as_deref(),
        ))
        // 快捷键:DEFS 默认键 + 配置覆盖(shortcuts.rs 单一真源)。
        .keymap(crate::shell::shortcuts::keymap(&config.shortcuts))
        .app_id("Aimio");
    // 窗口图标（cpui 分发文档）：与 exe/安装包图标同源的小尺寸 PNG；损坏不妨碍启动。
    let options = match cpui::Bitmap::from_png(include_bytes!("../assets/brand/aimio.png")) {
        Ok(icon) => options.icon(icon),
        Err(_) => options,
    };
    let mut app = App::new(
        args.path,
        args.mock_translator,
        config,
        config_file,
        config_error,
        provider,
    );
    // 启动后台预扫系统字体（设置页字体下拉在就绪前显示「读取中」）。
    app.font_prefs.preload = true;
    if let Some(action) = args.bridge {
        app.pending_bridge.push(action);
    }
    cpui::run(options, app)
}

/// `--bridge` 参数校验（可测纯函数，审计 39 Should 7）：白名单外的动作 id 返回
/// 报错文本，调用方以退出码 2 终止进程。
fn validate_bridge_args(args: &Args) -> Result<(), String> {
    match args.bridge.as_deref() {
        Some(action) if !aimio_actions::is_gui_bridge(action) => Err(format!(
            "unknown GUI-bridge action `{action}` (available: {})",
            aimio_actions::GUI_BRIDGE_ACTIONS.join(", ")
        )),
        _ => Ok(()),
    }
}

/// 命令行参数。
struct Args {
    path: Option<PathBuf>,
    /// 用假 provider 演示翻译闭环(无 API key 时端到端验证用)。
    mock_translator: bool,
    /// GUI-bridge 动作 id（经 `aimio-platform` IPC 转发给已运行实例；Q-206）。
    bridge: Option<String>,
}

fn parse_args() -> Args {
    let mut path = None;
    let mut mock_translator = false;
    let mut bridge = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == std::ffi::OsStr::new("--mock-translator") {
            mock_translator = true;
        } else if arg == std::ffi::OsStr::new("--bridge") {
            let Some(value) = args.next() else {
                eprintln!("--bridge requires an action id");
                std::process::exit(2);
            };
            bridge = Some(value.to_string_lossy().into_owned());
        } else if let Some(value) = arg.to_str().and_then(|text| text.strip_prefix("--bridge=")) {
            bridge = Some(value.to_owned());
        } else if arg == std::ffi::OsStr::new("--help") || arg == std::ffi::OsStr::new("-h") {
            println!("用法: aimio [文档.md 或 文件夹] [--mock-translator] [--bridge <动作id>]");
            println!("  不带参数时按配置里的「启动时打开」恢复上次状态。");
            println!(
                "  --bridge 经单实例 IPC 触发已运行窗口的界面动作：{}（与文档路径互斥：只转发动作、忽略路径）",
                aimio_actions::GUI_BRIDGE_ACTIONS.join(", ")
            );
            std::process::exit(0);
        } else if path.is_none() {
            path = Some(PathBuf::from(arg));
        }
    }
    Args {
        path,
        mock_translator,
        bridge,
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
    // 启动期一次性维护移后台（审计 35 Nice）：旧版平铺译文缓存清理 + 旧版整树快照
    // 文件清理 + 译文缓存 TTL/LRU 回收。写盘类维护无 UI 依赖，缓存巨大时不再拖慢首帧；
    // 只删过期/旧布局条目，与主线程写新缓存不冲突。
    if app.config_file.is_some() {
        let cache = aimio_config::cache_dir();
        let nodes = aimio_config::workspaces_data_dir();
        std::thread::spawn(move || {
            if let Some(cache) = cache {
                let _ = aimio_workspace::cleanup_legacy_translation_cache(&cache);
                aimio_workspace::prune_translation_cache(
                    &cache,
                    aimio_workspace::now_epoch_secs(),
                    aimio_workspace::TRANSLATION_MAX_AGE_SECS,
                    aimio_workspace::TRANSLATION_MAX_BYTES,
                );
            }
            if let Some(nodes) = nodes {
                let _ = aimio_workspace::cleanup_legacy_workspace_snapshots(&nodes);
            }
        });
    }
    // 启动期一次性:配置里的路径规范化(workspaces/recent),有变化写回。
    normalize_and_save(app);
    // 目录数据按层懒加载：启动不递归扫描/读取深层；点开工作区或目录时再读两层。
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
    let old_config: Vec<std::path::PathBuf> = app
        .config
        .workspaces
        .iter()
        .map(std::path::PathBuf::from)
        .collect();
    let mut changed = crate::workspace::normalize_config_paths(&mut app.config);
    // 已有工作区缺标识色（升级旧配置）时补齐并落盘（Q-233）。
    changed |= aimio_workspace::workspace_color::ensure_workspace_colors(&mut app.config);
    // `App::new` 启动时从旧配置字段直接搬入运行时工作区列表；仅当运行时列表仍等于旧配置
    // （未经会话内改写，如离屏/测试注入）时同步为归一写法，避免把直接注入的工作区清空。
    let normalized: Vec<std::path::PathBuf> = app
        .config
        .workspaces
        .iter()
        .map(std::path::PathBuf::from)
        .collect();
    if app.workspaces == old_config && app.workspaces != normalized {
        let active_index = app
            .active_workspace
            .as_ref()
            .and_then(|active| old_config.iter().position(|root| root == active));
        app.workspaces = normalized;
        app.active_workspace = active_index
            .and_then(|index| app.workspaces.get(index).cloned())
            .or_else(|| app.workspaces.first().cloned());
    }
    if changed {
        save_config(app);
    }
}

pub(crate) use crate::boot_offscreen::offscreen;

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

    #[test]
    fn normalize_and_save_syncs_runtime_workspaces_and_active() {
        let mut app = App::new(None, true, Config::default(), None, None, None);
        let raw = "relative-docs".to_owned();
        app.config.workspaces = vec![raw.clone()];
        app.workspaces = vec![PathBuf::from(&raw)];
        app.active_workspace = Some(PathBuf::from(&raw));
        normalize_and_save(&mut app);
        let normalized: Vec<PathBuf> = app.config.workspaces.iter().map(PathBuf::from).collect();
        assert_eq!(
            app.workspaces, normalized,
            "runtime workspaces follow normalized config"
        );
        assert_ne!(
            app.workspaces[0],
            PathBuf::from(&raw),
            "relative workspace becomes absolute for session prefix matching"
        );
        assert_eq!(app.active_workspace.as_ref(), app.workspaces.first());
    }

    #[test]
    fn normalize_and_save_fills_workspace_colors_once() {
        let mut app = App::new(None, true, Config::default(), None, None, None);
        app.config.workspaces = vec!["relative-a".to_owned(), "relative-b".to_owned()];
        normalize_and_save(&mut app);
        let first = app.config.workspace_colors.clone();
        assert_eq!(
            first.len(),
            2,
            "missing workspace colors are filled on boot"
        );
        assert!(
            first
                .values()
                .all(|hex| hex.len() == 7 && hex.starts_with('#')),
            "assigned colors are #rrggbb: {first:?}"
        );
        normalize_and_save(&mut app);
        assert_eq!(
            app.config.workspace_colors, first,
            "colors stay stable across restarts"
        );
    }

    /// 审计 39 Should 7：`--bridge` 校验抽成纯函数——白名单六动作全通过、
    /// 写盘动作与未知 id 拒绝（此前内嵌 `run()` 不可测，删掉校验测试全绿）。
    #[test]
    fn bridge_args_accept_the_whitelist_and_reject_the_rest() {
        let base = || Args {
            path: None,
            mock_translator: false,
            bridge: None,
        };
        assert!(validate_bridge_args(&base()).is_ok());
        for id in aimio_actions::GUI_BRIDGE_ACTIONS {
            let mut args = base();
            args.bridge = Some((*id).to_owned());
            assert!(validate_bridge_args(&args).is_ok(), "{id} must be accepted");
        }
        for bad in [
            "save",
            "save-as",
            "open-file",
            "add-folder",
            "new-document",
            "nope",
        ] {
            let mut args = base();
            args.bridge = Some(bad.to_owned());
            assert!(
                validate_bridge_args(&args).is_err(),
                "non-bridge action `{bad}` must be rejected"
            );
        }
    }
}
