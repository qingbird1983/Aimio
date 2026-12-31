//! L4 出口场景自有类型（设备无关）：几何、颜色、字体规格、绘制原语、命中区、无障碍节点。
//!
//! 不依赖 cpui：app 的 `PaintBackend` 逐原语映射到 cpui 画布；M2 起由
//! `LaidDoc + 视口 + UiState` 生成 `Scene`。

pub use crate::semantic::image::AssetId;
use crate::semantic::image::MediaRequest;

pub use crate::semantic::Align;
pub mod build;
mod build_chrome;
mod build_hits;
mod build_items;
pub use build::build;

/// 块级操作命中类型（`Item::Action`/`HitPayload::Action` 与覆盖层交互状态共用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionKind {
    CodeWrap,
    CodeCopy,
    CodeFold,
    CodeZoom,
    CodeLanguage,
    FrontmatterToggle,
    TableCopy,
    /// callout 标题栏折叠切换（`-`/`+` 标记；阅读态生成，research 44·B1）。
    CalloutFold,
    CalloutEdit,
    MediaSourceToggle,
    MediaSourceClose,
    MediaSourceCopy,
    MediaZoom,
}

/// 逻辑像素坐标。
pub type Scalar = f32;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: Scalar,
    pub y: Scalar,
}

impl Point {
    pub const fn new(x: Scalar, y: Scalar) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: Scalar,
    pub y: Scalar,
    pub width: Scalar,
    pub height: Scalar,
}

impl Rect {
    pub const fn new(x: Scalar, y: Scalar, width: Scalar, height: Scalar) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> Scalar {
        self.x + self.width
    }

    pub fn bottom(&self) -> Scalar {
        self.y + self.height
    }

    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.x
            && point.x <= self.right()
            && point.y >= self.y
            && point.y <= self.bottom()
    }

    pub fn intersect(&self, other: Rect) -> Option<Rect> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
    }
}

/// 线性 RGBA（0.0~1.0）；自有类型，不引用任何 UI 框架颜色。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    /// 0xRRGGBB 不透明色（sRGB 分量 / 255，口径与 cpui `Color::hex` 一致）。
    pub const fn hex(rgb: u32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xff) as f32 / 255.0,
            g: ((rgb >> 8) & 0xff) as f32 / 255.0,
            b: (rgb & 0xff) as f32 / 255.0,
            a: 1.0,
        }
    }

    pub const fn alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }
}

/// 字体角色：只表达语义角色，字体族/回退由适配器映射。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontRole {
    Body,
    Heading(u8),
    Code,
    InlineCode,
    Kbd,
    Math,
    Caption,
    /// 文档 chrome 文本（行号、语言胶囊、按钮、公式 `\text` 等）：始终系统 UI 字体，不随文档字体。
    Ui,
    /// 默认等宽文本（公式/Mermaid 源码框、Definition）：始终系统等宽字体，不随代码字体。
    Source,
    /// 公式 KaTeX 字体栈角色（Phase-18；适配器映射到随包字体）。
    MathMain,
    MathItalic,
    MathBold,
    MathBoldItalic,
    MathDoubleStruck,
    MathScript,
    MathFraktur,
    MathTypewriter,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontSpec {
    pub role: FontRole,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
    pub monospace: bool,
    pub tabular_nums: bool,
}

impl FontSpec {
    pub fn new(role: FontRole, size: f32) -> Self {
        Self {
            role,
            size,
            weight: 400,
            italic: false,
            monospace: false,
            tabular_nums: false,
        }
    }

    /// 正文界面字体（等价旧 `Font::ui(size)`）。
    pub fn ui(size: f32) -> Self {
        Self::new(FontRole::Body, size)
    }

    /// 等宽字体（等价旧 `Font::mono(size)`；代码块与行内代码，跟随代码字体设置）。
    pub fn mono(size: f32) -> Self {
        Self {
            role: FontRole::Code,
            monospace: true,
            ..Self::new(FontRole::Code, size)
        }
    }

    /// 文档内界面/控件文本（行号、语言胶囊、按钮等）：不随文档字体。
    pub fn chrome(size: f32) -> Self {
        Self::new(FontRole::Ui, size)
    }

    /// 源码框等默认等宽文本：不随代码字体。
    pub fn source(size: f32) -> Self {
        Self {
            role: FontRole::Source,
            monospace: true,
            ..Self::new(FontRole::Source, size)
        }
    }

    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    pub fn tabular_nums(mut self) -> Self {
        self.tabular_nums = true;
        self
    }
}

/// 字体度量（同一 `TextEngine` 适配器测量/绘制共用）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FontMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
    pub x_height: f32,
    pub cap_height: f32,
    pub cell: f32,
}

/// 四角圆角半径（设备无关；app 映射到 cpui `Corners`）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Corners {
    pub const fn all(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }

    pub fn max(self) -> f32 {
        self.top_left
            .max(self.top_right)
            .max(self.bottom_right)
            .max(self.bottom_left)
    }
}

/// 语义图标名（核心只表达语义；app 映射到 cpui `IconName`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconName {
    ChevronDown,
    ChevronRight,
    ChevronUp,
    Check,
    Copy,
    ArrowLeftRight,
    Text,
    Info,
    Lightbulb,
    Alert,
    Warning,
    Stop,
    AngleBrackets,
    Expand,
    Close,
    Link,
}

/// 绘制原语。
#[derive(Clone, Debug, PartialEq)]
pub enum DrawOp {
    Text(TextOp),
    Rect(RectOp),
    Circle(CircleOp),
    Vector(VectorOp),
    Icon(IconOp),
    /// 已就绪图片（位图/GIF/SVG 由 `PaintBackend` 按资产统一绘制）。
    Image(ImageOp),
    /// 公式盒（`asset` 指向 `MathBox`，`x`/`baseline` 为内容坐标）。
    Math(MathOp),
    /// Mermaid 图表（`asset` 指向图表布局，`rect` 为内容坐标）。
    Diagram(DiagramOp),
    /// 带裁剪矩形的嵌套绘制组。
    Clip {
        rect: Rect,
        ops: Vec<DrawOp>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextOp {
    pub rect: Rect,
    pub baseline: Scalar,
    pub text: String,
    pub font: FontSpec,
    pub color: Color,
    pub align: Align,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderSpec {
    pub color: Color,
    pub width: f32,
    /// 圆头/圆角连接（复选对勾、键帽描边；默认方帽/尖角）。
    pub round: bool,
}

/// 填充/圆角/描边矩形（圆角底色、分隔线、边框共用）；四角圆角与单半径统一表达。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectOp {
    pub rect: Rect,
    pub fill: Option<Color>,
    pub border: Option<BorderSpec>,
    pub corners: Corners,
}

/// 空心圆（列表圆点）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircleOp {
    pub center: Point,
    pub radius: f32,
    pub width: f32,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageOp {
    pub rect: Rect,
    pub asset: AssetId,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MathOp {
    pub asset: AssetId,
    pub x: f32,
    pub baseline: f32,
    pub rect: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiagramOp {
    pub asset: AssetId,
    pub rect: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathCommand {
    MoveTo(Point),
    LineTo(Point),
    CubicTo(Point, Point, Point),
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VectorOp {
    pub bounds: Rect,
    pub commands: Vec<PathCommand>,
    pub fill: Option<Color>,
    pub stroke: Option<BorderSpec>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IconOp {
    pub rect: Rect,
    pub name: IconName,
    pub color: Color,
    /// 原生界面图标（适配器 `icon` 绘制）；否则语义矢量图标（应用图标路径）。
    pub native: bool,
}

/// 命中区：矩形 + 类型化载荷 + 关联无障碍节点索引（覆盖层只转发动作，不判语法）。
#[derive(Clone, Debug, PartialEq)]
pub struct HitRegion {
    pub rect: Rect,
    pub payload: HitPayload,
    /// `Scene.a11y` 中对应无障碍节点（交互控件用同一节点输出 Role/名称）。
    pub a11y: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkUnderline {
    /// 相对命中区顶部的下划线偏移。
    pub offset_y: f32,
    pub thickness: f32,
    pub color: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HitPayload {
    Link {
        url: String,
        title: Option<String>,
        underline: Option<LinkUnderline>,
    },
    /// 编辑页带链接图片/徽标命中：整块图片供 Ctrl+点击打开链接与悬停气泡显示地址。
    ImageLinkOpen {
        pos: crate::document::DocPos,
        index: u32,
        name: String,
        url: String,
    },
    Footnote {
        identifier: String,
        number: Option<u32>,
    },
    Task {
        scope: u64,
        checked: bool,
        start: Option<usize>,
    },
    ImageLightbox {
        asset: AssetId,
        alt: String,
        source: Option<std::path::PathBuf>,
        /// 行内图片模型锚点（编辑页打开图片/引用图面板；阅读页忽略）。
        anchor: Option<crate::document::DocPos>,
        /// 原始 URL / alt / title（查看器顶部信息、图集匹配、右键菜单；Q-245）。
        url: String,
        raw_alt: String,
        title: Option<String>,
        /// 包裹链接 URL（链接图片左键点击打开链接；Q-245）。
        link: Option<String>,
    },
    /// 行内对象（公式/图片占位）命中区：模型锚点 + 对象矩形（内容坐标由 `HitRegion.rect` 给出）。
    InlineObject {
        pos: crate::document::DocPos,
    },
    Action {
        kind: ActionKind,
        scope: u64,
        payload: String,
    },
    ScrollRegion {
        axis: ScrollAxis,
        scope: u64,
        content_w: f32,
    },
    MediaRetry {
        source: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollAxis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum A11yRole {
    Label,
    Heading,
    Image,
    Button,
    Link,
    Checkbox,
    List,
    ListItem,
    Table,
    Cell,
    Code,
}

#[derive(Clone, Debug, PartialEq)]
pub struct A11yNode {
    pub role: A11yRole,
    pub name: String,
    pub rect: Rect,
    pub children: Vec<A11yNode>,
}

mod asset;
pub use asset::{SceneAsset, VectorAsset, VectorItem};

/// 唯一面向 UI 的输出场景（核心 `DrawOp` 描述块外观；覆盖层只画自己的叠加物）。
///
/// `assets` 为本场景引用的类型化媒体资产表（`DrawOp` 只携带 `AssetId`）。
#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub ops: Vec<DrawOp>,
    pub hits: Vec<HitRegion>,
    pub a11y: Vec<A11yNode>,
    pub media_requests: Vec<MediaRequest>,
    pub assets: Vec<SceneAsset>,
}

impl Scene {
    /// 场景内资产（`AssetId` 即 `assets` 索引）。
    pub fn asset(&self, id: AssetId) -> Option<&SceneAsset> {
        self.assets.get(id.0 as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::Localizer;
    use crate::typeset::types::{DisplayKey, Item, LaidBlock, LaidDoc, UiState};
    use crate::typeset::{DisplayOptions, RenderStyle};
    use std::rc::Rc;

    struct EmptyLocalizer;
    impl Localizer for EmptyLocalizer {
        fn text(&self, key: &str) -> String {
            key.to_owned()
        }
    }

    #[test]
    fn diagram_ops_stay_visible_while_any_part_touches_the_viewport() {
        let layout = Rc::new(VectorAsset {
            width: 120.0,
            height: 200.0,
            baseline: 0.0,
            ops: Vec::new(),
        });
        let block = LaidBlock {
            id: 7,
            height: 260.0,
            media: Vec::new(),
            block_source: false,
            source_card: None,
            chrome: Vec::new(),
            hover_ring: None,
            items: vec![Item::Mermaid {
                vector: layout,
                x: 10.0,
                y: 20.0,
                label: "mermaid: test".to_owned(),
            }],
            text: String::new(),
            spans: Vec::new(),
            lines: Vec::new(),
            leaves: Vec::new(),
            anchors: Vec::new(),
            scrolls: Vec::new(),
            media_requests: Vec::new(),
        };
        let laid = LaidDoc {
            blocks: vec![Rc::new(block)],
            tops: vec![0.0],
            sources: vec![0],
            estimated: vec![false],
            total_height: 260.0,
            key: DisplayKey::new(
                800.0,
                &RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329)),
                DisplayOptions::default(),
                crate::typeset::SourceDisplay::EMPTY,
                crate::typeset::MarkerTransient::EMPTY,
            ),
        };
        let has_diagram = |viewport: (f32, f32)| {
            crate::scene::build(&laid, viewport, &UiState::default(), &EmptyLocalizer)
                .ops
                .iter()
                .any(|op| matches!(op, DrawOp::Diagram(_)))
        };
        // 图表纵向范围 20..220：顶边已滚出视口但下部仍可见时不能整块剔除。
        assert!(has_diagram((60.0, 400.0)));
        assert!(has_diagram((-100.0, 219.0)));
        assert!(!has_diagram((221.0, 400.0)));
        assert!(!has_diagram((-100.0, 19.0)));
    }

    #[test]
    fn rect_intersection_and_hit_test() {
        let rect = Rect::new(10.0, 20.0, 100.0, 40.0);
        assert!(rect.contains(Point::new(50.0, 30.0)));
        assert!(!rect.contains(Point::new(5.0, 30.0)));
        assert_eq!(rect.right(), 110.0);
        assert_eq!(rect.bottom(), 60.0);
        let overlap = rect.intersect(Rect::new(60.0, 40.0, 100.0, 100.0)).unwrap();
        assert_eq!(overlap, Rect::new(60.0, 40.0, 50.0, 20.0));
        assert!(
            rect.intersect(Rect::new(200.0, 200.0, 10.0, 10.0))
                .is_none()
        );
    }
}
