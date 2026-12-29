//! 全局动作枚举与 id 映射（短 `actions!` 宏；动作元数据真源在 `aimio-actions` 的 `ACTIONS`）。

use cpui::Action as _;

cpui::actions! {
    /// Aimio 的全局动作（动作 id 进配置 `shortcuts` 覆盖表；与 `aimio-actions` 注册表一致）。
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
        /// 删除线选区(Ctrl+Shift+D;编辑器;注册表 `mod-shift-d` 是唯一真源)。
        Strikethrough = "strikethrough",
        /// 高亮选区(Ctrl+Shift+H;编辑器)。
        Highlight = "highlight",
        /// 行内代码(`` Ctrl+` ``;编辑器)。
        InlineCode = "inline-code",
        /// 链接选区(Ctrl+K;编辑器)。
        Link = "link",
        /// 块转换:正文(默认未绑定;见注册表说明)。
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
        /// 复制当前顶层块 Markdown（Q-205-A；默认未绑定，可录制）。
        BlockCopyMarkdown = "block-copy-markdown",
        /// 删除当前顶层块（Q-205-A；默认未绑定，可录制）。
        BlockDelete = "block-delete",
        /// 导出译文（Q-205-A；默认未绑定，可录制）。
        ExportTranslation = "export-translation",
        /// 导出到…（Q-205-A；默认未绑定，可录制）。
        ExportTo = "export-to",
        /// 收起 / 展开侧栏(Ctrl+])。
        ToggleSidebar = "toggle-sidebar",
        /// 打开设置(Ctrl+,)。
        Settings = "settings",
        /// 快速打开(Phase-17;Ctrl+P)。
        QuickOpen = "quick-open",
        /// 回到主页(默认未绑定;注册表 `nav-home`)。
        NavHome = "nav-home",
        /// 后退一步(默认未绑定;注册表 `nav-back`)。
        NavBack = "nav-back",
        /// 前进一步(默认未绑定;注册表 `nav-forward`)。
        NavForward = "nav-forward",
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

/// 按注册表 id 取 cpui keymap 用的动作句柄（id 与 `Action::name()` 一一对应）。
pub(crate) fn action_for(id: &str) -> Option<Action> {
    Action::all()
        .iter()
        .copied()
        .find(|action| action.name() == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_actions::ACTIONS;

    #[test]
    fn action_enum_matches_the_registry_one_to_one() {
        for action in Action::all() {
            assert!(
                aimio_actions::action(action.name()).is_some(),
                "enum action {} missing from registry",
                action.name()
            );
            assert_eq!(action_for(action.name()), Some(*action));
        }
        for spec in ACTIONS {
            let action = action_for(spec.id)
                .unwrap_or_else(|| panic!("registry action {} missing from enum", spec.id));
            assert_eq!(action.name(), spec.id);
        }
        assert_eq!(Action::all().len(), ACTIONS.len());
    }
}
