//! 统一 Markdown 基座的数据契约（L3 `typeset`，零 UI）。
//!
//! 几何/颜色/字体用核心 `scene` 自有类型；媒体项（公式/图表/图片）经 `ports::MediaHandle`
//! 携带不透明句柄，绘制与覆盖层由 app 适配器还原（M2c `Item → Scene` 时收口）。

use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;

use crate::document::{BlockId, DocPos, PlacePath};
use crate::scene::{Color, Corners, FontSpec as Font, IconName, Rect};

use super::style::RenderStyle;

/// 源码标记显隐：显示参数，不是编辑资格（整页所有块始终可编辑）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkVisibility {
    /// 默认：外观=渲染结果（标记不占排版位置）。
    #[default]
    Hidden,
    /// 显式全显：标记以次要色排入（核心测试/特殊场景；编辑设置走 `Smart`）。
    Shown,
    /// 智能识别：默认按渲染外观，仅光标落处的元素显示标记（见 `BlockUiState.caret`）。
    Smart,
}

/// 模式相关的显示参数（加入排版缓存键）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DisplayOptions {
    pub mark_visibility: MarkVisibility,
    /// 编辑覆盖层激活：复杂块沿用现有编辑显示态（源码框+预览等）。
    pub editing: bool,
    /// 缩略首屏行数预算（审计 16·8）：代码块/表格行上限；正文为 `None`。
    pub max_code_lines: Option<usize>,
    pub max_table_rows: Option<usize>,
}

/// 覆盖层交互状态（按顶层块记录；只含影响排版变体的持久态）。
/// 悬停一律走 [`UiState`] 的瞬时字段，不进入排版缓存键。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct BlockUiState {
    /// 代码块横向滚动（不折行）态；默认折行。
    pub code_unwrapped: bool,
    /// 代码块折叠目标态（app 维护；折叠按钮图标/文案用）。
    pub code_collapsed: bool,
    /// 代码块折叠进度（0..=1000：0 完全展开、1000 完全折叠；中间值为统一 fold 动效帧）。
    pub code_folded: u16,
    /// 复制成功反馈期内。
    pub copied: bool,
    /// frontmatter 展开态。
    pub frontmatter_open: bool,
    /// callout 折叠态被用户切换过（XOR 文档 fold 标记 = 实际折叠；research 44·B1）。
    pub callout_toggled: bool,
    /// 横向滚动区偏移（逻辑像素整数）。
    pub scroll_x: i32,
    /// 智能标记显示：该顶层块内的光标位置（`MarkVisibility::Smart` 用；其它模式忽略）。
    pub caret: Option<DocPos>,
    /// 媒体块源码块展开进度（0..=1000 量化；0 折叠、1000 展开、中间值为动画帧）。
    pub source_reveal: u16,
    /// 源码卡当前展开目标：`None` = 块级源码（HTML 块）或唯一媒体槽（公式/图表/独占图片）；
    /// `Some(index)` = 第 `index` 个媒体槽源码（HTML 图片等）。影响排版内容，进缓存键。
    pub source_media: Option<u32>,
    /// 源码卡处于编辑激活态（光标在源码框内且编辑页聚焦 → 蓝色 1px 发丝焦点环）。
    pub source_active: bool,
}

impl BlockUiState {
    /// 块级 HTML 源码卡是否展开（仅 `block_source` 块有意义）。
    pub fn source_open_block(&self) -> bool {
        self.source_reveal > 0 && self.source_media.is_none()
    }

    /// 第 `media` 个媒体槽的源码卡是否展开：无块级源码的普通媒体块，`None` 视作第 0 槽。
    pub fn source_open_media(&self, media: usize, block_has_source: bool) -> bool {
        self.source_reveal > 0
            && match self.source_media {
                Some(index) => index as usize == media,
                None => !block_has_source && media == 0,
            }
    }
}

/// 当前帧的交互状态表（覆盖层维护并传入基座）；块表进入排版缓存键，
/// 悬停瞬时字段不进入缓存键（场景/覆盖层直接消费，悬停不触发重排）。
#[derive(Clone, Debug, Default)]
pub struct UiState {
    pub blocks: std::collections::HashMap<BlockId, BlockUiState>,
    /// 媒体悬停（瞬时交互层：不进入排版缓存键，场景/覆盖层直接消费）。
    pub media_hover: Option<(BlockId, u32)>,
    /// 媒体 chrome 按钮悬停（同上，不触发布局重排）。
    pub media_action_hover: Option<(BlockId, ActionKind)>,
    /// 块级悬停（代码块 / 表格 / frontmatter 显示操作胶囊；不入缓存键）。
    pub block_hover: Option<BlockId>,
    /// 块级 chrome 按钮悬停（逐按钮悬停底色；不入缓存键）。
    pub block_hover_action: Option<(BlockId, ActionKind)>,
    /// 代码块语言名悬停（悬停底色；不入缓存键）。
    pub lang_hover: Option<BlockId>,
    /// 预览模式隐藏表格右上悬停复制按钮（代码块 / Mermaid 复制保留）。阅读与编辑各用独立排版缓存，同缓存内不变。
    pub hide_table_copy: bool,
}

impl UiState {
    pub fn of(&self, id: BlockId) -> BlockUiState {
        self.blocks.get(&id).cloned().unwrap_or_default()
    }

    pub fn block_mut(&mut self, id: BlockId) -> &mut BlockUiState {
        self.blocks.entry(id).or_default()
    }
}

/// 块级操作命中类型（归属 L4 `scene`；此处重导出保持既有类型路径）。
pub use crate::scene::ActionKind;

/// 排版条件键：任一项变化都需按块/整篇重排。
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayKey {
    pub width: f32,
    pub dark: bool,
    pub body_size_bits: u32,
    pub line_height_bits: u32,
    /// 段落（块）间距（Phase-27）：影响块间 `before/after` 距离与整篇 tops。
    pub paragraph_gap_bits: u32,
    pub still: bool,
    pub strike: bool,
    pub options: DisplayOptions,
}

impl DisplayKey {
    pub fn new(width: f32, style: &RenderStyle, options: DisplayOptions) -> Self {
        Self {
            width,
            dark: style.colors.is_dark,
            body_size_bits: style.typo.body.size.to_bits(),
            line_height_bits: style.typo.body.line_height.to_bits(),
            paragraph_gap_bits: style.typo.block_gap.to_bits(),
            still: style.still,
            strike: style.strike,
            options,
        }
    }
}

/// 绘制项（坐标相对所在 `LaidBlock` 左上角）。基座产出、唯一绘制面消费。
#[derive(Clone)]
pub enum Item {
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
    Link {
        rect: Rect,
        url: String,
        label: String,
        underline_y: f32,
        thickness: f32,
        color: Color,
    },
    /// 公式盒矢量资产（核心公式引擎布局结果；坐标相对所在块）。
    Math {
        vector: Rc<crate::scene::VectorAsset>,
        x: f32,
        baseline_y: f32,
        /// 无障碍/墨迹界（行内为段落行盒，块公式为带上下留白的公式盒）。
        rect: Rect,
        /// 无障碍名（`formula: "…"` / 行内 `$…$`）。
        label: String,
        /// 行内公式模型锚点（块级公式为 `None`）。
        anchor: Option<DocPos>,
    },
    /// Mermaid 图表矢量资产（核心图表引擎布局结果）。
    Mermaid {
        vector: Rc<crate::scene::VectorAsset>,
        x: f32,
        y: f32,
        /// 无障碍名（`mermaid: "…"`）。
        label: String,
    },
    /// 块级图片（核心已解码内容 + 显示矩形）。
    Image {
        content: crate::media::image::ImageContent,
        rect: Rect,
        radius: f32,
        alt: String,
        /// 本地源文件路径（lightbox 放大时可按需解码高清）；远程/data URL 为 None。
        source: Option<PathBuf>,
        /// 行内图片模型锚点（HTML/表格/无源块为 `None`）。
        anchor: Option<DocPos>,
        /// 原始图片 URL（图集匹配/右键菜单/复制 Markdown；Q-245）。
        url: String,
        /// 原始 alt（可为空；`alt` 字段是无障碍回退名）。
        raw_alt: String,
        title: Option<String>,
        /// 包裹链接 URL（链接图片左键打开/右键「打开链接」；Q-245）。
        link: Option<String>,
    },
    /// 可按角圆角填充（表头/卡头）。
    FillCorners {
        rect: Rect,
        color: Color,
        corners: Corners,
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
    /// 语义矢量图标（callout 类型图标 / frontmatter 折叠箭头 / 胶囊按钮图标）。
    Icon {
        name: IconName,
        rect: Rect,
        color: Color,
    },
    /// 圆角描边；`inside=true` 内描边，`inside=false` 居中描边。
    Border {
        rect: Rect,
        color: Color,
        width: f32,
        radius: f32,
        inside: bool,
    },
    /// 空心圆点（无序二级列表 marker）。
    Ring {
        center: (f32, f32),
        radius: f32,
        width: f32,
        color: Color,
    },
    /// 原生界面图标（由 app 适配器按 `IconName` 绘制）。
    NativeIcon {
        name: IconName,
        rect: Rect,
        color: Color,
    },
    /// 纯无障碍文本标注（语言胶囊/行号等非行内叶文本；不绘制、不拦截指针）。
    Label { rect: Rect, text: String },
    /// 纯无障碍图像标注（行内公式失败回退段落等；不绘制、不拦截指针）。
    A11yImage {
        rect: Rect,
        label: String,
        /// 占位图片的模型锚点（编辑页点击打开图片/引用图面板）。
        anchor: Option<DocPos>,
    },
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
            Self::A11yImage { rect, label, .. } => f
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
pub enum ModelMap {
    /// 展示文字逐字节对应模型叶子文本（offset 为片段首字节在叶子文本的偏移）。
    Consecutive(DocPos),
    /// 合成展示文字（对象标签/公式/占位文字）整体指向一个模型位置。
    Anchor(DocPos),
    /// 无模型位置（纯装饰/占位文字）。
    Synthetic,
}

/// 行内样式片段（范围为 `LaidBlock.text` 的字节区间）。
#[derive(Clone, Debug)]
pub struct Span {
    pub range: Range<usize>,
    pub model: ModelMap,
    /// 该 span 在模型源文本中的字节长度（通常等于 `range.len()`；HTML 实体解码片段更长）。
    pub raw_len: usize,
    pub font: Font,
    pub color: Color,
    pub bg: Option<Color>,
    pub bg_radius: f32,
    /// 行内背景描边（`<kbd>` 键帽 1px 边框）。
    pub border: Option<(Color, f32)>,
    pub pad_x: f32,
    pub strike: bool,
    /// 下划线(`<u>`/`<ins>`;Q-241·T4)。
    pub underline: bool,
    pub link: Option<String>,
    pub hidden: bool,
    pub shift: f32,
    pub x_height: f32,
    /// 原子对象宽度（行内公式）：折行/命中按该宽度占位，不 measure 文本。
    pub atom_w: Option<f32>,
    /// 行内公式盒（绘制交由基座 `Item::Math`）。
    pub math: Option<Rc<crate::media::math::MathBox>>,
    /// 行内公式无障碍名（`$tex$`）。
    pub math_label: Option<String>,
}

/// 一行排版结果（范围为 `LaidBlock.text` 的字节区间）。
#[derive(Clone, Debug)]
pub struct LaidLine {
    pub range: Range<usize>,
    /// 行左缘（块内 x）。
    pub left: f32,
    /// 行盒顶（块内 y）。
    pub top: f32,
    pub line_h: f32,
    /// 基线（块内 y）。
    pub baseline_y: f32,
    /// 是否来自展开源码卡的 raw 行（编辑态 HTML 块仅源码卡行与表格文字行可落光标）。
    pub source_card: bool,
    /// 是否来自 HTML 表格单元格文字行（映射整块 raw，可直接落光标编辑）。
    pub html_table: bool,
}

/// 横向滚动区（宽表/不折行代码）。
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollRegion {
    pub rect: Rect,
    pub content_w: f32,
}

/// 一个行内文本叶（段落/标题/列表项/单元格/代码行/HTML 片段等）的框与文本：
/// 供覆盖层按叶声明无障碍 Label 与后续编辑定位，不参与绘制。
#[derive(Clone, Debug)]
pub struct LeafBox {
    pub text: String,
    /// 块内坐标（行包围盒）。
    pub rect: Rect,
    /// 在 `LaidBlock.text` 中的字节区间。
    pub range: Range<usize>,
}

/// 媒体类型（Phase-22 统一媒体域；所有语法入口最终都登记为同一 `MediaSlot`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Math,
    Mermaid,
    Image,
}

/// 链接图片 / 徽标的目标信息（写回只认 `DocPos` 指向的单个对象 / RawHtml run）。
/// `index` 为零基图序：同一 HTML 块 / 同一 RawHtml run 内的第几张 `<img>`（Markdown 图恒 0）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaLink {
    pub pos: DocPos,
    pub index: u32,
    pub name: String,
    pub url: String,
}

/// 媒体 chrome 的一个按钮（几何在排版期算好；显隐与悬停色由场景/覆盖层按瞬时状态决定）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediaButton {
    pub kind: ActionKind,
    pub rect: Rect,
}

/// 块级操作胶囊（代码折行/复制、表格复制、媒体源码卡头按钮）的排版事实：
/// 几何/文案/配色在排版期算好，悬停显隐与悬停底色由场景按瞬时 `UiState` 消费（不重排）。
#[derive(Clone, Debug, PartialEq)]
pub struct BlockChrome {
    pub kind: ActionKind,
    pub rect: Rect,
    pub radius: f32,
    pub icon: IconName,
    /// 图标绘制盒（块内坐标）。
    pub icon_rect: Rect,
    /// 胶囊文本；空 = 纯图标按钮。
    pub text: String,
    pub text_x: f32,
    pub baseline_y: f32,
    pub font: Font,
    /// 常态底色（`None` = 常态不画底色，仅悬停时按 `hover_fill` 画）。
    pub fill: Option<Color>,
    /// 悬停时替换底色（`None` = 保持 `fill`，如已折行 / 已复制反馈）。
    pub hover_fill: Option<Color>,
    pub ink: Color,
    /// 无需悬停即显示（已折行切换 / 复制反馈 / 源码卡内按钮/语言名）。
    pub visible: bool,
    /// 仅绘制/悬停高亮，不产生命中与无障碍按钮（语言名胶囊用；编辑态点击由 `Item::Action` 承担）。
    pub hover_only: bool,
    pub payload: String,
}

/// 代码家族卡片的悬停发丝焦点环（排版期存几何/配色，场景按 `block_hover` 发射）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoverRing {
    pub rect: Rect,
    pub radius: f32,
    pub color: Color,
}

/// 媒体块内一个媒体项的排版事实（悬停命中 / chrome / 源码卡 / 链接动作共用）。
#[derive(Clone, Debug, PartialEq)]
pub struct MediaSlot {
    pub kind: MediaKind,
    /// 媒体本体 rect（块内坐标）。
    pub rect: Rect,
    /// 焦点环 / 按钮组参照框（公式 / 图表为整列宽，图片为图片本体）。
    pub chrome_rect: Rect,
    /// 悬停命中盒（媒体本体 ∪ 焦点环 ∪ 按钮；排版期算好）。
    pub hit_rect: Rect,
    /// 焦点环外框与圆角（图片 / 徽标贴合媒体本体；公式 / 图表上下外扩 8z）。
    pub ring_rect: Rect,
    pub ring_radius: f32,
    /// 全部可用按钮（左→右：放大 / 源码 / 链接）。
    pub buttons: Vec<MediaButton>,
    pub zoomable: bool,
    pub source: Option<String>,
    pub source_editable: bool,
    pub source_path: Option<PlacePath>,
    /// 源码文本在模型块 raw 中的起始字节偏移（HTML `<img>` 标签源码映射回整块 raw；其余 0）。
    pub source_offset: usize,
    /// 源码卡所在内容列（x 与宽；媒体下方展开卡用）。
    pub source_x: f32,
    pub source_width: f32,
    /// 媒体网络链接（仅 http(s) 时登记）。
    pub link: Option<MediaLink>,
}

/// 一个顶层块（方框）的排版结果。
#[derive(Clone, Debug)]
pub struct LaidBlock {
    /// 顶层块 ID（`Sorted` 对应 `RichDoc.blocks` 的可见块 ID）。
    pub id: BlockId,
    pub height: f32,
    pub items: Vec<Item>,
    /// 本块全部媒体项（唯一媒体域登记表；顺序即块内媒体序号）。
    pub media: Vec<MediaSlot>,
    /// 本块是否有块级 HTML 源码卡（`source_media == None` 表示块级目标而非首个媒体槽）。
    pub block_source: bool,
    /// 块级悬停操作胶囊（代码折行/复制、表格复制、源码卡头按钮；悬停显隐由场景瞬时消费）。
    pub chrome: Vec<BlockChrome>,
    /// 代码 / Mermaid 卡片悬停蓝色发丝焦点环几何（场景按 `block_hover` 瞬时发射）。
    pub hover_ring: Option<HoverRing>,
    /// 块内可选中文字（容器/表格各叶以换行衔接）；范围为 `spans`/`lines` 的坐标系。
    pub text: String,
    pub spans: Vec<Span>,
    pub lines: Vec<LaidLine>,
    pub leaves: Vec<LeafBox>,
    pub anchors: Vec<(String, f32)>,
    pub scrolls: Vec<ScrollRegion>,
    /// 本块未就绪/失败媒体需求（L3 登记 → `Scene.media_requests`；app 仅转发）。
    pub media_requests: Vec<crate::semantic::MediaRequest>,
}

/// 整页方框流：内容坐标从 0 起（页边留白由容器负责）。
#[derive(Clone, Debug)]
pub struct LaidDoc {
    pub blocks: Vec<Rc<LaidBlock>>,
    /// 各块上缘（内容坐标，已含块间距）。
    pub tops: Vec<f32>,
    /// 可见块 → `RichDoc.blocks` 顶层索引（跳过 Definition 块）。
    pub sources: Vec<usize>,
    /// 该块当前是否为离屏估算占位（未实排）。
    pub estimated: Vec<bool>,
    pub total_height: f32,
    /// `LaidDoc::tops` 是各块上缘的内容坐标。
    pub key: DisplayKey,
}

impl LaidDoc {
    /// 块级 chrome（表外复制/源码图标等）超出内容列右缘的最大距离；
    /// 绘制画布据此向右扩宽，避免列外按钮被列宽裁剪。
    pub fn chrome_overhang(&self, column: f32) -> f32 {
        self.blocks
            .iter()
            .flat_map(|block| block.chrome.iter())
            .map(|chrome| chrome.rect.x + chrome.rect.width - column)
            .fold(0.0f32, f32::max)
    }
}

/// 命中结果：块序、块内字节偏移与模型位置。
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub block: usize,
    /// 块 `text` 内的字节偏移；点在块外文字区域时为 `None`。
    pub text_offset: Option<usize>,
    pub model: Option<DocPos>,
}
