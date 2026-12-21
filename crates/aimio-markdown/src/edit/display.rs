//! 富文档 → 展示项（Phase-12 M4b，自 app `richtext/display*.rs` 迁入核心）。
//!
//! 块树摊平成可编辑叶/特殊展示块/标记/分隔线（文档序）；可编辑叶的 `(id, path)` 与
//! `DocPos` 一一对应。携带与预览对齐所需的顶层/嵌套元信息（顶层首项、引用层 ids、callout
//! 组、任务完成态、callout/脚注额外缩进）。`key` 为叶身份、`rev` 为内容/标记修订戳。

use std::collections::{HashMap, HashSet};

use crate::document::callout::{CalloutKind, parse_head};
use crate::document::meta::doc_meta;
use crate::document::{Align, BlockId, BlockKind, PlacePath, RichDoc, Run};
use crate::ports::Localizer;
use crate::typeset::callout::default_title_key;

use super::display_walk::{WalkCtx, empty_block, walk};
use super::stamp::stamp as stamp_item;

pub use crate::document::meta::ImageMeta;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DisplayKind {
    Paragraph,
    Heading(u8),
    Code,
    TableCell,
    /// 可编辑源码框（公式/HTML/图片/frontmatter 展开）：块内源码文本 + 预览区。
    Source(SourceKind),
    /// callout 头（不可编辑；text = 标题，类型在 `callout_kind`）。
    CalloutHead,
    /// 脚注定义头（不可编辑；text = 编号，`footnote_backlinks` 个 ↩）。
    FootnoteHead,
    /// frontmatter 折叠摘要行（不可编辑）。
    Frontmatter,
    Raw,
    ThematicBreak,
}

impl DisplayKind {
    pub fn is_source(self) -> bool {
        matches!(self, Self::Source(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceKind {
    Math,
    Image,
    Html,
    /// 展开为源码框编辑的 frontmatter（折叠态为 `DisplayKind::Frontmatter` 摘要行）。
    Frontmatter,
}

/// 表格单元格元信息（展示项与表格块 id 对应；用于网格布局/绘制与行列表项）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableCellMeta {
    pub row: usize,
    pub col: usize,
    pub cols: usize,
    pub align: Align,
    pub header: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Marker {
    Bullet {
        depth: usize,
    },
    Number {
        label: String,
        depth: usize,
    },
    Task {
        checked: bool,
        depth: usize,
        /// 任务列表项自身块 id（点击任务框切换用）。
        item: BlockId,
    },
}

/// 编辑显示态标记片段（Phase-12 M4c）：在模型字节偏移 `at` 之前插入的次要色标记文本；
/// 标记字符不进入模型文本/偏移（展示 `Synthetic`），仅当 `MarkVisibility::Shown` 时排入。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MarkupPiece {
    pub at: usize,
    pub text: String,
}

#[derive(Clone)]
pub struct DisplayBlock {
    /// 顶层块 id（与 `DocPos.block` 对齐；空文档虚拟段为 0）。
    pub id: BlockId,
    /// 该展示项所属模型块自身 id（嵌套源码框/表格/代码操作按它定位；顶层块同 `id`）。
    pub own_id: BlockId,
    pub path: PlacePath,
    pub kind: DisplayKind,
    pub text: String,
    pub runs: Vec<Run>,
    pub editable: bool,
    pub quote_depth: usize,
    pub list_depth: usize,
    pub marker: Option<Marker>,
    /// 表格单元格元信息（仅 `DisplayKind::TableCell`）。
    pub table: Option<TableCellMeta>,
    /// 独占段落图片（仅 `DisplayKind::Paragraph`；以真实位图/矢量块显示）。
    pub image: Option<ImageMeta>,
    /// 代码块围栏语言（仅 `DisplayKind::Code`；含 `mermaid`）。
    pub code_lang: Option<String>,
    /// 该展示项是其顶层块的第一个展示项（块外间距只在顶层首项之间计算）。
    pub top_first: bool,
    /// 顶层块是文档第 0 个块（首块 H1 用页面标题规格）。
    pub first_doc: bool,
    /// 属于已勾选任务项（文字 `task_done` 色 + 删除线）。
    pub task_done: bool,
    /// callout 组 id（头与正文子块；对齐 callout 卡片）。
    pub callout: Option<BlockId>,
    /// callout 组最后一个展示项。
    pub callout_last: bool,
    /// callout 类型（仅 `CalloutHead`）。
    pub callout_kind: Option<CalloutKind>,
    /// 额外左/右缩进（z 倍数）：callout 48/16、脚注定义正文 36/0。
    pub extra_left: f32,
    pub extra_right: f32,
    /// 外层普通引用块 id（外层→内层；竖线按容器画，含引用内子块）。
    pub quotes: Vec<BlockId>,
    /// 脚注定义 `↩` 回链数量（仅 `FootnoteHead`）。
    pub footnote_backlinks: usize,
    /// 文档脚注编号表（含脚注引用对象的块才持有；用于显示上标编号）。
    pub footnote_refs: HashMap<String, u32>,
    /// 布局缓存键（叶身份：id + path）。
    pub key: u64,
    /// 内容修订哈希（内容/marks/标记变化才重排）。
    pub rev: u64,
    /// 编辑显示态规范标记片段（由块类型/runs 合成；隐藏态不参与排版）。
    pub markup: Vec<MarkupPiece>,
}

/// 展示项修订戳：`key`（叶身份）与 `rev`（内容/标记/元信息哈希）。
pub fn stamp(item: &mut DisplayBlock) {
    stamp_item(item);
}

/// Callout 头行（`[!NOTE] 可选标题`）→ 类型与显示标题（缺省类型名走 `Localizer` 文案键）。
pub fn callout_meta(raw: &str, localizer: &dyn Localizer) -> (CalloutKind, String) {
    match parse_head(raw) {
        Some((kind, title)) => (
            kind,
            title.unwrap_or_else(|| localizer.text(default_title_key(kind))),
        ),
        None => (CalloutKind::Note, raw.trim().to_owned()),
    }
}

pub fn collect_display(
    doc: &RichDoc,
    expanded: &HashSet<BlockId>,
    localizer: &dyn Localizer,
) -> Vec<DisplayBlock> {
    let mut out = Vec::new();
    if doc.blocks.is_empty() {
        let mut blank = empty_block(DisplayKind::Paragraph, 0, PlacePath::Text, true);
        blank.top_first = true;
        blank.first_doc = true;
        stamp_item(&mut blank);
        out.push(blank);
        return out;
    }
    let meta = doc_meta(doc);
    for (top_index, block) in doc.blocks.iter().enumerate() {
        if matches!(block.kind, BlockKind::Definition { .. }) {
            continue;
        }
        let before = out.len();
        let ctx = WalkCtx::default();
        walk(
            block,
            block.id,
            &mut Vec::new(),
            ctx,
            &meta,
            &mut out,
            expanded,
            localizer,
        );
        if out.len() > before {
            out[before].top_first = true;
            out[before].first_doc = top_index == 0;
        }
    }
    for item in &mut out {
        item.markup = super::markup::build(item);
    }
    out
}
