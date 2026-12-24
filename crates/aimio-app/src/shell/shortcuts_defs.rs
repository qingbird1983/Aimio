//! 全局动作表与默认键位（短 actions! 宏 + DEFS 单一真源；设置页/快捷键层共用）。

cpui::actions! {
    /// Aimio-MD 的全局动作(动作 id 进配置 `shortcuts` 覆盖表)。
    pub enum Action {
        /// 保存当前文档(Ctrl+S)。
        Save = "save",
        /// 另存为(Ctrl+Shift+S)。
        SaveAs = "save-as",
        /// 打开文件(Ctrl+O)。
        OpenFile = "open-file",
        /// 新建文档(Ctrl+N)。
        NewDocument = "new-document",
        /// 添加工作区文件夹(Ctrl+Shift+O)。
        AddFolder = "add-folder",
        /// 加粗选区(Ctrl+B;编辑器)。
        Bold = "bold",
        /// 斜体选区(Ctrl+I;编辑器)。
        Italic = "italic",
        /// 删除线选区(Ctrl+Shift+X;编辑器)。
        Strikethrough = "strikethrough",
        /// 高亮选区(Ctrl+Shift+H;编辑器)。
        Highlight = "highlight",
        /// 行内代码(`` Ctrl+` ``;编辑器)。
        InlineCode = "inline-code",
        /// 链接选区(Ctrl+K;编辑器)。
        Link = "link",
        /// 块转换:正文(默认未绑定;见下方 AltGr 说明)。
        BlockParagraph = "block-paragraph",
        /// 块转换:标题 1。
        BlockHeading1 = "block-heading-1",
        /// 块转换:标题 2。
        BlockHeading2 = "block-heading-2",
        /// 块转换:标题 3。
        BlockHeading3 = "block-heading-3",
        /// 块转换:标题 4。
        BlockHeading4 = "block-heading-4",
        /// 块转换:标题 5。
        BlockHeading5 = "block-heading-5",
        /// 块转换:标题 6。
        BlockHeading6 = "block-heading-6",
        /// 当前顶层块上移（Phase-20 M3;Alt+↑）。
        BlockMoveUp = "block-move-up",
        /// 当前顶层块下移（Phase-20 M3;Alt+↓）。
        BlockMoveDown = "block-move-down",
        /// 收起 / 展开侧栏(Ctrl+])。
        ToggleSidebar = "toggle-sidebar",
        /// 打开设置(Ctrl+,)。
        Settings = "settings",
        /// 快速打开(Phase-17;Ctrl+P)。
        QuickOpen = "quick-open",
        /// 源码布局(Ctrl+1)。
        LayoutSource = "layout-source",
        /// 分栏布局(Ctrl+2)。
        LayoutSplit = "layout-split",
        /// 预览布局(Ctrl+3)。
        LayoutPreview = "layout-preview",
        /// 翻译开关(Ctrl+T)。
        Translate = "translate",
        /// 译文视图(Ctrl+Shift+1)。
        TranslationReplace = "translation-replace",
        /// 对照视图(Ctrl+Shift+2)。
        TranslationSideBySide = "translation-side-by-side",
        /// 翻译选区(Ctrl+Shift+T;编辑器)。
        TranslateSelection = "translate-selection",
        /// 查找(Ctrl+F;编辑器)。
        Find = "find",
        /// 查找替换(Ctrl+H;编辑器)。
        Replace = "replace",
    }
}

/// 快捷键页的分组(顺序即展示顺序)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    App,
    Document,
    View,
    Translation,
}

impl Group {
    pub(crate) const ALL: [Self; 4] = [Self::App, Self::Document, Self::View, Self::Translation];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::App => "settings-shortcuts-app",
            Self::Document => "settings-shortcuts-document",
            Self::View => "settings-shortcuts-view",
            Self::Translation => "settings-shortcuts-translation",
        }
    }
}

/// 一条动作:配置键 / 界面名称 / 分组 / 默认键位 / 动作。
pub(crate) struct Def {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) group: Group,
    pub(crate) default: &'static str,
    pub(crate) action: Action,
}

/// 动作默认键位(DEFS;录制后按 `config.shortcuts` 覆盖)。
pub(crate) const DEFS: &[Def] = &[
    Def {
        id: "save",
        label: "menu-save",
        group: Group::Document,
        default: "mod-s",
        action: Action::Save,
    },
    Def {
        id: "save_as",
        label: "menu-save-as",
        group: Group::Document,
        default: "mod-shift-s",
        action: Action::SaveAs,
    },
    Def {
        id: "open_file",
        label: "menu-open-file",
        group: Group::Document,
        default: "mod-o",
        action: Action::OpenFile,
    },
    Def {
        id: "add_folder",
        label: "workspace-add-folder",
        group: Group::Document,
        default: "mod-shift-o",
        action: Action::AddFolder,
    },
    Def {
        id: "find",
        label: "settings-shortcut-find",
        group: Group::Document,
        default: "mod-f",
        action: Action::Find,
    },
    Def {
        id: "replace",
        label: "settings-shortcut-replace",
        group: Group::Document,
        default: "mod-h",
        action: Action::Replace,
    },
    Def {
        id: "bold",
        label: "settings-editor-selection-bold",
        group: Group::Document,
        default: "mod-b",
        action: Action::Bold,
    },
    Def {
        id: "italic",
        label: "settings-editor-selection-italic",
        group: Group::Document,
        default: "mod-i",
        action: Action::Italic,
    },
    Def {
        id: "strikethrough",
        label: "settings-editor-selection-strike",
        group: Group::Document,
        default: "mod-shift-d",
        action: Action::Strikethrough,
    },
    Def {
        id: "highlight",
        label: "settings-editor-selection-highlight",
        group: Group::Document,
        default: "mod-shift-h",
        action: Action::Highlight,
    },
    Def {
        id: "inline_code",
        label: "settings-editor-selection-code",
        group: Group::Document,
        default: "mod-`",
        action: Action::InlineCode,
    },
    Def {
        id: "link",
        label: "settings-editor-selection-link",
        group: Group::Document,
        default: "mod-k",
        action: Action::Link,
    },
    // 块转换快捷键默认留空(W1 核对): `mod-alt-0..6` 在 Windows 等于 Ctrl+Alt+0..6，
    // 与 AltGr 输入字符的修饰键组合冲突；留空由用户在设置页自行录制，菜单入口保留。
    Def {
        id: "block_paragraph",
        label: "settings-shortcut-block-paragraph",
        group: Group::Document,
        default: "",
        action: Action::BlockParagraph,
    },
    Def {
        id: "block_heading_1",
        label: "settings-shortcut-block-heading-1",
        group: Group::Document,
        default: "",
        action: Action::BlockHeading1,
    },
    Def {
        id: "block_heading_2",
        label: "settings-shortcut-block-heading-2",
        group: Group::Document,
        default: "",
        action: Action::BlockHeading2,
    },
    Def {
        id: "block_heading_3",
        label: "settings-shortcut-block-heading-3",
        group: Group::Document,
        default: "",
        action: Action::BlockHeading3,
    },
    Def {
        id: "block_heading_4",
        label: "settings-shortcut-block-heading-4",
        group: Group::Document,
        default: "",
        action: Action::BlockHeading4,
    },
    Def {
        id: "block_heading_5",
        label: "settings-shortcut-block-heading-5",
        group: Group::Document,
        default: "",
        action: Action::BlockHeading5,
    },
    Def {
        id: "block_heading_6",
        label: "settings-shortcut-block-heading-6",
        group: Group::Document,
        default: "",
        action: Action::BlockHeading6,
    },
    Def {
        id: "block_move_up",
        label: "settings-shortcut-block-move-up",
        group: Group::Document,
        default: "alt-up",
        action: Action::BlockMoveUp,
    },
    Def {
        id: "block_move_down",
        label: "settings-shortcut-block-move-down",
        group: Group::Document,
        default: "alt-down",
        action: Action::BlockMoveDown,
    },
    Def {
        id: "new_document",
        label: "workspace-new-document",
        group: Group::App,
        default: "mod-n",
        action: Action::NewDocument,
    },
    Def {
        id: "toggle_sidebar",
        label: "workspace-toggle-sidebar",
        group: Group::App,
        default: "mod-]",
        action: Action::ToggleSidebar,
    },
    Def {
        id: "settings",
        label: "workspace-settings",
        group: Group::App,
        default: "mod-,",
        action: Action::Settings,
    },
    Def {
        id: "quick_open",
        label: "menu-quick-open",
        group: Group::App,
        default: "mod-p",
        action: Action::QuickOpen,
    },
    Def {
        id: "layout_source",
        label: "menu-layout-source",
        group: Group::View,
        default: "mod-1",
        action: Action::LayoutSource,
    },
    Def {
        id: "layout_split",
        label: "menu-layout-split",
        group: Group::View,
        default: "mod-2",
        action: Action::LayoutSplit,
    },
    Def {
        id: "layout_preview",
        label: "menu-pane-preview",
        group: Group::View,
        default: "mod-3",
        action: Action::LayoutPreview,
    },
    Def {
        id: "translate",
        label: "menu-translate-all",
        group: Group::Translation,
        default: "mod-t",
        action: Action::Translate,
    },
    Def {
        id: "translation_replace",
        label: "menu-translation-view",
        group: Group::Translation,
        default: "mod-shift-1",
        action: Action::TranslationReplace,
    },
    Def {
        id: "translation_side_by_side",
        label: "menu-translation-side-by-side-short",
        group: Group::Translation,
        default: "mod-shift-2",
        action: Action::TranslationSideBySide,
    },
    Def {
        id: "translate_selection",
        label: "settings-translate-selection",
        group: Group::Translation,
        default: "mod-shift-t",
        action: Action::TranslateSelection,
    },
];
