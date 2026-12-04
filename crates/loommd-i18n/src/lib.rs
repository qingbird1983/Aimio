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
    // 顶栏：视图切换与动作
    PanePreview,
    PaneBoth,
    PaneTranslationOnly,
    PaneSourceOnly,
    TranslateAll,
    CancelTranslate,
    Save,
    ExportTranslation,
    ThemeLight,
    ThemeDark,
    FpsOn,
    FpsOff,

    // 侧栏与工作区
    AddFolder,
    AddFolderPrompt,
    Settings,
    SidebarEmptyTitle,
    SidebarEmptyHint,

    // 窗口标题与文档名
    TitleReadFailed,
    NoDocumentName,

    // 状态栏
    CharCount,
    LayoutHint,
    Unsaved,
    Parsing,
    TranslateProgress,
    TranslateFailures,
    ProviderUnconfigured,
    ProviderWhereConfigFile,
    ProviderWhereEnv,
    ConfigDirUnavailable,
    ConfigReadFailed,
    ConfigWriteFailed,
    ThemeNotSaved,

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
        Text::PaneBoth => "逐段对照",
        Text::PaneTranslationOnly => "仅译文",
        Text::PaneSourceOnly => "仅原文",
        Text::TranslateAll => "翻译全文",
        Text::CancelTranslate => "中断翻译",
        Text::Save => "保存",
        Text::ExportTranslation => "导出译文",
        Text::ThemeLight => "主题：亮",
        Text::ThemeDark => "主题：暗",
        Text::FpsOn => "性能 HUD：开",
        Text::FpsOff => "性能 HUD：关",

        Text::AddFolder => "添加文件夹",
        Text::AddFolderPrompt => "选择要添加的文件夹",
        Text::Settings => "设置",
        Text::SidebarEmptyTitle => "还没有文件夹",
        Text::SidebarEmptyHint => "点上方按钮添加一个，或按 Ctrl+Shift+O。",

        Text::TitleReadFailed => "（读取失败）",
        Text::NoDocumentName => "未打开文档",

        Text::CharCount => "{count} 字符",
        Text::LayoutHint => "左栏编辑 · 右栏预览 / 译文",
        Text::Unsaved => "未保存",
        Text::Parsing => "解析中…",
        Text::TranslateProgress => "翻译 {done}/{total}",
        Text::TranslateFailures => "{count} 段失败：{reason}",
        Text::ProviderUnconfigured => "未配置 provider：{where}，或用 --mock-translator 演示",
        Text::ProviderWhereConfigFile => "在 {path} 填入 provider 的 base_url / model / api_key",
        Text::ProviderWhereEnv => "设置 LOOMMD_API_KEY / LOOMMD_BASE_URL / LOOMMD_MODEL",
        Text::ConfigDirUnavailable => {
            "配置目录不可用（缺少 APPDATA / HOME 环境变量），已用内置默认值"
        }
        Text::ConfigReadFailed => "配置读取失败（已用内置默认值）：{error}",
        Text::ConfigWriteFailed => "配置写入失败：{error}",
        Text::ThemeNotSaved => "配置目录不可用，主题切换未保存",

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
    }
}

fn en(text: Text) -> &'static str {
    match text {
        Text::PanePreview => "Preview",
        Text::PaneBoth => "Side by side",
        Text::PaneTranslationOnly => "Translation only",
        Text::PaneSourceOnly => "Source only",
        Text::TranslateAll => "Translate all",
        Text::CancelTranslate => "Cancel",
        Text::Save => "Save",
        Text::ExportTranslation => "Export translation",
        Text::ThemeLight => "Theme: Light",
        Text::ThemeDark => "Theme: Dark",
        Text::FpsOn => "Perf HUD: On",
        Text::FpsOff => "Perf HUD: Off",

        Text::AddFolder => "Add folder",
        Text::AddFolderPrompt => "Select a folder to add",
        Text::Settings => "Settings",
        Text::SidebarEmptyTitle => "No folders yet",
        Text::SidebarEmptyHint => "Add one with the button above, or press Ctrl+Shift+O.",

        Text::TitleReadFailed => " (read failed)",
        Text::NoDocumentName => "No document",

        Text::CharCount => "{count} chars",
        Text::LayoutHint => "Edit on the left · preview / translation on the right",
        Text::Unsaved => "Unsaved",
        Text::Parsing => "Parsing…",
        Text::TranslateProgress => "Translating {done}/{total}",
        Text::TranslateFailures => "{count} failed: {reason}",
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
        Text::ThemeNotSaved => "Config directory unavailable, theme change not saved",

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
    }
}
