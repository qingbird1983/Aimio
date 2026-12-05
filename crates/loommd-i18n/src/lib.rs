//! 界面文案多语言（Q-008）。
//!
//! 零依赖、零 UI。类型安全的文案表：`Text` 枚举穷尽全部界面文案，
//! 每种语言一个穷尽 `match`——任何语言漏译都会在编译期报错，不需要运行时回退链。
//!
//! 带参数的文案在模板里写 `{name}` 占位符，由 [`fill`] 替换（语序由各语言自己决定）。

/// 界面语言（只影响界面文案，不影响文档内容与译文目标语言）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    #[default]
    ZhCn,
    EnUs,
}

/// 声明文案变体：同时生成枚举与"全部变体"清单，两者永远一致。
macro_rules! texts {
    ($($variant:ident),* $(,)?) => {
        /// 一条界面文案；变体按界面区域分组。
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Text {
            $($variant),*
        }

        /// 全部文案变体（一致性测试遍历用）。
        pub const ALL: &[Text] = &[$(Text::$variant),*];
    };
}

texts! {
    // 顶栏：布局切换与动作
    PanePreview,
    LayoutSource,
    LayoutSplit,
    TranslateAll,
    CancelTranslate,
    Save,
    SaveAs,
    OpenFile,
    OpenFilePrompt,
    ExportTranslation,
    ExportTo,
    ThemeLight,
    ThemeDark,
    FpsOn,
    FpsOff,

    // 顶栏翻译分组：译文视图入口与呈现方式
    TranslationView,
    TranslationOff,
    TranslationSideBySideShort,
    Outline,
    OutlineEmpty,

    // 顶栏「更多」菜单（Q-021）
    More,
    MenuPageSetup,

    // 侧栏与工作区
    AddFolder,
    AddFolderPrompt,
    Settings,
    ToggleSidebar,
    SidebarEmptyTitle,
    SidebarEmptyHint,
    GalleryEmpty,
    GalleryPickWorkspace,
    GalleryItemCount,

    // 图标气泡说明（悬停延迟弹出）
    TooltipShowSidebar,
    TooltipDocument,
    WindowMinimize,
    WindowMaximize,
    WindowRestore,
    WindowClose,

    // 窗口标题与文档名
    TitleReadFailed,
    NoDocumentName,

    // 顶栏提示（原状态栏内容，状态栏已移除）
    Parsing,
    TranslateProgress,
    TranslateProgressStreaming,
    TranslateFailures,
    RetryFailed,
    ProviderUnconfigured,
    ProviderWhereConfigFile,
    ProviderWhereEnv,
    ConfigDirUnavailable,
    ConfigReadFailed,
    ConfigWriteFailed,

    // 空态与错误态
    EmptyTitle,
    EmptyHintOpen,
    EmptyHintSamples,
    ErrorTitle,
    ErrorHintEncoding,
    EditorPlaceholder,

    // 翻译过程提示
    NothingToTranslate,
    Cancelling,
    CancelledKept,
    TranslateDone,
    TranslateFinished,
    CacheWriteFailed,
    Exported,
    ExportFailed,
    ExportOverwriteTitle,
    ExportOverwriteDescription,
    ExportConfirm,

    // 保存与关闭前确认
    Saved,
    SaveFailed,
    UnsavedTitle,
    UnsavedDescription,
    UnsavedDiscard,
    UnsavedCancel,

    // 对照视图
    Untranslated,
    TranslateThis,

    // provider 错误
    ErrCancelled,
    ErrNotConfigured,
    ErrHttp,
    ErrProtocol,
    ErrStatus401,
    ErrStatus402,
    ErrStatus403,
    ErrStatus404,
    ErrStatus429,
    ErrStatus5xx,
    ErrStatusOther,

    // 设置页（Q-015）
    SettingsBack,
    SettingsGeneral,
    SettingsAppearance,
    SettingsTranslation,
    SettingsLibrary,
    SettingsShortcuts,
    SettingsAbout,
    SettingsLanguage,
    SettingsLanguageDesc,
    LanguageZhCn,
    LanguageEnUs,
    SettingsStartup,
    SettingsStartupDesc,
    StartupLastDocument,
    StartupLastWorkspace,
    StartupEmpty,
    SettingsFpsHud,
    SettingsFpsHudDesc,
    SettingsTheme,
    SettingsThemeDesc,
    ThemeOptionLight,
    ThemeOptionDark,
    SettingsDefaultLayout,
    SettingsDefaultLayoutDesc,
    SettingsDefaultTranslation,
    SettingsDefaultTranslationDesc,
    SettingsBodyWidth,
    SettingsBodyWidthDesc,
    BodyWidthStandard,
    BodyWidthWide,
    BodyWidthFull,
    SettingsBaseUrl,
    SettingsBaseUrlDesc,
    SettingsModel,
    SettingsApiKey,
    SettingsApiKeyDesc,
    SettingsDisableReasoning,
    SettingsDisableReasoningDesc,
    SettingsProviderSaved,
    SettingsProviderEnvOverride,
    SettingsProviderInvalid,
    SettingsProviderMock,
    SettingsLibraryDesc,
    SettingsLibraryEmpty,
    SettingsRemoveFolder,
    SettingsShortcutsDesc,
    SettingsAboutVersion,
    SettingsAboutLicense,
    SettingsAboutLicenseValue,
    SettingsAboutDescription,
    // Q-017 自绘设置页新增
    SettingsRailGlass,
    SettingsRailGlassDesc,
    SettingsRailOpacity,
    SettingsRailOpacityDesc,
    SettingsHelp,
    SettingsSearchPlaceholder,
}

/// 取文案。
pub fn tr(locale: Locale, text: Text) -> &'static str {
    match locale {
        Locale::ZhCn => zh(text),
        Locale::EnUs => en(text),
    }
}

/// 把模板里的 `{name}` 占位符替换成实参；模板里没有的占位符原样保留。
pub fn fill(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = template.to_owned();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// 模板里的占位符名（不含花括号），按出现顺序去重。
pub fn placeholders(template: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else { break };
        let name = &after[..end];
        if !name.is_empty() && !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
        rest = &after[end + 1..];
    }
    names
}

fn zh(text: Text) -> &'static str {
    match text {
        Text::PanePreview => "预览",
        Text::LayoutSource => "源码",
        Text::LayoutSplit => "分栏",
        Text::TranslateAll => "翻译",
        Text::CancelTranslate => "中断翻译",
        Text::Save => "保存",
        Text::SaveAs => "另存为…",
        Text::OpenFile => "打开文件…",
        Text::OpenFilePrompt => "打开 Markdown 文件",
        Text::ExportTranslation => "导出译文",
        Text::ExportTo => "导出到…",
        Text::ThemeLight => "主题：亮",
        Text::ThemeDark => "主题：暗",
        Text::FpsOn => "性能 HUD：开",
        Text::FpsOff => "性能 HUD：关",

        Text::AddFolder => "添加文件夹",
        Text::AddFolderPrompt => "选择要添加的文件夹",
        Text::Settings => "设置",
        Text::ToggleSidebar => "收起 / 展开侧栏",
        Text::SidebarEmptyTitle => "还没有文件夹",
        Text::SidebarEmptyHint => "点上方按钮添加一个，或按 Ctrl+Shift+O。",
        Text::GalleryEmpty => "此文件夹没有 Markdown 文档",
        Text::GalleryPickWorkspace => "从左侧选择一个工作区",
        Text::GalleryItemCount => "{count} 项",

        Text::TooltipShowSidebar => "展开侧栏",
        Text::TooltipDocument => "文档",
        Text::WindowMinimize => "最小化",
        Text::WindowMaximize => "最大化",
        Text::WindowRestore => "还原",
        Text::WindowClose => "关闭",

        Text::TranslationView => "译文",
        Text::TranslationOff => "回原文",
        Text::TranslationSideBySideShort => "对照",
        Text::Outline => "大纲",
        Text::OutlineEmpty => "本文档没有标题",
        Text::More => "更多",
        Text::MenuPageSetup => "页面设置",

        Text::TitleReadFailed => "（读取失败）",
        Text::NoDocumentName => "未打开文档",

        Text::Parsing => "解析中…",
        Text::TranslateProgress => "翻译 {done}/{total}",
        Text::TranslateProgressStreaming => "翻译 {done}/{total} · 本段 {chars} 字",
        Text::TranslateFailures => "{count} 段失败：{reason}",
        Text::RetryFailed => "重试失败段",
        Text::ProviderUnconfigured => "未配置 provider：{where}，或用 --mock-translator 演示",
        Text::ProviderWhereConfigFile => "在 {path} 填入 provider 的 base_url / model / api_key",
        Text::ProviderWhereEnv => "设置 LOOMMD_API_KEY / LOOMMD_BASE_URL / LOOMMD_MODEL",
        Text::ConfigDirUnavailable => {
            "配置目录不可用（缺少 APPDATA / HOME 环境变量），已用内置默认值"
        }
        Text::ConfigReadFailed => "配置读取失败（已用内置默认值）：{error}",
        Text::ConfigWriteFailed => "配置写入失败：{error}",

        Text::EmptyTitle => "尚未打开文档",
        Text::EmptyHintOpen => "用 `loommd <文档.md>` 打开一个 Markdown 文件。",
        Text::EmptyHintSamples => "没有现成文档时，先运行 `cargo xtask samples` 生成样例。",
        Text::ErrorTitle => "无法读取文档",
        Text::ErrorHintEncoding => "请确认路径存在，且文件是 UTF-8 编码的文本。",
        Text::EditorPlaceholder => "在此输入 Markdown…",

        Text::NothingToTranslate => "没有待译段落（已全部命中缓存）",
        Text::Cancelling => "正在中断…",
        Text::CancelledKept => "已中断，保留已译 {count} 段",
        Text::TranslateDone => "翻译完成 {done}/{total} 段",
        Text::TranslateFinished => "翻译结束：成功 {done} 段，失败 {failed} 段",
        Text::CacheWriteFailed => "缓存写入失败：{error}",
        Text::Exported => "已导出 {path}",
        Text::ExportFailed => "导出失败：{error}",
        Text::ExportOverwriteTitle => "覆盖导出文件？",
        Text::ExportOverwriteDescription => "「{name}」已存在，导出会覆盖它。",
        Text::ExportConfirm => "覆盖",

        Text::Saved => "已保存",
        Text::SaveFailed => "保存失败：{error}",
        Text::UnsavedTitle => "保存改动？",
        Text::UnsavedDescription => "「{name}」有未保存的改动。",
        Text::UnsavedDiscard => "不保存",
        Text::UnsavedCancel => "取消",

        Text::Untranslated => "未翻译",
        Text::TranslateThis => "翻译此段",

        Text::ErrCancelled => "已中断",
        Text::ErrNotConfigured => "未配置 provider：{detail}",
        Text::ErrHttp => "网络错误：{detail}",
        Text::ErrProtocol => "响应格式错误：{detail}",
        Text::ErrStatus401 => "API key 无效或已过期（HTTP {code}）",
        Text::ErrStatus402 => "账户余额不足（HTTP {code}）",
        Text::ErrStatus403 => "无权访问该模型（HTTP {code}）",
        Text::ErrStatus404 => "接口地址或模型名不存在（HTTP {code}），检查 base_url 与 model",
        Text::ErrStatus429 => "请求太频繁被限流，稍后重试（HTTP {code}）",
        Text::ErrStatus5xx => "服务暂时不可用，稍后重试（HTTP {code}）",
        Text::ErrStatusOther => "请求失败（HTTP {code}）",

        Text::SettingsBack => "返回",
        Text::SettingsGeneral => "通用",
        Text::SettingsAppearance => "外观",
        Text::SettingsTranslation => "翻译",
        Text::SettingsLibrary => "文档库",
        Text::SettingsShortcuts => "快捷键",
        Text::SettingsAbout => "关于",
        Text::SettingsLanguage => "界面语言",
        Text::SettingsLanguageDesc => "只影响界面文案，不影响文档内容与译文。",
        Text::LanguageZhCn => "简体中文",
        Text::LanguageEnUs => "英语",
        Text::SettingsStartup => "启动时打开",
        Text::SettingsStartupDesc => "不带参数启动时打开什么。",
        Text::StartupLastDocument => "上次的文档",
        Text::StartupLastWorkspace => "上次的文件夹（不打开文档）",
        Text::StartupEmpty => "空窗口",
        Text::SettingsFpsHud => "性能 HUD",
        Text::SettingsFpsHudDesc => "右下角显示帧耗时与掉帧统计。",
        Text::SettingsTheme => "主题",
        Text::SettingsThemeDesc => "立即生效并写回配置文件。",
        Text::ThemeOptionLight => "亮色",
        Text::ThemeOptionDark => "暗色",
        Text::SettingsDefaultLayout => "文档默认显示",
        Text::SettingsDefaultLayoutDesc => "打开文档时正文默认怎么摆。",
        Text::SettingsDefaultTranslation => "翻译默认方式",
        Text::SettingsDefaultTranslationDesc => "译文视图里原文与译文怎么摆。",
        Text::SettingsBodyWidth => "正文宽度",
        Text::SettingsBodyWidthDesc => {
            "只影响单栏视图（预览 / 仅译文 / 仅原文）；分栏与逐段对照不受影响。"
        }
        Text::BodyWidthStandard => "标准",
        Text::BodyWidthWide => "较宽",
        Text::BodyWidthFull => "全宽",
        Text::SettingsBaseUrl => "接口地址",
        Text::SettingsBaseUrlDesc => {
            "OpenAI 兼容接口的根地址；DeepSeek 用 https://api.deepseek.com（不加 /v1）。"
        }
        Text::SettingsModel => "模型",
        Text::SettingsApiKey => "API key",
        Text::SettingsApiKeyDesc => "只保存在本机配置目录；点右侧按钮显示或隐藏。",
        Text::SettingsDisableReasoning => "关闭思考模式",
        Text::SettingsDisableReasoningDesc => {
            "DeepSeek 等模型默认开启推理，翻译用不上；其他服务不认识该参数时保持关闭。"
        }
        Text::SettingsProviderSaved => "翻译引擎配置已更新",
        Text::SettingsProviderEnvOverride => {
            "配置已保存，但 {names} 环境变量优先于配置文件，实际生效以环境变量为准"
        }
        Text::SettingsProviderInvalid => "翻译引擎配置无效，仍在用之前的设置：{error}",
        Text::SettingsProviderMock => "演示引擎（--mock-translator）下不重建翻译引擎",
        Text::SettingsLibraryDesc => "侧栏列出的文件夹；移除后侧栏同步。",
        Text::SettingsLibraryEmpty => "还没有添加文件夹。",
        Text::SettingsRemoveFolder => "移除",
        Text::SettingsShortcutsDesc => "键位取自当前实际绑定。",
        Text::SettingsAboutVersion => "版本",
        Text::SettingsAboutLicense => "许可证",
        Text::SettingsAboutLicenseValue => "保留所有权利（见仓库 LICENSE）",
        Text::SettingsAboutDescription => "把外文 Markdown 文档翻译成中文来读的桌面阅读编辑器。",
        Text::SettingsRailGlass => "侧栏毛玻璃",
        Text::SettingsRailGlassDesc => {
            "侧栏用半透明底色与发丝线（框架不支持真背景模糊）；关闭后侧栏恢复实色。"
        }
        Text::SettingsRailOpacity => "侧栏不透明度",
        Text::SettingsRailOpacityDesc => {
            "调整侧栏底色的不透明度，范围 40% 到 100%；毛玻璃关闭时此项不生效。"
        }
        Text::SettingsHelp => "说明",
        Text::SettingsSearchPlaceholder => "搜索选项",
    }
}

fn en(text: Text) -> &'static str {
    match text {
        Text::PanePreview => "Preview",
        Text::LayoutSource => "Source",
        Text::LayoutSplit => "Split",
        Text::TranslateAll => "Translate",
        Text::CancelTranslate => "Cancel",
        Text::Save => "Save",
        Text::SaveAs => "Save as…",
        Text::OpenFile => "Open file…",
        Text::OpenFilePrompt => "Open a Markdown file",
        Text::ExportTranslation => "Export translation",
        Text::ExportTo => "Export to…",
        Text::ThemeLight => "Theme: Light",
        Text::ThemeDark => "Theme: Dark",
        Text::FpsOn => "Perf HUD: On",
        Text::FpsOff => "Perf HUD: Off",

        Text::AddFolder => "Add folder",
        Text::AddFolderPrompt => "Select a folder to add",
        Text::Settings => "Settings",
        Text::ToggleSidebar => "Collapse / expand sidebar",
        Text::SidebarEmptyTitle => "No folders yet",
        Text::SidebarEmptyHint => "Add one with the button above, or press Ctrl+Shift+O.",
        Text::GalleryEmpty => "No Markdown documents in this folder",
        Text::GalleryPickWorkspace => "Pick a workspace on the left",
        Text::GalleryItemCount => "{count} items",

        Text::TooltipShowSidebar => "Show sidebar",
        Text::TooltipDocument => "Document",
        Text::WindowMinimize => "Minimize",
        Text::WindowMaximize => "Maximize",
        Text::WindowRestore => "Restore",
        Text::WindowClose => "Close",

        Text::TranslationView => "Translation",
        Text::TranslationOff => "Show source",
        Text::TranslationSideBySideShort => "Side by side",
        Text::Outline => "Outline",
        Text::OutlineEmpty => "This document has no headings",
        Text::More => "More",
        Text::MenuPageSetup => "Page setup",

        Text::TitleReadFailed => " (read failed)",
        Text::NoDocumentName => "No document",

        Text::Parsing => "Parsing…",
        Text::TranslateProgress => "Translating {done}/{total}",
        Text::TranslateProgressStreaming => "Translating {done}/{total} · {chars} chars this block",
        Text::TranslateFailures => "{count} failed: {reason}",
        Text::RetryFailed => "Retry failed blocks",
        Text::ProviderUnconfigured => {
            "Provider not configured: {where}, or run with --mock-translator"
        }
        Text::ProviderWhereConfigFile => "set provider base_url / model / api_key in {path}",
        Text::ProviderWhereEnv => "set LOOMMD_API_KEY / LOOMMD_BASE_URL / LOOMMD_MODEL",
        Text::ConfigDirUnavailable => {
            "Config directory unavailable (no APPDATA / HOME), using built-in defaults"
        }
        Text::ConfigReadFailed => "Config read failed (using built-in defaults): {error}",
        Text::ConfigWriteFailed => "Config write failed: {error}",

        Text::EmptyTitle => "No document open",
        Text::EmptyHintOpen => "Open a Markdown file with `loommd <doc.md>`.",
        Text::EmptyHintSamples => {
            "No document at hand? Run `cargo xtask samples` to generate samples."
        }
        Text::ErrorTitle => "Cannot read document",
        Text::ErrorHintEncoding => "Check that the path exists and the file is UTF-8 encoded text.",
        Text::EditorPlaceholder => "Type Markdown here…",

        Text::NothingToTranslate => "Nothing to translate (everything is cached)",
        Text::Cancelling => "Cancelling…",
        Text::CancelledKept => "Cancelled, kept {count} translated",
        Text::TranslateDone => "Translated {done}/{total}",
        Text::TranslateFinished => "Finished: {done} translated, {failed} failed",
        Text::CacheWriteFailed => "Cache write failed: {error}",
        Text::Exported => "Exported {path}",
        Text::ExportFailed => "Export failed: {error}",
        Text::ExportOverwriteTitle => "Overwrite export file?",
        Text::ExportOverwriteDescription => "“{name}” already exists. Exporting will overwrite it.",
        Text::ExportConfirm => "Overwrite",

        Text::Saved => "Saved",
        Text::SaveFailed => "Save failed: {error}",
        Text::UnsavedTitle => "Save changes?",
        Text::UnsavedDescription => "{name} has unsaved changes.",
        Text::UnsavedDiscard => "Don't save",
        Text::UnsavedCancel => "Cancel",

        Text::Untranslated => "Not translated",
        Text::TranslateThis => "Translate this block",

        Text::ErrCancelled => "Cancelled",
        Text::ErrNotConfigured => "Provider not configured: {detail}",
        Text::ErrHttp => "Network error: {detail}",
        Text::ErrProtocol => "Malformed response: {detail}",
        Text::ErrStatus401 => "API key is invalid or expired (HTTP {code})",
        Text::ErrStatus402 => "Insufficient account balance (HTTP {code})",
        Text::ErrStatus403 => "No access to this model (HTTP {code})",
        Text::ErrStatus404 => "Endpoint or model not found (HTTP {code}); check base_url and model",
        Text::ErrStatus429 => "Rate limited, retry later (HTTP {code})",
        Text::ErrStatus5xx => "Service temporarily unavailable, retry later (HTTP {code})",
        Text::ErrStatusOther => "Request failed (HTTP {code})",

        Text::SettingsBack => "Back",
        Text::SettingsGeneral => "General",
        Text::SettingsAppearance => "Appearance",
        Text::SettingsTranslation => "Translation",
        Text::SettingsLibrary => "Library",
        Text::SettingsShortcuts => "Shortcuts",
        Text::SettingsAbout => "About",
        Text::SettingsLanguage => "Interface language",
        Text::SettingsLanguageDesc => {
            "Affects interface text only, not document content or translations."
        }
        Text::LanguageZhCn => "Simplified Chinese",
        Text::LanguageEnUs => "English",
        Text::SettingsStartup => "Open on startup",
        Text::SettingsStartupDesc => "What to open when launched without arguments.",
        Text::StartupLastDocument => "Last document",
        Text::StartupLastWorkspace => "Last folders (no document)",
        Text::StartupEmpty => "Empty window",
        Text::SettingsFpsHud => "Performance HUD",
        Text::SettingsFpsHudDesc => "Shows frame time and dropped frames at the bottom right.",
        Text::SettingsTheme => "Theme",
        Text::SettingsThemeDesc => "Applies immediately and is saved to the config file.",
        Text::ThemeOptionLight => "Light",
        Text::ThemeOptionDark => "Dark",
        Text::SettingsDefaultLayout => "Default document layout",
        Text::SettingsDefaultLayoutDesc => "How the body is laid out when a document opens.",
        Text::SettingsDefaultTranslation => "Default translation view",
        Text::SettingsDefaultTranslationDesc => "How source and translation are arranged.",
        Text::SettingsBodyWidth => "Text width",
        Text::SettingsBodyWidthDesc => {
            "Applies to single-column views (preview, translation, source); split view is unaffected."
        }
        Text::BodyWidthStandard => "Standard",
        Text::BodyWidthWide => "Wide",
        Text::BodyWidthFull => "Full width",
        Text::SettingsBaseUrl => "Endpoint",
        Text::SettingsBaseUrlDesc => {
            "Root URL of an OpenAI-compatible API; DeepSeek uses https://api.deepseek.com (no /v1)."
        }
        Text::SettingsModel => "Model",
        Text::SettingsApiKey => "API key",
        Text::SettingsApiKeyDesc => {
            "Stored only in the local config directory; use the button to show or hide it."
        }
        Text::SettingsDisableReasoning => "Disable reasoning",
        Text::SettingsDisableReasoningDesc => {
            "Models like DeepSeek reason by default, which translation does not need; leave off for services that reject the parameter."
        }
        Text::SettingsProviderSaved => "Translation engine updated",
        Text::SettingsProviderEnvOverride => {
            "Settings saved, but the {names} environment variables take precedence over the config file"
        }
        Text::SettingsProviderInvalid => {
            "Translation engine settings are invalid, still using the previous ones: {error}"
        }
        Text::SettingsProviderMock => "The demo engine (--mock-translator) is not rebuilt",
        Text::SettingsLibraryDesc => {
            "Folders listed in the sidebar; removing one syncs the sidebar."
        }
        Text::SettingsLibraryEmpty => "No folders added yet.",
        Text::SettingsRemoveFolder => "Remove",
        Text::SettingsShortcutsDesc => "Keys come from the bindings actually in effect.",
        Text::SettingsAboutVersion => "Version",
        Text::SettingsAboutLicense => "License",
        Text::SettingsAboutLicenseValue => "All rights reserved (see LICENSE in the repo)",
        Text::SettingsAboutDescription => {
            "A desktop reader that translates foreign Markdown documents into Chinese."
        }
        Text::SettingsRailGlass => "Sidebar glass",
        Text::SettingsRailGlassDesc => {
            "The sidebar uses a translucent fill and a hairline border (true background blur is unavailable); turn off for a solid fill."
        }
        Text::SettingsRailOpacity => "Sidebar opacity",
        Text::SettingsRailOpacityDesc => {
            "Adjust the sidebar fill opacity from 40% to 100%; ineffective when glass is off."
        }
        Text::SettingsHelp => "Details",
        Text::SettingsSearchPlaceholder => "Search options",
    }
}
