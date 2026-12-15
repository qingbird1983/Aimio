use crate::Text;

pub(crate) fn text(text: Text) -> &'static str {
    match text {
        Text::PanePreview => "Preview",
        Text::LayoutSource => "Source",
        Text::LayoutSplit => "Split",
        Text::TranslateAll => "Translate",
        Text::CancelTranslate => "Cancel",
        Text::Save => "Save",
        Text::SaveAs => "Save as…",
        Text::OpenFile => "Open file…",
        Text::ExportTranslation => "Export translation",
        Text::ExportTo => "Export to…",

        Text::AddFolder => "Add folder",
        Text::Settings => "Settings",
        Text::ToggleSidebar => "Collapse / expand sidebar",
        Text::ScanTruncated => " (truncated)",
        Text::GalleryEmpty => "No Markdown documents in this folder",
        Text::GalleryItemCount => "{count} items",

        Text::StatusWords => "Words {count}",
        Text::StatusLines => "Lines {count}",

        Text::TranslationView => "Translation",
        Text::TranslationOff => "Show source",
        Text::TranslationSideBySideShort => "Side by side",
        Text::Outline => "Contents",
        Text::OutlineEmpty => "This document has no headings",
        Text::More => "More",
        Text::MenuPageWidth => "Document width",

        Text::TitleReadFailed => " (read failed)",
        Text::NoDocumentName => "No document",

        Text::Parsing => "Parsing…",
        Text::TranslateProgress => "Translating {done}/{total}",
        Text::TranslateProgressStreaming => "Translating {done}/{total} · {chars} chars this block",
        Text::RetryFailed => "Retry failed blocks",
        Text::ProviderUnconfigured => {
            "Provider not configured: {where}, or run with --mock-translator"
        }
        Text::ProviderWhereConfigFile => "set provider base_url / model / api_key in {path}",
        Text::ProviderWhereEnv => "set AIMIO_MD_API_KEY / AIMIO_MD_BASE_URL / AIMIO_MD_MODEL",
        Text::ConfigDirUnavailable => {
            "Config directory unavailable (no APPDATA / HOME), using built-in defaults"
        }
        Text::ConfigReadFailed => "Config read failed (using built-in defaults): {error}",
        Text::ConfigWriteFailed => "Config write failed: {error}",

        Text::EmptyTitle => "No document open",
        Text::EmptyHintOpen => "Open a Markdown file with `aimio <doc.md>`.",
        Text::EmptyHintSamples => {
            "No document at hand? Run `cargo xtask samples` to generate samples."
        }
        Text::ErrorHintEncoding => "Check that the path exists and the file is UTF-8 encoded text.",

        Text::NothingToTranslate => "Nothing to translate (everything is cached)",
        Text::Cancelling => "Cancelling…",
        Text::TranslateNeedsProvider => {
            "No translation model yet. Add a service in Settings › Models and pick a default model"
        }
        Text::CancelledKept => "Cancelled, kept {count} translated",
        Text::TranslateDone => "Translated {done}/{total}",
        Text::TranslateFinished => "Finished: {done} translated, {failed} failed",
        Text::CacheWriteFailed => "Cache write failed: {error}",
        Text::ClearCache => "Translation cache",
        Text::ClearCacheRowDesc => {
            "Delete all translated blocks; the current document returns to untranslated."
        }
        Text::ClearCacheButton => "Clear cache…",
        Text::ClearCacheTitle => "Clear translation cache?",
        Text::ClearCacheDesc => {
            "This deletes every document's translation cache; translated content must be translated again. Source and exported files are not touched."
        }
        Text::ClearCacheConfirm => "Clear",
        Text::ClearCacheDone => "Translation cache cleared",
        Text::ClearCacheFailed => "Failed to clear cache: {error}",
        Text::Exported => "Exported {path}",
        Text::ExportFailed => "Export failed: {error}",
        Text::ExportOverwriteTitle => "Overwrite export file?",
        Text::ExportOverwriteDescription => "“{name}” already exists. Exporting will overwrite it.",
        Text::ExportConfirm => "Overwrite",

        Text::CodeCopy => "Copy",
        Text::CodeCopied => "Copied",
        Text::CodeScroll => "Scroll horizontally",
        Text::CodeWrap => "Wrap lines",

        Text::MermaidUnsupportedDiagram => "Unsupported Mermaid diagram: {kind}",
        Text::MermaidParseFailed => "Mermaid parse failed: {reason}",
        Text::MermaidTooManyEdges => "Too many Mermaid edges",
        Text::ImageLoading => "Loading image…",
        Text::ImageLoadFailed => "Image failed to load: {reason}",
        Text::SvgUnsupported => "Unsupported SVG feature: {feature}",
        Text::LightboxClose => "Close image preview",
        Text::LightboxZoomIn => "Zoom in",
        Text::LightboxZoomOut => "Zoom out",
        Text::LightboxZoomReset => "Reset to 1x",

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
        Text::ErrUnsupported => {
            "This service does not support that operation (no /models endpoint)"
        }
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
        Text::SettingsShowStatusBar => "Show the status bar content",
        Text::SettingsShowStatusBarDesc => {
            "Word and line counts at the bottom of the reading area; the bar itself is always there, without a fill."
        }
        Text::StartupLastDocument => "Last document",
        Text::StartupLastWorkspace => "Last folders (no document)",
        Text::StartupEmpty => "Empty window",
        Text::SettingsTheme => "Theme",
        Text::SettingsThemeDesc => "Applies immediately and is saved to the config file.",
        Text::SettingsReduceMotion => "Reduce motion",
        Text::SettingsReduceMotionDesc => {
            "Turn off interface animations and transitions: sidebars, outline, gallery, and page transitions jump straight to their end state."
        }
        Text::ThemeOptionSystem => "System",
        Text::ThemeOptionLight => "Light",
        Text::ThemeOptionDark => "Dark",
        Text::SettingsDefaultLayout => "Default document layout",
        Text::SettingsDefaultLayoutDesc => "How the body is laid out when a document opens.",
        Text::SettingsDefaultTranslation => "Default translation view",
        Text::SettingsDefaultTranslationDesc => "How source and translation are arranged.",
        Text::SettingsConcurrency => "Concurrent segments",
        Text::SettingsConcurrencyDesc => {
            "Segments translated in parallel; higher is faster but may hit rate limits."
        }
        Text::SettingsConcurrencySerial => "Serial",
        Text::SettingsBodyWidth => "Text width",
        Text::SettingsBodyWidthDesc => {
            "Applies to single-column views (preview, translation, source); split view is unaffected."
        }
        Text::SettingsOutlineSide => "Contents dock",
        Text::SettingsOutlineSideDesc => {
            "Side the contents panel opens on; the ⇆ button switches it any time."
        }
        Text::OutlineSideLeft => "Left",
        Text::OutlineSideRight => "Right",
        Text::SettingsScrollSync => "Split-view scroll sync",
        Text::SettingsScrollSyncDesc => {
            "Keep the editor and the right pane (preview / translation) scrolling together."
        }
        Text::EditorSelectionBold => "Bold",
        Text::EditorSelectionCode => "Inline code",
        Text::EditorSelectionLink => "Insert link",
        Text::TranslateSelection => "Translate selection",
        Text::TranslateSelectionEmpty => "Select the text to translate first.",
        Text::TranslateSelectionDone => "Translation inserted.",
        Text::BodyWidthStandard => "Standard",
        Text::BodyWidthWide => "Wide",
        Text::BodyWidthFull => "Full width",
        Text::SettingsBaseUrl => "Endpoint",
        Text::SettingsProvider => "Provider",
        Text::ProviderDeepSeek => "DeepSeek",
        Text::ProviderOpenCodeGo => "OpenCode Go",
        Text::ProviderZhipuGlm => "Zhipu GLM",
        Text::ProviderCustom => "Custom",
        Text::FetchModels => "Fetch models",
        Text::FetchModelsEmpty => "The service returned no models",
        Text::FetchModelsFailed => "Failed to fetch models: {error}",
        Text::TestConnection => "Test connection",
        Text::TestConnectionOk => "Connected: {count} models, {ms} ms",
        Text::TestConnectionFailed => "Connection failed: {error}",
        Text::SettingsBaseUrlDesc => {
            "Root URL of an OpenAI-compatible API; DeepSeek uses https://api.deepseek.com (no /v1)."
        }
        Text::SettingsModel => "Model",
        Text::SettingsApiKey => "API key",
        Text::SettingsDisableReasoning => "Disable reasoning",
        Text::SettingsLibraryDesc => {
            "Folders listed in the sidebar; removing one syncs the sidebar."
        }
        Text::SettingsLibraryEmpty => "No folders added yet.",
        Text::SettingsRemoveFolder => "Remove",
        Text::SettingsAboutVersion => "Version",
        Text::SettingsAboutLicense => "License",
        Text::SettingsAboutLicenseValue => "All rights reserved (see LICENSE in the repo)",
        Text::SettingsModels => "Models",
        Text::SettingsNoProviders => "No providers yet",
        Text::SettingsNoProvidersDesc => {
            "Create a provider, add a key and fetch its models to start translating."
        }
        Text::SettingsProviderModelsCount => "{count} models",
        Text::SettingsProviderNoModels => "No models",
        Text::SettingsProviderEditorNew => "New provider",
        Text::SettingsProviderEditorEdit => "Edit provider",
        Text::SettingsProviderName => "Name",
        Text::SettingsProviderNameDesc => {
            "Tells this instance apart from others of the same provider; names must be unique."
        }
        Text::SettingsProviderNameTaken => "The name cannot be empty or already in use",
        Text::SettingsProtocol => "Protocol",
        Text::SettingsProtocolOpenAi => "OpenAI compatible",
        Text::SettingsProtocolOnly => "Only OpenAI-compatible APIs are supported for now",
        Text::SettingsProviderModels => "Models",
        Text::SettingsSelectAll => "Select all",
        Text::SettingsSelectNone => "Clear",
        Text::SettingsSelectedCount => "{selected} of {total} selected",
        Text::SettingsSearchModels => "Search model ID…",
        Text::SettingsAddModel => "Add",
        Text::SettingsAddModelPlaceholder => "Model ID",
        Text::SettingsRemoveModel => "Remove",
        Text::SettingsProviderUrlInvalid => "The endpoint must start with http:// or https://",
        Text::SettingsProviderKeyMissing => "Enter an API key first",
        Text::SettingsAddProvider => "Add service",
        Text::SettingsCatalogEmpty => "Catalog: models.dev · not updated",
        Text::SettingsCatalogLine => "Catalog: models.dev · {count} models",
        Text::SettingsCatalogToday => "updated today",
        Text::SettingsCatalogUpdated => "updated {days} days ago",
        Text::SettingsCatalogUpdate => "Update model catalog",
        Text::SettingsCatalogUpdating => "Updating…",
        Text::SettingsCatalogFailed => "Catalog update failed: {error}",
        Text::SettingsServiceModels => "Models from this service",
        Text::SettingsAddedModels => "Added models",
        Text::SettingsSearchAdded => "Search added models…",
        Text::SettingsContextWindow => "Context window",
        Text::SettingsMaxOutput => "Max output",
        Text::SettingsContextWindowShort => "ctx",
        Text::SettingsMaxOutputShort => "out",
        Text::SettingsReasoning => "Reasoning",
        Text::SettingsAttachments => "Attachments",
        Text::SettingsAttachmentImage => "Images",
        Text::SettingsAttachmentPdf => "PDF documents",
        Text::SettingsAttachmentAudio => "Audio",
        Text::SettingsAttachmentVideo => "Video",
        Text::SettingsAdvanced => "Advanced",
        Text::SettingsKeyEnv => "API key env var",
        Text::SettingsAddService => "Add service",
        Text::SettingsFilterServices => "Filter services",
        Text::SettingsApiKeySection => "Connect with an API key",
        Text::SettingsCustomEndpoint => "Custom endpoint",
        Text::SettingsTranslationService => "Translation service",
        Text::SettingsTranslationServiceDesc => {
            "Free services need no API key and are fine for quick reading; switch to a model when you need higher quality."
        }
        Text::SettingsModelsHint => {
            "Manage model providers here; choose which translation service to use on the Translation page."
        }
        Text::FreeSourceMicrosoft => "Microsoft Translator",
        Text::FreeSourceGoogle => "Google Translate",
        Text::SettingsEngineFree => "Free source",
        Text::SettingsEngineModel => "Model",
        Text::SettingsFreeSource => "Source",
        Text::SettingsFreeSourceDesc => "Built-in free services need no API key.",
        Text::SettingsTestFreeDesc => "Send a short sample to check the service.",
        Text::SettingsTesting => "Testing…",
        Text::TestFreeOk => "Passed: {text}",
        Text::SettingsGoModels => "Go to Models",
        Text::SettingsNoModelHint => {
            "No model provider is available yet. Add one on the Models page first."
        }
        Text::SettingsDisableThinkingDesc => {
            "Translation does not need reasoning; only services that support the parameter are affected."
        }
        Text::SettingsTestModelDesc => {
            "Send the current model a short sentence and check its reply."
        }
        Text::SettingsModelDesc => {
            "The model used for translation; switching affects later translations only."
        }
        Text::SettingsModelProviderDesc => "The model provider currently in use.",
        Text::MenuRefresh => "Refresh",
        Text::MenuNewDocument => "New Document",
        Text::MenuNewFolder => "New Folder",
        Text::MenuReveal => "Show in File Explorer",
        Text::MenuCopyPath => "Copy Path",
        Text::MenuRemoveWorkspace => "Remove from Sidebar",
        Text::MenuRename => "Rename",
        Text::MenuDuplicate => "Duplicate",
        Text::MenuMoveTo => "Move to…",
        Text::MenuDelete => "Delete",
        Text::MenuCancel => "Cancel",
        Text::RenamePlaceholder => "File name",
        Text::RenameEmpty => "The name cannot be empty.",
        Text::RenameInvalid => {
            "A name cannot contain < > : \" / \\ | ? * or end with a space or a dot."
        }
        Text::RenameExists => "A file or folder with that name already exists.",
        Text::RenameFailed => "Rename failed: {error}",
        Text::DeleteDescription => "Move “{name}” to the Recycle Bin?",
        Text::DeleteFolderDescription => "Move “{name}” and everything in it to the Recycle Bin?",
        Text::DeleteConfirm => "Move to Recycle Bin",
        Text::DeleteFailed => "Delete failed: {error}",
        Text::MoveFailed => "Move failed: {error}",
        Text::MoveExists => "The target folder already has an item with that name.",
        Text::MoveCrossDevice => {
            "Moving across drives is not supported yet; copy it to the other drive first."
        }
        Text::NewFailed => "Could not create: {error}",
        Text::DuplicateFailed => "Could not duplicate: {error}",
        Text::PathCopied => "Path copied.",
        Text::DeletedToTrash => "Moved to the Recycle Bin.",
        Text::UntitledDocument => "Untitled",
        Text::NewFolderDefault => "New Folder",
        Text::DuplicateSuffix => "Copy",
        Text::MenuNew => "New",
        Text::TooltipOutlineClose => "Hide Contents",
        Text::TooltipOutlineFlip => "Move Contents to the Other Side",
        Text::ShortcutRecording => "Press a new shortcut…",
        Text::ShortcutReset => "Restore Default",
        Text::ShortcutConflict => "{action} already uses this shortcut",
        Text::ShortcutNeedsModifier => "Include Ctrl, Alt, or Cmd",
        Text::SettingsShortcutsApp => "App & Window",
        Text::SettingsShortcutsDocument => "Document",
        Text::SettingsShortcutsView => "View",
        Text::SettingsShortcutsTranslation => "Translation",
        Text::SettingsShortcutsEmpty => "No matching shortcuts",
        Text::ShortcutSave => "Save document",
        Text::ShortcutAddFolder => "Add folder",
        Text::ShortcutToggleSidebar => "Toggle sidebar",
        Text::ShortcutFind => "Find",
        Text::ShortcutReplace => "Find and replace",
        Text::ShortcutBold => "Bold selection",
        Text::ShortcutInlineCode => "Inline code",
        Text::ShortcutLink => "Insert link",
        Text::Search => "Find",
        Text::SearchPrevious => "Previous match",
        Text::SearchNext => "Next match",
        Text::ReplaceWith => "Replace with",
        Text::ReplaceAll => "Replace all",
        Text::SettingsShortcutsSearch => "Search shortcuts",
        Text::SettingsGroupInterface => "Interface",
        Text::SettingsGroupDocument => "Document",
        Text::SettingsGroupTranslationEngine => "Translation Engine",
        Text::SettingsGroupTranslationGlobal => "Translation Global",
        // Q-062 / Q-063 in-app updates
        Text::SettingsGroupUpdates => "App Updates",
        Text::SettingsUpdateAutoCheck => "Check for updates on startup",
        Text::SettingsUpdateAutoCheckDesc => {
            "Sends one anonymous request to GitHub per launch; failures stay silent. Manual check remains available below."
        }
        Text::SettingsUpdateCheck => "Check for updates",
        Text::SettingsUpdateChecking => "Checking for updates…",
        Text::SettingsUpdateUpToDate => "You're up to date",
        Text::SettingsUpdateAvailable => "New version {version} available",
        Text::SettingsUpdateDownloadBtn => "Download v{version} installer",
        Text::SettingsUpdateDownloading => "Downloading… {received} / {total}",
        Text::SettingsUpdateInstallReady => "Installer ready ({size}) — install now",
        Text::SettingsUpdateInstallBtn => "Install now and restart",
        Text::SettingsUpdateInstalling => "Installer started; Aimio will exit…",
        Text::SettingsUpdateRetry => "Retry",
        Text::SettingsUpdateFailed => "Update check failed: {reason}",
        Text::SettingsUpdateSkipped => "Skipped v{version}; check again anytime in Settings",
        Text::SettingsUpdateDialogTitle => "New version v{version} available",
        Text::SettingsUpdateDialogCurrent => "Current version v{current}",
        Text::SettingsUpdateDialogNotes => "What's new",
        Text::SettingsUpdateInstallNow => "Update now",
        Text::SettingsUpdateSkipVersion => "Skip this version",
        Text::SettingsUpdateRemindLater => "Remind me later",
        Text::SettingsUpdateDownloadedReady => {
            "Download complete ({size}). Installing requires administrator permission and restarts Aimio."
        }
        Text::SettingsUpdateNoNotes => "No release notes for this update.",
        Text::SettingsUpdateNeverChecked => "Not checked yet",
        Text::SettingsUpdateCancelDownload => "Cancel download",
        Text::SettingsUpdateDirtyDoc => {
            "Unsaved changes detected. Save before installing the update."
        }
        // Q-064 global network proxy
        Text::SettingsGroupProxy => "Network Proxy",
        Text::SettingsProxyEnabled => "Use proxy",
        Text::SettingsProxyEnabledDesc => {
            "Used for app updates, translation, and model catalog fetches; local endpoints such as Ollama stay direct."
        }
        Text::SettingsProxyMode => "Proxy mode",
        Text::SettingsProxyModeDesc => {
            "Auto-detect a running local proxy, or enter a port / URL manually."
        }
        Text::SettingsProxyDetecting => "Detecting local proxy…",
        Text::SettingsProxyDetected => "Detected: {url} ({source})",
        Text::SettingsProxyNotFound => {
            "No running local proxy found. Start your proxy app and re-detect, or switch to manual."
        }
        Text::SettingsProxyRedetect => "Re-detect",
        Text::SettingsProxySourceSystem => "System proxy",
        Text::SettingsProxySourceEnv => "Environment",
        Text::SettingsProxySourceLocalPort => "Local port",
        Text::SettingsProxyAddress => "Proxy port or address",
        Text::SettingsProviderEdit => "Edit provider",
        Text::SettingsProxyAuto => "Auto-detect",
        Text::SettingsProxyManual => "Manual",
        Text::SettingsUpdateAuto => "Check updates on startup",
        Text::SettingsUpdateAutoDesc => {
            "Query GitHub Releases for new versions; you can still check manually."
        }
        Text::SettingsWidthStandard => "Standard",
        Text::SettingsWidthWide => "Wide",
        Text::SettingsWidthFull => "Full",
        Text::SettingsOpenHidesSidebar => "Hide sidebar when opening a document",
        Text::SettingsOpenHidesSidebarDesc => {
            "Collapse the sidebar when a single document is opened from the CLI or a dialog."
        }
        Text::SettingsProxyAddressPlaceholder => "7890 or http://127.0.0.1:7890",
        Text::SettingsProxyAddressResolved => "Effective URL: {url}",
        Text::SettingsProxyAddressEmpty => "Enter a port (e.g. 7890) or full URL (HTTP / SOCKS5).",
        Text::SettingsProxyAddressInvalid => {
            "Invalid proxy address. Enter a port number or http:// / socks5:// URL."
        }
        Text::SettingsProxyTest => "Test connection",
        Text::SettingsProxyTestButton => "Test",
        Text::SettingsProxyTesting => "Testing…",
        Text::SettingsProxyTestOk => "Reachable ({url})",
        Text::SettingsProxyTestFailed => "Connection failed: {error}",
    }
}
