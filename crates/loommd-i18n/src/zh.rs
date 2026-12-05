use crate::Text;

pub(crate) fn text(text: Text) -> &'static str {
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
        Text::ClearCache => "译文缓存",
        Text::ClearCacheRowDesc => "删除所有已译段落；当前文档会回到未翻译状态。",
        Text::ClearCacheButton => "清除缓存…",
        Text::ClearCacheTitle => "清除译文缓存？",
        Text::ClearCacheDesc => {
            "将删除所有文档的译文缓存，已翻译的内容需要重新翻译。原文与导出文件不受影响。"
        }
        Text::ClearCacheConfirm => "清除",
        Text::ClearCacheDone => "已清除译文缓存",
        Text::ClearCacheFailed => "清除缓存失败：{error}",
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
        Text::ErrUnsupported => "当前服务不支持该操作（没有 /models 接口）",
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
        Text::SettingsProvider => "模型商",
        Text::SettingsProviderDesc => "选择后自动填入地址与默认模型，仍可手改",
        Text::ProviderDeepSeek => "DeepSeek",
        Text::ProviderOpenCodeGo => "OpenCode Go",
        Text::ProviderZhipuGlm => "智谱 GLM",
        Text::ProviderCustom => "自定义",
        Text::FetchModels => "拉取模型",
        Text::FetchModelsDesc => "从服务端 /models 读取可用模型，成功后填入第一个",
        Text::FetchModelsDone => "已获取 {count} 个模型，已填入 {model}",
        Text::FetchModelsEmpty => "服务端没有返回可用模型",
        Text::FetchModelsFailed => "拉取模型失败：{error}",
        Text::SettingsModelList => "可用模型",
        Text::SettingsModelListDesc => "从拉取结果中选一个填入上面的模型框",
        Text::TestConnection => "测试连接",
        Text::TestConnectionOk => "连接正常：{count} 个模型，{ms} ms",
        Text::TestConnectionFailed => "连接失败：{error}",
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
