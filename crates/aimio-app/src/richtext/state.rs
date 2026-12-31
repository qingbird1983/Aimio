//! 编辑页会话状态（Phase-22 自 `richtext/mod.rs` 拆出守单文件上限）。

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use aimio_markdown::document::{BlockId, BlockKind, DocPos, RichDoc};

use super::{
    block_handle, callout_bar, context_menu, find, inline_edit, lang_bar, links, popup_list,
    selection_toolbar, slash_menu,
};

/// 富编辑会话状态（平铺在 `App.rich_editor`）。
#[derive(Default)]
pub(crate) struct RichEditorState {
    pub(crate) editor: Option<aimio_markdown::document::RichEditor>,
    /// 最近一次与 `App.editor` 同步时的投影文本（不一致 = 外部修改，重新导入清历史）。
    pub(crate) synced_text: String,
    /// 活文档目前来自首屏前缀解析，等待整篇解析升级为完整 `RichDoc`。
    pub(crate) live_prefix: bool,
    /// 长文档后台导入编辑会话：(发起时原文, 结果通道)；就绪前编辑页显示骨架不冻结 UI。
    pub(crate) pending: Option<(
        String,
        std::sync::mpsc::Receiver<Result<aimio_markdown::document::RichEditor, String>>,
    )>,
    /// 无障碍值缓存（审计 27·13）：随 `synced_text` 变化才重建，编辑页每帧只
    /// clone `Arc`（原子计数），不再每帧分配 + memcpy 最多 256KB 文本。
    pub(crate) aria_value: std::sync::Arc<str>,
    /// 基座排版/媒体缓存由 `App.base_reading` 唯一持有。
    /// 最近一帧基座排版结果（生产用于悬停命中，测试用于几何断言）。
    pub(crate) laid: Option<crate::md_base::LaidDoc>,
    /// 最近一帧编辑画布原点（窗口坐标，悬停命中用）。
    pub(crate) last_origin: Option<(f32, f32)>,
    /// 最近一帧基座场景命中区（仅测试消费；编辑页点击对象据此定位）。
    #[cfg(test)]
    pub(crate) scene_hits: Vec<aimio_markdown::scene::HitRegion>,
    /// 最近一帧编辑区视口矩形（仅测试消费：浮层贴视口右上、滚动时不动）。
    #[cfg(test)]
    pub(crate) view_rect: Option<cpui::Rect>,
    /// 交互态（M2a）：代码不折行 / frontmatter 展开 / 复制反馈时刻 / 悬停块 / 逐按钮悬停 /
    /// 横滚偏移 / 换文档归零标记。
    pub(crate) unwrapped: HashSet<BlockId>,
    pub(crate) code_collapsed: HashSet<BlockId>,
    pub(crate) frontmatter_open: HashSet<BlockId>,
    /// 用户点击过折叠切换的 callout（XOR 文档 fold 标记；research 44·B1）。
    pub(crate) callout_toggled: HashSet<BlockId>,
    pub(crate) copied: HashMap<BlockId, Duration>,
    pub(crate) hover: Option<BlockId>,
    pub(crate) lang_hover: Option<BlockId>,
    /// 当前悬停的块内媒体项序号（Phase-22；多徽标按单个徽标定位）。
    pub(crate) hover_media: Option<u32>,
    pub(crate) action_hover: Option<(BlockId, crate::md_base::ActionKind)>,
    /// 本会话展开源码的唯一块（整个编辑页最多一个源码框；默认 None = 全部折叠）。
    pub(crate) source_open: Option<BlockId>,
    /// 刚收起、仍要播收起动画的块（切换其它块时不设，保证不出现两个源码框）。
    pub(crate) source_fading: Option<BlockId>,
    /// 展开源码卡的目标（`None` = 块级源码/唯一媒体源码；`Some(i)` = 第 i 个媒体槽）；
    /// 收起后保留以覆盖收起动画帧。
    pub(crate) source_media: HashMap<BlockId, Option<u32>>,
    pub(crate) scroll_x: HashMap<BlockId, i32>,
    pub(crate) col_x: f32,
    pub(crate) col_w: f32,
    pub(crate) view_h: f32,
    pub(crate) focused: bool,
    pub(crate) dragging: Option<DocPos>,
    /// 按下时的指针位置：未实际移动（超过阈值）前不进入拖选，避免光标处标记显现导致
    /// 文本重排后把单击误判成拖选。
    pub(crate) drag_origin: Option<(f32, f32)>,
    pub(crate) preferred_x: Option<f32>,
    pub(crate) follow: bool,
    pub(crate) last_preedit: String,
    pub(crate) refocus: bool,
    /// 远程图片在途需求（按布局从上到下顺序；url + 解码像素宽）；就绪/失败后移除。
    pub(crate) remote_watch: Vec<(String, u32)>,
    pub(crate) find: find::FindEdit,
    /// 链接面板（顶部条）；与 `Ctrl+K` 共用核心 `link_context`。
    pub(crate) link_edit: Option<links::LinkEdit>,
    /// 行内公式浮层。
    pub(crate) math_edit: Option<inline_edit::MathEdit>,
    /// 代码块语言顶部条（右键菜单入口）。
    pub(crate) lang_edit: Option<lang_bar::LangEdit>,
    /// callout 头部编辑顶部条（点击 callout 头/右键入口）。
    pub(crate) callout_edit: Option<callout_bar::CalloutEdit>,
    /// 选区浮动工具栏状态（Esc 收起/转换下拉）。
    pub(crate) toolbar: selection_toolbar::ToolbarState,
    /// 斜杠命令菜单状态。
    pub(crate) slash: Option<slash_menu::SlashMenu>,
    /// 斜杠菜单的最近呈现快照（Q-204-A：关闭后按快照淡出）。
    pub(crate) slash_shown: Option<popup_list::Snapshot>,
    /// 斜杠菜单关闭淡出中的快照（Q-204-A）。
    pub(crate) slash_closing: Option<popup_list::Snapshot>,
    /// 右键菜单打开时缓存的剪贴板文本（仅菜单存活帧）。
    pub(crate) menu_clipboard: Option<String>,
    /// 右键菜单展开的转换/插入分组。
    pub(crate) menu_expand: Option<context_menu::MenuGroup>,
    /// 右键点中的只读/源码代码块（语言与复制项上下文）。
    pub(crate) menu_code: Option<BlockId>,
    /// 右键点中的行内对象锚点（编辑公式/图片项上下文）。
    pub(crate) menu_object: Option<DocPos>,
    /// 右键菜单打开时的表格单元格上下文（行列/对齐菜单项）。
    pub(crate) menu_table: Option<aimio_markdown::document::TableContext>,
    /// 右键菜单打开时的 callout 顶层块上下文。
    pub(crate) menu_callout: Option<BlockId>,
    /// 顶层块手柄与块菜单（Phase-20 M3）。
    pub(crate) block_handle: block_handle::BlockHandleState,
}

/// 编辑页内源码卡（Mermaid / 图片 / HTML 块级 raw / `<img>` 标签源码）都可编辑；
/// 块公式改走行内同款公式浮层（无源码卡）。仅返回该块是否登记了可编辑源码卡。
pub(crate) fn source_card_editable(doc: &RichDoc, block: BlockId, _target: Option<u32>) -> bool {
    let Some(source) = doc.find_block(block) else {
        return false;
    };
    match &source.kind {
        BlockKind::Image { .. }
        | BlockKind::HtmlBlock { .. }
        | BlockKind::Frontmatter { .. }
        | BlockKind::Raw { .. }
        | BlockKind::Definition { .. } => true,
        BlockKind::CodeBlock { lang } => lang
            .as_deref()
            .is_some_and(|language| language.eq_ignore_ascii_case("mermaid")),
        _ => false,
    }
}
