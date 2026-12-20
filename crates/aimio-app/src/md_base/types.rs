//! 统一 Markdown 基座的数据契约（Phase-12 W0 垂直切片，ADR-0014）。
//!
//! 设计见 `docs/design/specs/phase-12/00-unified-markdown-base.md` §2~§3。W0 只落地切片
//! 需要的核心类型；W1 补齐完整绘制项、链接/任务/脚注与跨块编辑几何，模式层接入前本组
//! 不改变任何现有运行路径。

use std::ops::Range;
use std::rc::Rc;

use aimio_richtext::{BlockId, DocPos};
use cpui::{Color, Font, IconName, Rect};

use crate::preview::math::MathBox;
use crate::preview::md_image::ImageContent;
use crate::preview::mermaid::DiagramLayout;
use crate::preview::typography::ReadingStyle;

/// 图片内容缓存（键 = URL + 解码像素上限）。
pub(crate) type LayoutImageCache =
    std::collections::HashMap<(String, u32), Option<Rc<ImageContent>>>;

/// 远程图片内容缓存（由阅读覆盖层在下载完成后注入，键 = URL）。
pub(crate) type LayoutRemoteCache = std::collections::HashMap<String, Rc<ImageContent>>;

/// 源码标记显隐：显示参数，不是编辑资格（整页所有块始终可编辑）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum MarkVisibility {
    /// 默认：外观=渲染结果（标记不占排版位置）。
    #[default]
    Hidden,
    /// 设置项「显示 Markdown 标记」打开：标记以次要色排入。
    Shown,
}

/// 模式相关的显示参数（加入排版缓存键）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct DisplayOptions {
    pub(crate) mark_visibility: MarkVisibility,
    /// 编辑覆盖层激活：复杂块沿用现有编辑显示态（源码框+预览等）。
    pub(crate) editing: bool,
    /// 缩略首屏行数预算（审计 16·8）：代码块/表格行上限；正文为 `None`。
    pub(crate) max_code_lines: Option<usize>,
    pub(crate) max_table_rows: Option<usize>,
}

/// 覆盖层交互状态（按顶层块记录；只影响对应块的排版变体与命中项）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct BlockUiState {
    /// 代码块横向滚动（不折行）态；默认折行。
    pub(crate) code_unwrapped: bool,
    /// 指针悬停在块上（代码/表格显示操作胶囊）。
    pub(crate) hovered: bool,
    /// 悬停的胶囊按钮（逐按钮悬停底色：代码折行/复制、表格复制）。
    pub(crate) hover_action: Option<ActionKind>,
    /// 复制成功反馈期内。
    pub(crate) copied: bool,
    /// frontmatter 展开态。
    pub(crate) frontmatter_open: bool,
    /// 横向滚动区偏移（逻辑像素整数）。
    pub(crate) scroll_x: i32,
}

/// 当前帧的交互状态表（覆盖层维护并传入基座，进入块级缓存键）。
#[derive(Clone, Debug, Default)]
pub(crate) struct UiState {
    pub(crate) blocks: std::collections::HashMap<BlockId, BlockUiState>,
}

impl UiState {
    pub(crate) fn of(&self, id: BlockId) -> BlockUiState {
        self.blocks.get(&id).copied().unwrap_or_default()
    }

    pub(crate) fn block_mut(&mut self, id: BlockId) -> &mut BlockUiState {
        self.blocks.entry(id).or_default()
    }
}

/// 块级操作命中类型（覆盖层按 `Item::Action` 的矩形放透明可访问按钮/处理指针）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ActionKind {
    CodeWrap,
    CodeCopy,
    FrontmatterToggle,
    TableCopy,
}

/// 排版条件键：任一项变化都需按块/整篇重排。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DisplayKey {
    pub(crate) width: f32,
    pub(crate) dark: bool,
    pub(crate) body_size_bits: u32,
    pub(crate) line_height_bits: u32,
    pub(crate) still: bool,
    pub(crate) strike: bool,
    pub(crate) options: DisplayOptions,
}

impl DisplayKey {
    pub(crate) fn new(width: f32, style: &ReadingStyle, options: DisplayOptions) -> Self {
        Self {
            width,
            dark: style.colors.is_dark,
            body_size_bits: style.typo.body.size.to_bits(),
            line_height_bits: style.typo.body.line_height.to_bits(),
            still: style.still,
            strike: style.strike,
            options,
        }
    }
}

/// 绘制项（坐标相对所在 `LaidBlock` 左上角）。基座产出、唯一绘制面消费。
#[derive(Clone)]
pub(crate) enum Item {
    /// 一段文字：`baseline_y` 为基线纵坐标。
    Text {
        x: f32,
        baseline_y: f32,
        text: String,
        font: Font,
        color: Color,
    },
    /// 圆角底色/线条。
    Fill {
        rect: Rect,
        color: Color,
        radius: f32,
    },
    /// 链接命中区（只记录范围，不绘制）；`label` 为链接显示文本（无障碍名）。
    /// `underline_y` 为下划线相对 `rect` 顶的偏移（悬停/聚焦时由覆盖层绘制）。
    Link {
        rect: Rect,
        url: String,
        label: String,
        underline_y: f32,
        thickness: f32,
        color: Color,
    },
    /// 公式盒（`preview::math` 布局结果；由基座绘制面调用其 Painter 绘制）。
    Math {
        math: Rc<MathBox>,
        x: f32,
        baseline_y: f32,
        /// 无障碍/墨迹界（行内为段落行盒，块公式为带上下留白的公式盒）。
        rect: Rect,
        /// 无障碍名（`formula: "…"` / 行内 `$…$`）。
        label: String,
    },
    /// Mermaid 图表布局（`preview::mermaid` 布局结果；由基座绘制面调用其 Painter 绘制）。
    Mermaid {
        layout: Rc<DiagramLayout>,
        x: f32,
        y: f32,
        /// 无障碍名（`mermaid: "…"`）。
        label: String,
    },
    /// 块级图片（已解码内容 + 显示矩形；位图绘制由 W2 图片绘制适配器接入）。
    Image {
        content: Rc<ImageContent>,
        rect: Rect,
        radius: f32,
        alt: String,
        /// 本地源文件路径（lightbox 放大时可按需解码高清）；远程/data URL 为 None。
        source: Option<std::path::PathBuf>,
    },
    /// 可按角圆角填充（表头/卡头）。
    FillCorners {
        rect: Rect,
        color: Color,
        corners: cpui::Corners,
    },
    /// 任务勾选框命中区（阅读/编辑覆盖层按模型事务切换勾选态）。
    Task {
        rect: Rect,
        checked: bool,
        block: BlockId,
        /// 原文 `[ ]`/`[x]` 标记的字节偏移（来源不可对应时为 `None`）。
        start: Option<usize>,
        /// 无障碍名（任务项文本）。
        label: String,
    },
    /// 任务勾选框外观（圆角方框：未完成细描边 / 已完成品牌蓝填充 + 白对勾）。
    Checkbox {
        rect: Rect,
        checked: bool,
        radius: f32,
        stroke: f32,
        tick: f32,
        checked_fill: Color,
        border: Color,
    },
    /// 矢量图标（callout 类型图标 / frontmatter 折叠箭头 / 胶囊按钮图标）。
    Icon {
        name: IconName,
        rect: Rect,
        color: Color,
    },
    /// 圆角描边（callout 卡片 / 表格外框 / 行内键帽）；`inside=true` 内描边（cpui 容器口径），
    /// `inside=false` 居中描边（预览 `inline_text` 口径）。
    Border {
        rect: Rect,
        color: Color,
        width: f32,
        radius: f32,
        inside: bool,
    },
    /// 空心圆点（无序二级列表 marker，`Painter::circle` 描边）。
    Ring {
        center: (f32, f32),
        radius: f32,
        width: f32,
        color: Color,
    },
    /// 原生界面图标（cpui `Painter::icon`，与预览 app 按钮/控件图标同画法）。
    NativeIcon {
        name: IconName,
        rect: Rect,
        color: Color,
    },
    /// 纯无障碍文本标注（语言胶囊/行号等非行内叶文本；不绘制、不拦截指针）。
    Label { rect: Rect, text: String },
    /// 纯无障碍图像标注（行内公式失败回退段落等；不绘制、不拦截指针）。
    A11yImage { rect: Rect, label: String },
    /// 块级操作命中区（只记录矩形与载荷，不绘制；chrome 按钮由覆盖层叠加）。
    Action {
        kind: ActionKind,
        rect: Rect,
        payload: String,
    },
}

impl std::fmt::Debug for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text {
                x,
                baseline_y,
                text,
                ..
            } => f
                .debug_struct("Text")
                .field("x", x)
                .field("baseline_y", baseline_y)
                .field("text", text)
                .finish(),
            Self::Fill { rect, .. } => f.debug_struct("Fill").field("rect", rect).finish(),
            Self::FillCorners { rect, .. } => {
                f.debug_struct("FillCorners").field("rect", rect).finish()
            }
            Self::Link {
                rect,
                url,
                underline_y,
                ..
            } => f
                .debug_struct("Link")
                .field("rect", rect)
                .field("url", url)
                .field("underline_y", underline_y)
                .finish(),
            Self::Math { x, baseline_y, .. } => f
                .debug_struct("Math")
                .field("x", x)
                .field("baseline_y", baseline_y)
                .finish(),
            Self::Mermaid { x, y, .. } => f
                .debug_struct("Mermaid")
                .field("x", x)
                .field("y", y)
                .finish(),
            Self::Image { rect, .. } => f.debug_struct("Image").field("rect", rect).finish(),
            Self::Task {
                rect,
                checked,
                start,
                ..
            } => f
                .debug_struct("Task")
                .field("rect", rect)
                .field("checked", checked)
                .field("start", start)
                .finish(),
            Self::Checkbox { rect, checked, .. } => f
                .debug_struct("Checkbox")
                .field("rect", rect)
                .field("checked", checked)
                .finish(),
            Self::Icon { name, rect, .. } => f
                .debug_struct("Icon")
                .field("name", name)
                .field("rect", rect)
                .finish(),
            Self::Border { rect, width, .. } => f
                .debug_struct("Border")
                .field("rect", rect)
                .field("width", width)
                .finish(),
            Self::Ring { center, radius, .. } => f
                .debug_struct("Ring")
                .field("center", center)
                .field("radius", radius)
                .finish(),
            Self::NativeIcon { name, rect, .. } => f
                .debug_struct("NativeIcon")
                .field("name", name)
                .field("rect", rect)
                .finish(),
            Self::Label { rect, text } => f
                .debug_struct("Label")
                .field("rect", rect)
                .field("text", text)
                .finish(),
            Self::A11yImage { rect, label } => f
                .debug_struct("A11yImage")
                .field("rect", rect)
                .field("label", label)
                .finish(),
            Self::Action { kind, rect, .. } => f
                .debug_struct("Action")
                .field("kind", kind)
                .field("rect", rect)
                .finish(),
        }
    }
}

/// 文字片段到统一模型的位置映射。
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ModelMap {
    /// 展示文字逐字节对应模型叶子文本（offset 为片段首字节在叶子文本的偏移）。
    Consecutive(DocPos),
    /// 合成展示文字（对象标签/公式/占位文字）整体指向一个模型位置。
    Anchor(DocPos),
    /// 无模型位置（纯装饰/占位文字）。
    Synthetic,
}

/// 行内样式片段（范围为 `LaidBlock.text` 的字节区间）。
#[derive(Clone, Debug)]
pub(crate) struct Span {
    pub(crate) range: Range<usize>,
    pub(crate) model: ModelMap,
    pub(crate) font: Font,
    pub(crate) color: Color,
    pub(crate) bg: Option<Color>,
    pub(crate) bg_radius: f32,
    /// 行内背景描边（`<kbd>` 键帽 1px 边框）。
    pub(crate) border: Option<(Color, f32)>,
    pub(crate) pad_x: f32,
    pub(crate) strike: bool,
    pub(crate) link: Option<String>,
    pub(crate) hidden: bool,
    pub(crate) shift: f32,
    pub(crate) own_baseline: f32,
    pub(crate) x_height: f32,
    /// 原子对象宽度（行内公式）：折行/命中按该宽度占位，不 measure 文本。
    pub(crate) atom_w: Option<f32>,
    /// 行内公式盒（绘制交由基座 `Item::Math`）。
    pub(crate) math: Option<Rc<MathBox>>,
    /// 行内公式无障碍名（`$tex$`）。
    pub(crate) math_label: Option<String>,
}

/// 一行排版结果（范围为 `LaidBlock.text` 的字节区间）。
#[derive(Clone, Debug)]
pub(crate) struct LaidLine {
    pub(crate) range: Range<usize>,
    /// 行左缘（块内 x）。
    pub(crate) left: f32,
    /// 行盒顶（块内 y）。
    pub(crate) top: f32,
    pub(crate) line_h: f32,
    /// 基线（块内 y）。
    pub(crate) baseline_y: f32,
}

/// 横向滚动区（宽表/不折行代码）；W1 完整接入。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ScrollRegion {
    pub(crate) rect: Rect,
    pub(crate) content_w: f32,
}

/// 一个行内文本叶（段落/标题/列表项/单元格/代码行/HTML 片段等）的框与文本：
/// 供覆盖层按叶声明无障碍 Label 与后续编辑定位，不参与绘制。
#[derive(Clone, Debug)]
pub(crate) struct LeafBox {
    pub(crate) text: String,
    /// 块内坐标（行包围盒）。
    pub(crate) rect: Rect,
    /// 在 `LaidBlock.text` 中的字节区间。
    pub(crate) range: Range<usize>,
}

/// 一个顶层块（方框）的排版结果。
#[derive(Clone, Debug)]
pub(crate) struct LaidBlock {
    /// 顶层块 ID（`Sorted` 对应 `RichDoc.blocks` 的可见块 ID）。
    pub(crate) id: BlockId,
    pub(crate) height: f32,
    pub(crate) items: Vec<Item>,
    /// 块内可选中文字（容器/表格各叶以换行衔接）；范围为 `spans`/`lines` 的坐标系。
    pub(crate) text: String,
    pub(crate) spans: Vec<Span>,
    pub(crate) lines: Vec<LaidLine>,
    pub(crate) leaves: Vec<LeafBox>,
    pub(crate) anchors: Vec<(String, f32)>,
    pub(crate) scrolls: Vec<ScrollRegion>,
}

/// 整页方框流：内容坐标从 0 起（页边留白由容器负责）。
#[derive(Clone, Debug)]
pub(crate) struct LaidDoc {
    pub(crate) blocks: Vec<Rc<LaidBlock>>,
    /// 各块上缘（内容坐标，已含块间距）。
    pub(crate) tops: Vec<f32>,
    /// 可见块 → `RichDoc.blocks` 顶层索引（跳过 Definition 块）。
    pub(crate) sources: Vec<usize>,
    /// 该块当前是否为离屏估算占位（未实排）。
    pub(crate) estimated: Vec<bool>,
    pub(crate) total_height: f32,
    pub(crate) key: DisplayKey,
}

impl LaidDoc {
    /// 第 `index` 块在内容坐标中的矩形（宽 = 排版宽度）。
    pub(crate) fn block_rect(&self, index: usize) -> Option<Rect> {
        let block = self.blocks.get(index)?;
        let top = *self.tops.get(index)?;
        Some(Rect::new(0.0, top, self.key.width, block.height))
    }
}

/// 命中结果：块序、块内字节偏移与模型位置。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hit {
    pub(crate) block: usize,
    /// 块 `text` 内的字节偏移；点在块外文字区域时为 `None`。
    pub(crate) text_offset: Option<usize>,
    pub(crate) model: Option<DocPos>,
}
