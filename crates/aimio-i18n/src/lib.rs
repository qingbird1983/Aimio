//! 界面文案多语言（Q-008）。
//!
//! 零依赖、零 UI。类型安全的文案表：`Text` 枚举穷尽全部界面文案，
//! 每种语言一个穷尽 `match`——任何语言漏译都会在编译期报错，不需要运行时回退链。
//!
//! 带参数的文案在模板里写 `{name}` 占位符，由 [`fill`] 替换（语序由各语言自己决定）。

mod en;
mod zh;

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
    ExportTranslation,
    ExportTo,
    // 顶栏翻译分组：译文视图入口与呈现方式
    TranslationView,
    TranslationOff,
    TranslationSideBySideShort,
    Outline,
    OutlineEmpty,

    // 顶栏「更多」菜单（Q-021）
    More,
    MenuPageWidth,

    // 侧栏与工作区
    AddFolder,
    Settings,
    ToggleSidebar,
    // 工作区扫描达到条目上限后的截断标记（Q-083；拼在工作区根行名后）。
    ScanTruncated,
    GalleryEmpty,
    GalleryItemCount,

    // 阅读区状态栏
    StatusWords,
    StatusLines,

    // 窗口标题与文档名
    TitleReadFailed,
    NoDocumentName,

    // 顶栏提示（原状态栏内容，状态栏已移除）
    Parsing,
    TranslateProgress,
    TranslateProgressStreaming,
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
    ErrorHintEncoding,

    // 翻译过程提示
    NothingToTranslate,
    Cancelling,
    TranslateNeedsProvider,
    CancelledKept,
    TranslateDone,
    TranslateFinished,
    CacheWriteFailed,
    ClearCache,
    ClearCacheRowDesc,
    ClearCacheButton,
    ClearCacheTitle,
    ClearCacheDesc,
    ClearCacheConfirm,
    ClearCacheDone,
    ClearCacheFailed,
    Exported,
    ExportFailed,
    ExportOverwriteTitle,
    ExportOverwriteDescription,
    ExportConfirm,

    // 预览代码块标题栏
    CodeCopy,
    CodeCopied,
    CodeScroll,
    CodeWrap,

    // Mermaid / 图片占位文案（Phase-3 W3；占位符用 fill 填实）
    MermaidUnsupportedDiagram,
    MermaidParseFailed,
    MermaidTooManyEdges,
    ImageLoading,
    ImageLoadFailed,
    SvgUnsupported,

    // 图片 lightbox（Phase-3 W5）
    LightboxClose,
    LightboxZoomIn,
    LightboxZoomOut,
    LightboxZoomReset,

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
    ErrUnsupported,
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
    SettingsShowStatusBar,
    SettingsShowStatusBarDesc,
    StartupLastDocument,
    StartupLastWorkspace,
    StartupEmpty,
    SettingsTheme,
    SettingsThemeDesc,
    SettingsReduceMotion,
    SettingsReduceMotionDesc,
    ThemeOptionSystem,
    ThemeOptionLight,
    ThemeOptionDark,
    SettingsDefaultLayout,
    SettingsDefaultLayoutDesc,
    SettingsDefaultTranslation,
    SettingsDefaultTranslationDesc,
    SettingsConcurrency,
    SettingsConcurrencyDesc,
    SettingsConcurrencySerial,
    SettingsBodyWidth,
    SettingsBodyWidthDesc,
    BodyWidthStandard,
    BodyWidthWide,
    BodyWidthFull,
    SettingsOutlineSide,
    SettingsOutlineSideDesc,
    SettingsScrollSync,
    SettingsScrollSyncDesc,
    EditorSelectionBold,
    EditorSelectionCode,
    EditorSelectionLink,
    TranslateSelection,
    TranslateSelectionEmpty,
    TranslateSelectionDone,
    OutlineSideLeft,
    OutlineSideRight,
    SettingsBaseUrl,
    SettingsBaseUrlDesc,
    SettingsModel,
    SettingsApiKey,
    SettingsProvider,
    ProviderDeepSeek,
    ProviderOpenCodeGo,
    ProviderZhipuGlm,
    ProviderCustom,
    FetchModels,
    FetchModelsEmpty,
    FetchModelsFailed,
    TestConnection,
    TestConnectionOk,
    TestConnectionFailed,
    SettingsDisableReasoning,
    SettingsLibraryDesc,
    SettingsLibraryEmpty,
    SettingsRemoveFolder,
    SettingsAboutVersion,
    SettingsAboutLicense,
    SettingsAboutLicenseValue,
    // Q-038 模型商实例 / 默认模型
    SettingsModels,
    SettingsNoProviders,
    SettingsNoProvidersDesc,
    SettingsProviderModelsCount,
    SettingsProviderNoModels,
    SettingsProviderEditorNew,
    SettingsProviderEditorEdit,
    SettingsProviderName,
    SettingsProviderNameDesc,
    SettingsProviderNameTaken,
    SettingsProtocol,
    SettingsProtocolOpenAi,
    SettingsProtocolOnly,
    SettingsProviderModels,
    SettingsSelectAll,
    SettingsSelectNone,
    SettingsSelectedCount,
    SettingsSearchModels,
    SettingsAddModel,
    SettingsAddModelPlaceholder,
    SettingsRemoveModel,
    SettingsProviderUrlInvalid,
    SettingsProviderKeyMissing,
    SettingsAddProvider,
    SettingsCatalogEmpty,
    SettingsCatalogLine,
    SettingsCatalogToday,
    SettingsCatalogUpdated,
    SettingsCatalogUpdate,
    SettingsCatalogUpdating,
    SettingsCatalogFailed,
    SettingsServiceModels,
    SettingsAddedModels,
    SettingsSearchAdded,
    SettingsContextWindow,
    SettingsMaxOutput,
    SettingsContextWindowShort,
    SettingsMaxOutputShort,
    SettingsReasoning,
    SettingsAttachments,
    SettingsAttachmentImage,
    SettingsAttachmentPdf,
    SettingsAttachmentAudio,
    SettingsAttachmentVideo,
    SettingsAdvanced,
    SettingsKeyEnv,
    SettingsAddService,
    SettingsFilterServices,
    SettingsApiKeySection,
    SettingsCustomEndpoint,
    // Q-039 免费翻译源与「翻译服务」
    SettingsTranslationService,
    SettingsTranslationServiceDesc,
    SettingsModelsHint,
    FreeSourceMicrosoft,
    FreeSourceGoogle,
    SettingsEngineFree,
    SettingsEngineModel,
    SettingsFreeSource,
    SettingsFreeSourceDesc,
    SettingsTestFreeDesc,
    SettingsTesting,
    TestFreeOk,
    SettingsGoModels,
    SettingsNoModelHint,
    SettingsDisableThinkingDesc,
    SettingsTestModelDesc,
    SettingsModelDesc,
    SettingsModelProviderDesc,
    // Q-051 / Q-052 行与卡片的右键菜单 + 文件操作
    MenuRefresh,
    MenuNewDocument,
    MenuNewFolder,
    MenuReveal,
    MenuCopyPath,
    MenuRemoveWorkspace,
    MenuRename,
    MenuDuplicate,
    MenuMoveTo,
    MenuDelete,
    MenuCancel,
    RenamePlaceholder,
    RenameEmpty,
    RenameInvalid,
    RenameExists,
    RenameFailed,
    DeleteDescription,
    DeleteFolderDescription,
    DeleteConfirm,
    DeleteFailed,
    MoveFailed,
    MoveExists,
    MoveCrossDevice,
    NewFailed,
    DuplicateFailed,
    PathCopied,
    DeletedToTrash,
    UntitledDocument,
    NewFolderDefault,
    DuplicateSuffix,
    MenuNew,
    TooltipOutlineClose,
    TooltipOutlineFlip,
    ShortcutRecording,
    ShortcutReset,
    ShortcutConflict,
    ShortcutNeedsModifier,
    SettingsShortcutsApp,
    SettingsShortcutsDocument,
    SettingsShortcutsView,
    SettingsShortcutsTranslation,
    SettingsShortcutsEmpty,
    // 快捷键动作名(设置页 · 快捷键;录制与冲突提示共用)。
    ShortcutSave,
    ShortcutAddFolder,
    ShortcutToggleSidebar,
    ShortcutFind,
    ShortcutReplace,
    ShortcutBold,
    ShortcutInlineCode,
    ShortcutLink,
    // 查找面板:搜索框占位(Ctrl+F)。
    Search,
    // 查找面板:上一个命中。
    SearchPrevious,
    // 查找面板:下一个命中。
    SearchNext,
    // 替换框占位(Ctrl+H)。
    ReplaceWith,
    // 替换面板:全部替换。
    ReplaceAll,
    SettingsShortcutsSearch,
    SettingsGroupInterface,
    SettingsGroupDocument,
    SettingsGroupTranslationEngine,
    SettingsGroupTranslationGlobal,
    // Q-062 / Q-063 应用内更新（ADR-0012）
    SettingsGroupUpdates,
    SettingsUpdateAutoCheck,
    SettingsUpdateAutoCheckDesc,
    SettingsUpdateCheck,
    SettingsUpdateChecking,
    SettingsUpdateUpToDate,
    SettingsUpdateAvailable,
    SettingsUpdateDownloadBtn,
    SettingsUpdateDownloading,
    SettingsUpdateInstallReady,
    SettingsUpdateInstallBtn,
    SettingsUpdateInstalling,
    SettingsUpdateRetry,
    SettingsUpdateFailed,
    SettingsUpdateSkipped,
    SettingsUpdateDialogTitle,
    SettingsUpdateDialogCurrent,
    SettingsUpdateDialogNotes,
    SettingsUpdateInstallNow,
    SettingsUpdateSkipVersion,
    SettingsUpdateRemindLater,
    SettingsUpdateDownloadedReady,
    SettingsUpdateNoNotes,
    SettingsUpdateNeverChecked,
    SettingsUpdateCancelDownload,
    SettingsUpdateDirtyDoc,
    // Q-064 全局网络代理
    SettingsGroupProxy,
    SettingsProxyEnabled,
    SettingsProxyEnabledDesc,
    SettingsProxyMode,
    SettingsProxyModeDesc,
    SettingsProxyDetecting,
    SettingsProxyDetected,
    SettingsProxyNotFound,
    SettingsProxyRedetect,
    SettingsProxySourceSystem,
    SettingsProxySourceEnv,
    SettingsProxySourceLocalPort,
    SettingsProviderEdit,
    SettingsProxyAddress,
    SettingsProxyAuto,
    SettingsProxyManual,
    SettingsUpdateAuto,
    SettingsUpdateAutoDesc,
    SettingsWidthStandard,
    SettingsWidthWide,
    SettingsWidthFull,
    SettingsOpenHidesSidebar,
    SettingsOpenHidesSidebarDesc,
    SettingsProxyAddressPlaceholder,
    SettingsProxyAddressResolved,
    SettingsProxyAddressEmpty,
    SettingsProxyAddressInvalid,
    SettingsProxyTest,
    SettingsProxyTestButton,
    SettingsProxyTesting,
    SettingsProxyTestOk,
    SettingsProxyTestFailed,
}

/// 取文案。
pub fn tr(locale: Locale, text: Text) -> &'static str {
    match locale {
        Locale::ZhCn => zh::text(text),
        Locale::EnUs => en::text(text),
    }
}

/// 把模板里的 `{name}` 占位符替换成实参；模板里没有的占位符原样保留。
///
/// 对模板做**一次**扫描拼接：实参值原样写入输出，不会被后续实参再次替换
/// （顺序 `replace` 会让实参注入后面的占位符）。
pub fn fill(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            // 未闭合的 `{`：连花括号原样保留（与 [`placeholders`] 的语义一致）。
            out.push_str(&rest[start..]);
            break;
        };
        let name = &after[..end];
        match args.iter().find(|(known, _)| *known == name) {
            Some((_, value)) => out.push_str(value),
            // 未知占位符原样保留。
            None => out.push_str(&rest[start..start + end + 2]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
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
