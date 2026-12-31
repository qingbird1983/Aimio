//! 所见即所得编辑页（解锁态，Phase-12 M4d）：
//! 显示层统一走基座 `typeset`/`scene`/`query` + `md_base::paint`（与阅读页一比一渲染，
//! 图片/网络图片/徽标/代码块/表格/callout/列表/公式/图表全部同一套外观）；
//! 本组只保留编辑能力覆盖层（基础文本类输入/选区/光标/IME/剪贴板/撤销/格式命令）。
//!
//! 第一轮编辑范围：段落/标题/列表项/引用正文（基础文本）与公式/图表源码框（保留现有
//! 「源码 + 渲染同显」态）；代码块/表格/callout/图片/HTML/frontmatter 等属性块只读显示，
//! 其编辑方式后期重新设计。

mod bar;
mod block_drag;
mod block_handle;
mod blocks;
mod bridge;
mod callout_bar;
mod clipboard;
mod command;
mod command_choices;
mod context_menu;
mod find;
mod hits;
mod inline_edit;
mod input;
mod input_source;
mod lang_bar;
mod links;
mod overlay;
mod panels;
mod popup_list;
mod selection_toolbar;
mod slash_menu;
#[cfg(test)]
mod tests;

use cpui::Ui;

use crate::app::App;

pub(crate) use bridge::{poll_offscreen_unlock, poll_session};
mod state;
pub(crate) use state::{RichEditorState, source_card_editable};

impl RichEditorState {
    /// 重建无障碍值缓存（超限截断口径与原每帧计算一致；审计 27·13）。
    pub(crate) fn rebuild_aria_value(&mut self) {
        let text = self.synced_text.as_str();
        self.aria_value = if text.len() <= 256 * 1024 {
            text.into()
        } else {
            let mut end = 64 * 1024;
            while end > 0 && !text.is_char_boundary(end) {
                end -= 1;
            }
            text[..end].into()
        };
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// 离开文档正文页：释放编辑会话工作集与覆盖层状态，但保留唯一活文档 `RichDoc`
    /// （预览页直接消费它，返回时按当前视口懒重排回填；Q-211 设计「保留解析后的文档模型」）。
    /// 在途编辑会话导入随之作废；返回解锁编辑页按 `synced_text` 失配重导入。
    pub(crate) fn release_document_page(&mut self) {
        let editor = self.editor.take();
        let live_prefix = self.live_prefix;
        *self = Self::default();
        if let Some(mut editor) = editor {
            editor.release_editing_session();
            self.editor = Some(editor);
            self.live_prefix = live_prefix;
        }
    }

    /// 重新导入/切换文档后清掉输入态（光标闪烁/拖选/预编辑/滚动跟随）。
    pub(crate) fn focus_reset(&mut self) {
        self.focused = false;
        self.dragging = None;
        self.drag_origin = None;
        self.preferred_x = None;
        self.follow = false;
        self.last_preedit.clear();
        self.refocus = false;
        self.remote_watch.clear();
        self.find = Default::default();
        self.link_edit = None;
        self.math_edit = None;
        self.lang_edit = None;
        self.callout_edit = None;
        self.toolbar = Default::default();
        self.slash = None;
        self.menu_clipboard = None;
        self.menu_expand = None;
        self.menu_code = None;
        self.menu_object = None;
        self.menu_table = None;
        self.menu_callout = None;
        self.block_handle = Default::default();
        self.laid = None;
        self.last_origin = None;
        self.unwrapped.clear();
        self.code_collapsed.clear();
        self.frontmatter_open.clear();
        self.callout_toggled.clear();
        self.copied.clear();
        self.hover = None;
        self.lang_hover = None;
        self.hover_media = None;
        self.action_hover = None;
        self.source_focus = None;
        self.source_drag_anchor = None;
        self.source_drag_origin = None;
        self.source_open = None;
        self.source_fading = None;
        self.source_media.clear();
        self.scroll_x.clear();
        if let Some(editor) = self.editor.as_mut() {
            editor.clear_pending();
        }
    }

    /// 失焦/离开编辑页/切布局时清 pending marks（文档与历史不动）。
    pub(crate) fn clear_pending(&mut self) {
        if let Some(editor) = self.editor.as_mut() {
            editor.clear_pending();
        }
    }

    /// 块手柄按住/拖拽手势进行中（候选按住或拖动中）：阻断选区/全局动作/右键菜单。
    pub(crate) fn block_drag_engaged(&self) -> bool {
        self.block_handle.drag.is_some()
    }

    /// 测试钩子（集成测试经 lib 门面调用，审计 40·10）：直接置位/清除块拖拽态，
    /// 供 bridge 拖拽闸等手势状态无法从外部手势注入的用例构造前置条件。
    pub(crate) fn set_block_drag(&mut self, engaged: bool) {
        self.block_handle.drag = engaged.then_some(super::richtext::block_drag::DragState {
            block: 0,
            start: (0.0, 0.0),
            active: true,
        });
    }

    /// 离开编辑页可见态：清焦点与 pending marks；重新进入恢复默认折叠。
    pub(crate) fn blur(&mut self) {
        self.focused = false;
        self.clear_pending();
        self.dragging = None;
        self.drag_origin = None;
        self.source_focus = None;
        self.source_drag_anchor = None;
        self.source_drag_origin = None;
        self.source_open = None;
        self.source_fading = None;
        self.source_media.clear();
        self.hover = None;
        self.hover_media = None;
        // 离开编辑页/失焦后不再观察远程图片：旧在途任务由 `RemoteImages::end_frame` 释放名额（审计 36 Should 16）。
        self.remote_watch.clear();
    }
}

mod render;
pub(crate) use render::render;

impl App {
    /// 格式快捷键入口（快捷键层调用；门控在 command 内）。
    pub(crate) fn rich_toggle_format(&mut self, mark: aimio_markdown::document::FormatMark) {
        command::toggle_format_shortcut(self, mark);
    }

    /// 链接快捷键入口（编辑页顶部链接面板）。
    pub(crate) fn rich_open_link(&mut self) {
        command::open_link_shortcut(self);
    }

    /// 块转换快捷键入口（默认未绑定；录制后由快捷键层调用）。
    pub(crate) fn rich_convert_block(&mut self, target: aimio_markdown::document::BlockTarget) {
        command::convert_block_shortcut(self, target);
    }

    /// 块上下移动快捷键入口（默认 Alt+↑/↓；录制后由快捷键层或编辑页输入调用）。
    pub(crate) fn rich_move_block(&mut self, dir: aimio_markdown::document::BlockMove) {
        command::move_block_shortcut(self, dir);
    }

    /// 复制当前顶层块 Markdown 快捷键入口（Q-205-A；默认未绑定）。
    pub(crate) fn rich_copy_block_markdown(&mut self, ui: &mut Ui<'_>) {
        command::copy_block_markdown_shortcut(self, ui);
    }

    /// 删除当前顶层块快捷键入口（Q-205-A；默认未绑定）。
    pub(crate) fn rich_delete_block(&mut self) {
        command::delete_block_shortcut(self);
    }
}
