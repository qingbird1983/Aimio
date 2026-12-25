# Phase 22 设计稿 00：编辑器媒体块交互（公式 / Mermaid 图表 / 图片）

- 状态：**定稿（2026-12-25 所有者确认 D1~D8；M1~M4 已实现，待所有者实机验收）**
- 日期：2026-12-25
- 关联：[Phase-22 方案](../../plans/phase-22-editor-media-blocks.md) ·
  [Phase-13 设计稿 00](../phase-13/00-editor-experience.md) ·
  [Phase-13 设计稿 01](../phase-13/01-attribute-block-editing.md) ·
  [Phase-20 设计稿 00](../phase-20/00-editor-strengthening.md) ·
  [ADR-0013](../../adr/ADR-0013-rich-document-model-wysiwyg.md) ·
  [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [ADR-0017](../../adr/ADR-0017-editor-display-uses-base.md) ·
  [standards/10](../../standards/10-ui-delivery.md) · [standards/11](../../standards/11-backend-first.md) ·
  [standards/12](../../standards/12-interaction-first.md) ·
  [component-standards](../../ui/component-standards.md) ·
  [motion-standards](../../ui/motion-standards.md) · [icon-system](../../ui/icon-system.md) ·
  [typography](../../ui/typography.md) · [visual-baseline](../../ui/visual-baseline.md) ·
  [editing-flow-checklist](../../ui/editing-flow-checklist.md)
- 何时读：实现 Phase-22 任一里程碑（核心显示态排版 / 编辑页悬停控件与源码闭环 / 放大 viewer）之前。

## 0. 原则（继承 Phase-13 设计稿 §1）

1. **显示层唯一基座（ADR-0017）**：媒体块折叠 / 展开源码卡 / 悬停按钮 / 焦点环都走 `LayoutCache` →
   `typeset` → `scene` → `md_base::{paint_ops, paint_media}`；覆盖层只画自己的透明命中按钮与浮层，
   不新增自造排版 / 几何。
2. **编辑源唯一 `RichEditor`（ADR-0013）**：源码编辑沿用 `edit_source_block` / `input_source`
   事务，一步撤销；不直接改模型。
3. **逻辑下沉（ADR-0016 / standards/11）**：显示态几何、悬停命中、动作契约、光标移出等纯逻辑归
   `aimio-markdown` / `aimio-editor`；app 只留瞬态界面状态、动效进度采集、动作分发与 viewer 绘制。
4. **统一标准**：焦点环 1px `theme.accent` 发丝线（ADR-0022 / component-standards §2）；图标取
   `IconName::AngleBrackets` / `Expand` / `Close`（尺寸 `ICON_MD` 16、默认 `muted_foreground`、
   悬停 `foreground`）；动效只经 `ui::motion::fold`（0.2s fold 档，`reduce_motion` 直达终态）；
   新图标按钮必须 aria_label + tooltip；不新增裸 hex / 裸时长 / 手写 `Motion::new`。
5. **参考先例（思路，不搬代码）**：Winc 预览的图表工具按钮（`DiagramTool`：缩放 / 适配 / 关闭）
   与代码卡复制 / 展开图标按钮；plinth 的 `DiagramView`（矢量图缩放 / 适配 / 关闭 viewer）。
   本仓复用既有图片 lightbox（`preview/lightbox.rs`）与 `Item::Action` 管线，不引入新组件族。

## 1. 需求对照与边界

| 用户要求 | 设计落点 | 验收 |
|---|---|---|
| 1. 进入编辑模式，公式及图表的源码块不显示，默认折叠 | `DisplayOptions.editing` + `BlockUiState.source_reveal = 0`：MathBlock / mermaid 代码块 / `Diagram` / 独占图片块均折叠；渲染复用阅读态排版 | A1 |
| 2. 公式悬停右上角源码图标（`AngleBrackets` + 圆角方型高亮底）；点击下方展开源码块，图标变 ×；再点收起；源码块右上角复制（→对号）+ 关闭；展开动效、媒体不动、下方让位 | 公式媒体上 / 源码卡下；`MediaSourceToggle` / `MediaSourceClose` / `MediaSourceCopy` 动作；`motion::fold` 进度驱动 `source_reveal`；源码卡头两个图标按钮 | A2 / A5 |
| 3. 图表悬停外围蓝色发丝焦点环；右上角放大（`Expand`）+ 源码（`AngleBrackets`）按钮；放大类似图片；源码逻辑同公式；展开动效同上 | 图表媒体 rect 外围 1px `ui_accent` 圆角描边；`MediaZoom` 打开 lightbox（矢量）；源码同公式 | A3 / A5 |
| 4. 图片类逻辑同图表类 | `LayoutFamily::ImageBlock`（`BlockKind::Image` 独占 Markdown 图片）同图表：焦点环 + 放大 + 源码；源码卡展示 / 编辑 `![alt](url)`（D2）；放大接既有图片 lightbox | A4 |
| 5. 所有加的图标有悬停说明气泡 | 所有新按钮由 `Localizer` 出 a11y 名，app 覆盖层 `ui.tooltip(&resp, name)` | A7 |
| 6. 带网络跳转链接的图片 / 徽标：悬停右上角加 `IconName::Link` 图标；点击就地浮层面板：编辑链接 / 链接名称 / 链接地址 / 右对齐「打开链接 / 移除链接 / 应用链接」；默认弹出、光标落链接地址；输入框蓝色发丝线焦点环 | Markdown 链接包图 / 徽标链（图片 run 外层 `marks.link`，`http(s)://`）：`Item::ImageLinkAction` → `HitPayload::ImageLinkEdit { pos, name, url }`；新增 `media_link` 锚定浮层（`TextField` 自带 1px accent 聚焦边框）；核心 `image_link_context`/`set_image_link`/`remove_image_link`；悬停按块内媒体序号定位单个徽标，面板与写回只认该徽标 `DocPos` | A8 |

**边界**：
- 仅编辑态（`DisplayOptions.editing == true`）；阅读 / 译文 / 缩略图不生成源码卡、悬停 chrome、
  放大动作、链接编辑图标（`still` 模式同样不生成）。
- 本轮范围：块级公式 `LayoutFamily::MathBlock`；Mermaid（`LayoutFamily::CodeBlock{lang=mermaid}` 与
  `LayoutFamily::Diagram{kind=Mermaid}`）；图片块 `LayoutFamily::ImageBlock`（独占图片 `BlockKind::Image`
  与单图段落如 `[![alt](src)](url)`；源码卡可编辑仅 `BlockKind::Image`，D2）；段落图片流里的徽标
  `ImageNode`（徽标链）只参与链接图标（`Link`）悬停，不加焦点环 / 放大 / 源码。**不含**行内公式 /
  行内图片（现有浮层与顶部条归 Q-201）、HTML 含图片块与 HTML `<a><img></a>` 链接编辑（保持只读渲染
  与现有行为；D7）。
- 链接图标只对 `ImageNode.link` 解析为 `LinkTarget::Url { url }` 且 `url` 以 `http://` /
  `https://`（大小写不敏感）开头的图片 / 徽标出现；相对链接、`#anchor`、`mailto:` 等不出现。
- 不新增依赖、不改 cpui 快照、不改模型形状（仅新增纯事务与查询）；不顺手改代码卡 / 表格既有胶囊。

## 2. 后端归属判定（standards/11）

| 能力 / 数据 / 状态 | 能否脱离 UI 单测 | 归属 | 公开入口 / 数据所有者 |
|---|---|---|---|
| 媒体块编辑显示态排版（折叠、源码卡位置 / 高度、进度裁剪、逐行显现、按钮与焦点环几何） | 能 | `aimio-markdown::typeset` | `source_box.rs`（分派 / 源码卡）、`blocks.rs` / `images.rs`（阅读态媒体排版复用）、`types.rs::BlockUiState.source_reveal`；产物 `LaidDoc` / `Item` |
| 媒体块悬停命中（媒体本体 rect、展开源码卡 rect） | 能 | `aimio-markdown::query` | `interactive_block_at` 扩媒体块（或新公开 `media_block_at`） |
| 动作枚举 / a11y 文案 key / 语义图标 | 能 | `aimio-markdown::scene` | `ActionKind` 新增 4 项；`IconName` 新增 `AngleBrackets`/`Expand`/`Close`；`scene/build_items.rs::action_label_key`、`build_hits.rs` |
| `RenderStyle.ui_accent`（焦点环色） | 能（数据字段） | core 定义，app 注入 | `typeset/style.rs::RenderStyle`；app `md_base/adapters.rs::render_style` 取 `ui::tokens::app_theme(is_dark,false).accent` |
| 语义图标 → cpui 图标 / Localizer 文案 | — | app 适配 | `md_base/paint.rs::cpui_icon`；`md_base/adapters.rs::Strings::text`；i18n 双语 ftl |
| 展开集合、动画进度、hover、复制反馈、动作分发、光标落入 / 移出 | 否（瞬态界面状态 / 编排） | app `richtext` | `RichEditorState.source_open`；`blocks.rs::{ui_state, apply_action, render_hits}`；`mod.rs::render`；`input.rs` |
| 源码编辑纯逻辑（`BlockKind::Image` 纳入；关闭源码移出光标；折叠块上下导航落点） | 能 | `aimio-editor` / `aimio-markdown::query::caret` | `source_context`、`editable_pos`、`block_is_editable_area`；`query::caret` 新纯函数；`document::source::edit_source_block` 已支持 `source_text(Image)` |
| 放大 viewer、矢量缩放绘制 | 否（绘制 / 交互） | app `preview/lightbox.rs`、`md_base/paint.rs` | `Lightbox` 内容枚举扩 `Diagram`；`paint_vector_asset` 加 scale；资产仍是核心 `VectorAsset` |
| 图片链接查询 / 写回 / 移除（名称 ↔ 图片 alt、外层 URL、保留 title、引用转内联、校验） | 能 | `aimio-markdown::document` | 新纯函数 `image_link_context(doc, pos)` / `set_image_link(doc, pos, name, url)` / `remove_image_link(doc, pos)`（`document/source.rs` 或 `link.rs`；复用 `apply_link` 的字段校验 helper）；`RichEditor::set_image_link` / `remove_image_link`（`history`）；只认 target 图片 run 的 `marks.link` 与 alt，一步撤销 |
| 链接按钮命中（块内媒体序号 / `DocPos` / 名称 / 地址） | 能 | `aimio-markdown::typeset` + `scene` + `query` | `BlockUiState.hover_media: Option<u32>`；`Item::ImageLinkAction { rect, pos, name, url }` → `HitPayload::ImageLinkEdit { pos, name, url }`（`IconName::Link`）；`query` 按媒体序号返回悬停命中 |
| 链接编辑浮层（锚定 / 翻转 / 外点 Esc / 输入框 / 三按钮 / 打开浏览器） | 否（UI 交互与瞬态状态） | app `richtext` | 新增 `richtext/media_link.rs`（`ImageLinkEdit` 状态 + `render_panel`，锚定/翻转/clamp 复用行内公式浮层做法）；输入框 `ui::input::TextField`；打开复用 `workspace::reading_base::action::open_in_browser`（http/https/mailto 白名单）；i18n 新 key |

## 3. 显示态模型与契约

### 3.1 `BlockUiState`（核心）

```rust
pub struct BlockUiState {
    // 既有字段：code_unwrapped / hovered / hover_action / copied / frontmatter_open / scroll_x / caret
    /// 媒体块源码块展开进度（0..=1000 量化；0 折叠、1000 展开；中间值为动画帧）。
    pub source_reveal: u16,
}
```

- 量化 u16 保持 `PartialEq + Eq + Hash`（进入 `BlockCacheKey.ui` / 窗口签名）；1 步 = 0.1% 进度。
- 默认 0 = 折叠。`hovered` 复用为媒体块悬停（核心据此出按钮 / 焦点环）；`hover_action` 复用为逐按钮
  悬停底色；`copied` 复用为源码复制 1.5s 反馈（`RichEditorState.copied` 同一张表，键为 `BlockId`）。
- **新增 `hover_media: Option<u32>`**（0-based 媒体项序号，按该顶层块 `Item::Math/Mermaid/Image`
  的发射顺序计）：同一段落里有多个徽标（共用同一源码块 / 段落）时只对当前悬停的那一个媒体项出
  悬停 chrome（`Link` 按钮）；块级公式 / 图表 / 图片块只有媒体项 0。`hover_media: None` = 无媒体
  悬停；`hovered` 仍供代码 / 表格既有胶囊使用（媒体 chrome 用 `hover_media`）。
- `DisplayOptions` / `DisplayKey` 不需要新增字段（`editing` 已是显示键，`source_reveal` /
  `hover_media` 在块级 `BlockUiState` 中）。

### 3.2 `ActionKind` 新增（核心 `scene/mod.rs`）

| 变体 | 生成位置 | 语义 / 点击 |
|---|---|---|
| `MediaSourceToggle` | 媒体本体右上角源码钮（折叠态 `AngleBrackets` / 展开态 `Close`） | 切换 `source_open` 集合（展开 / 收起） |
| `MediaSourceClose` | 源码卡头部关闭钮（`Close`） | 收起（`source_open.remove`），与 `MediaSourceToggle` 展开态同效 |
| `MediaSourceCopy` | 源码卡头部复制钮（`Copy` → `Check`） | `ui.copy_text(payload)`；`payload` = 源码框文本（公式 `tex` 不含 `$$`；Mermaid 源码不含围栏；图片 `![alt](url)` 原文） |
| `MediaZoom` | 图表 / 图片右上角放大钮（`Expand`） | 打开 viewer（图表矢量 / 图片位图）；渲染未就绪 / 失败时不生成该钮 |

- `action_label_key`（`scene/build_items.rs`）：
  - `MediaSourceToggle`: `source_reveal == 0` → `richtext-media-source-open`，否则 `richtext-media-source-close`
  - `MediaSourceClose`: `richtext-media-source-close`
  - `MediaSourceCopy`: `copied` → `richtext-media-source-copied` / `richtext-media-source-copy`
  - `MediaZoom`: `richtext-media-zoom`
- i18n（`zh-CN` / `en-US` `editor.ftl` + `Strings::text`）：`查看源码` / `收起源码` / `复制源码` /
  `已复制` / `放大查看`（en-US 对应 `View source` / `Collapse source` / `Copy source` / `Copied` /
  `Zoom in`）。
- `IconName`（核心 `scene/mod.rs`）加 `AngleBrackets`、`Expand`、`Close`、`Link`；app
  `md_base/paint.rs::cpui_icon` 一一映射 cpui 同名（`third_party/cpui` 均含）。
- 阅读覆盖层 `reading_base/overlay.rs` 的 `ActionKind` match 补空分支（阅读态不生成这些 Action）。
- **链接图片 / 徽标命中（类型化，不走 `ActionKind` 字符串 payload）**：
  - `typeset` 发出 `Item::ImageLinkAction { rect: Rect, pos: DocPos, name: String, url: String }`
    （仅编辑态 + 网络链接 + 当前悬停的那个媒体项；`name` = 该图片 alt，`url` = 外层链接地址）。
  - `scene::build_hits` 发射 `A11yRole::Button`（名称取 `Localizer` key
    `richtext-media-link-edit`）+ `HitRegion { rect, payload: HitPayload::ImageLinkEdit { pos, name, url }, a11y: Some(..) }`。
  - app `blocks::render_hits` 对该 payload 渲染与其它按钮同款的透明按钮（`.focusable().keys(Enter/Space)`
    + aria label + `ui.tooltip(&resp, "编辑链接")`）；点击打开 `media_link` 浮层（§7），不落光标 /
    不拖选；命中不改变文档。
- **新增文案 key（`zh-CN` / `en-US` `editor.ftl` + `Strings::text`）**：
  `richtext-media-link-edit = 编辑链接`（tooltip / aria / 浮层标题）、
  `richtext-media-link-name-label = 链接名称`、`richtext-media-link-apply = 应用链接`、
  `richtext-media-link-required = 请填写链接名称和链接地址`；
  复用既有 `richtext-link-url-label = 链接地址`、`richtext-link-remove-action = 移除链接`、
  `richtext-link-placeholder`（地址占位）；旧 `richtext-link-apply`（应用）保持不动。

### 3.3 `RenderStyle.ui_accent`

`typeset::RenderStyle` 新增 `ui_accent: Color`（与既有 `ui_foreground` 同模式）；app
`md_base/adapters.rs::render_style` 从 `ui::tokens::app_theme(is_dark, false).accent` 注入
`to_core_color(...)`。用于图表 / 图片（及 D3 决策后的公式）悬停焦点环 1px 描边；其它颜色全部复用
`DocumentColors` 既有 token（`code_pill_fill` / `code_pill_hover` / `code_header_ink` /
`code_copied_fill` / `code_copied_ink` / `code_fill` / `code_border` / `code_text`）。

## 4. 排版几何（核心 `typeset`）

### 4.1 折叠态（`source_reveal == 0`）

`layout_editing_block`（`source_box.rs`）对三类块的编辑态处理改为：

- **公式 `MathBlock`**：走阅读态 `layout_math`（公式盒 rect / 基线 / 居中与阅读一致；失败仍走
  `layout_fallback_source` 错误 + 源码卡常显）。不排源码卡、不生成源码 spans。
- **Mermaid**（`CodeBlock{lang=mermaid}` 与 `Diagram{kind=Mermaid}`）：走阅读态 `layout_mermaid`
  （成功 = 居中图表画布 `Item::Mermaid` + 上下 18z；失败 = 错误提示 + 源码回退卡常显）。
- **图片块**：`LayoutFamily::ImageBlock`（含独占图片 `BlockKind::Image` 与链接单图段落
  `[![alt](src)](url)`——后者模型为段落内图片 run，语义同属 `ImageBlock` 且带 `image.link`）
  走阅读态 `layout_image_block`（图片 / 占位卡 + alt 题注）。**源码卡仅对 `BlockKind::Image`
  生效**（`block.edit_source` 已携带源码原文，D2 可编辑）；链接单图段落不生成源码钮（其源码
  编辑走图片面板 / 链接面板，见 §7）。HTML 含图片块（`BlockKind::HtmlBlock`）不拦截，保持现状
  （不加悬停 chrome / 链接面板；D7）。
- **段落图片流（徽标）**：`Paragraph` 中 `Item::Image`（`layout_image_row`，单张或多张徽标）在
  编辑态按「块内媒体序号」支持悬停 `Link` 按钮（见 §5 / §7）；不加焦点环 / 放大 / 源码卡。
  徽标链共用同一个段落源码块不影响悬停 / 编辑按单个徽标定位。
- `Definition`（Phase-20 M2）与其它块族维持现有 `layout_editing_block` 处理不变。
- 折叠态媒体块 `items` 与阅读态一致（可额外带悬停 chrome，见 §5）；**无** `append_source_card`
  的 items / spans / leaves。

### 4.2 展开态：媒体上、源码卡下

新增核心私有 `layout_media_source_card`（或扩展 `source_box.rs` 的 `append_source_card`）：

1. 媒体排版调用阅读态函数，拿到媒体高度 `media_h` 与媒体 rect（不变）。
2. 源码卡（统一组件，公式 / Mermaid / 图片同款）：
   - 卡片：底色 `colors.code_fill`、1px `colors.code_border`（`inside: true`）、圆角沿用
     `typo.code.fallback_radius`；宽度 = 内容列宽（`width.max(40)`）。
   - 卡头：高 `28.0 * z`（`z = body.size/16`），底部分隔线 `code_header_divider`；左侧可留空（不放
     语言 pill / 标题），右侧 2 个 24×24 图标按钮（复制 / 关闭，间距 2，距右 4，垂直居中）。
   - 正文：mono 源码文本（`typo.code` 规格，`append_inline_at` 映射模型 `PlacePath::Text`；复用
     `synthetic_text` 的连续映射），内边距沿用 `code` 规格（`fallback_pad_x/pad_y`）。
   - 卡片位于 `origin_y + media_h + gap`，`gap = 8.0 * z`（公式 / 图片 / 图表统一）；下方块 tops 由
     块高自然累加而位移。
   - 完整高度 `full_h = header_h + content_h`；进度 `p = source_reveal / 1000.0`：
     - `visible_h = full_h * p`；卡片 `Fill` / `Border` 高度裁为 `visible_h`（顶对齐，底部圆角仍用
       原圆角）；
     - 卡头按钮与正文文本 items 仅当该项底边 ≤ `visible_h` 才发出（逐行显现；不依赖裁剪 API）；
     - `spans` / `leaves` / 模型映射仅在 `source_reveal == 1000` 时完整发出（动画期间只读，见 §6.3）；
     - `source_reveal == 1000`：完整卡片（编辑换行导致的内容高变化即时反映，不再走动画）。
   - 返回块高 = `media_h + gap + visible_h`（`p == 0` 时不加 gap）。
3. `source_reveal` 中间值时媒体 `Item::Math` / `Item::Mermaid` / `Item::Image` 的 rect / 坐标 /
   绘制内容**完全不变**（满足“媒体不动”）。

### 4.3 失败 / 未就绪态

- 公式渲染失败、Mermaid 解析失败：沿用现有 `layout_fallback_source` / `layout_mermaid` 失败分支
  （错误行 + 源码卡常显，不折叠）；不生成 `MediaZoom`；可选生成 `MediaSourceCopy`（沿用源码回退
  卡既有行为，不新增）。
- 图片未就绪 / 失败：沿用 `layout_image_block` 占位卡（高度不变）；不生成 `MediaZoom`；源码卡仍可
  展开（D2 可编辑时可直接改地址后重载）。

## 5. 悬停 chrome 与控件规格（核心绘制 + app 代理）

### 5.1 触发与可见范围

- `RichEditorState.hover: Option<BlockId>`（整块悬停，代码 / 表格 / 块级媒体 chrome）与新增
  `hover_media: Option<u32>`（块内媒体序号）配合；`blocks::refresh_hover` 改用/扩展
  `query::interactive_block_at` 识别媒体块并按块内 `Item::Math/Mermaid/Image` 的发射顺序返回
  命中的媒体序号：
  - 命中区 = 媒体本体 rect（`Item::Math.rect` / `Item::Mermaid` 的 `(x,y,w,h)` / `Item::Image.rect`；
    公式取公式盒 rect；图片不含 alt 题注；图表不含上下留白）+ 展开态源码卡 rect（`source_reveal > 0`，
    归属该块媒体项 0）+ 已显示的媒体按钮 rect（按钮在媒体本体右上角内或紧邻上方/右侧，命中
    ∪ 按钮保持同一序号）。
  - **多徽标（一排多个徽标共用同一段落）**：逐媒体 rect 命中，只有指针所在的那个徽标得到
    `hover_media = Some(序号)`；离开徽标行时 `None`。徽标悬停命中优先取最靠上/最后命中项按
    发射顺序最近者；按钮弹出后落到按钮 rect 仍保持该序号（含按钮伸出徽标的高度时）。
  - 点击按钮所在区域在媒体块内（按钮位于媒体本体右上角内侧 / 公式块行右上角），悬停不丢。
  - 图表 / 图片指针移出媒体（且未展开）即失悬停；展开态（`source_reveal > 0`）按钮与焦点环常显，
    不依赖 hovered（否则移开鼠标无法看到 × / 复制 / 关闭）。
- `hovered` / `hover_media` 仅在 `editing` 排版里生效；`refresh_hover` 仍用上一帧 `laid` +
  `last_origin`。
- 悬停状态写入 `UiState` → 该块重排（缓存 miss 仅此块；徽标行跨徽标移动也仅重排当前块）；
  `hover_action` 逐按钮悬停底色复用现有机制；`blocks.rs::render_hits` 仅在滚动视口内渲染透明
  按钮代理。

### 5.2 控件几何与视觉

沿用代码卡胶囊色板（亮暗自动）：

| 控件 | 图标 | 盒 / 圆角 | 位置 | 颜色 |
|---|---|---|---|---|
| 媒体源码钮 / 收起钮 | 折叠：`AngleBrackets`；展开：`Close` | 24×24 / 6（`radius_sm` 档） | 公式：块行右上角（内容列右缘内缩 8z，块顶内缩 8z）；图表 / 图片：媒体本体右上角内缩 8z；仅 `BlockKind::Image` 图片块有 | 底 `code_pill_fill`；悬停 `code_pill_hover`；图标 `code_header_ink`（16，`ICON_MD`） |
| 放大钮 | `Expand` | 24×24 / 6 | 图表 / 图片（`ImageBlock`）右上角按钮组左邻（放大在左，间距 4） | 同上 |
| 链接钮（新增） | `Link` | 24×24 / 6 | 按钮组最右（放大 / 源码 / 链接；单图段落为放大 / 链接；徽标为仅此钮） | 同上；tooltip / aria =「编辑链接」 |
| 徽标链接钮 | `Link` | 24×24 / 6 | 当前悬停徽标本体右上角（右内缩 4z、顶部对齐或轻微外扩；命中区并入该徽标悬停区，不与相邻徽标串） | 同上 |
| 源码卡复制钮 | `Copy`；`copied` 期 `Check` | 24×24 / 6 | 源码卡卡头右侧（关闭钮左邻，间距 2） | 底 `code_pill_fill` / 悬停 `code_pill_hover`；`copied` 期 `code_copied_fill` + `code_copied_ink` |
| 源码卡关闭钮 | `Close` | 24×24 / 6 | 卡头最右（距右 4） | 同上（非 copied 态） |
| 焦点环 | — | 1px 线 | 图表 `Item::Mermaid` rect 外扩 8z 圆角 8z；图片块 = 图片 rect（圆角 = 图片 radius）；公式按 D3：公式盒 rect 外扩 8z 圆角 8z 或按字面不加；徽标不加 | `style.ui_accent`（`theme.accent`），`Item::Border { inside: false, width: 1.0 }` |

- 按钮均生成 `Fill` + `Icon` + `Item::Action`（顺序：Fill、Icon、Action），且每个 Action 在
  `scene::build_hits` 生成 `A11yRole::Button` + `Localizer` 名称，app `blocks.rs` 用透明 canvas
  代理（`.focusable().keys(&[Key::Enter, Key::Space]).aria_role(Button).aria_label(name)`）+ 悬停
  `CursorIcon::Pointer` + `ui.tooltip(&resp, name)`。点击不落光标 / 不开始拖选（现有
  `point_on_action` 已覆盖）。链接钮例外：视觉仍为 `Fill + Icon(Link)`，命中走
  `Item::ImageLinkAction` → `HitPayload::ImageLinkEdit { pos, name, url }`（§3.2 / §7）。
- 徽标链接钮只对「当前悬停徽标 + `ImageNode.link` 为 `http(s)://`」生成；其余徽标不生成任何
  chrome。块级图片 `ImageNode.link` 为 `http(s)://` 时生成链接钮（与放大 / 源码并列）。
- 源码卡头按钮**常显**（展开中只要进度显示到头部即出现；完整展开后一直存在），不随 `hovered` 隐藏。
- 动画期间（`0 < source_reveal < 1000`）不生成按钮 Action 命中（只画），进度到位后才有命中，
  避免误点 / 光标落到未排好的源码框。
- 悬停徽标按钮的命中与悬停区关系：按钮显示后，指针落在按钮 rect 上仍视为悬停同一徽标（不切到
  相邻徽标、不闪烁）；移到另一个徽标本体即 `hover_media` 切到新序号，旧徽标按钮消失、新徽标
  按钮出现（同一帧重排）。

## 6. 交互与源码编辑闭环（app `richtext` + 核心查询）

### 6.1 状态与动效（`RichEditorState`）

```rust
pub(crate) source_open: HashSet<BlockId>,  // 本会话展开源码的媒体块；默认空
```
- `richtext::render` 排版前：对文档中所有媒体块（MathBlock / mermaid 块 / `BlockKind::Image` 顶层块）
  调用 `motion::fold(ui, ("media-source", id), source_open.contains(&id))`，取进度 0..1 量化为
  `source_reveal` 写入 `UiState`（每帧重建 `ui_state` 后填充；闭块 0 = 默认 `BlockUiState`）。
  每帧调用保证折叠期间 key 已登记为 0，首次展开才从 0→1 动效（cpui `animate_with` 新 key 初值 =
  target）。`ui.animate_with` 在未达标时自动请求重绘；不需要手写计时器。
- 展开 / 收起切换：`apply_action` 修改 `source_open` 后 `ui.request_repaint()`；中途反向由
  `animate_with` 从当前进度继续；`reduce_motion`（`theme.motion == 0`）直达终态。
- 生命周期：`RichEditorState::focus_reset` / `clear` 清空 `source_open`；`blur()`（离开编辑页每帧
  调用）清空 `source_open` → 重新进入编辑模式恢复默认折叠；文档块删除 / 撤销导致 id 不存在时
  渲染前 retain 有效 id。
- 性能：动画期间 `ui_signature` 每帧变化会走完整 `layout` 路径（块缓存命中其余块），见 §10 风险；
  动画结束进度恒 1/0 后签名稳定。

### 6.2 动作与光标

- `blocks::render_hits` / `apply_action` 新增分支（编辑页）：
  - `MediaSourceToggle`：若在 `source_open` 则收起，否则展开；展开时把选区光标置
    `DocPos { block, path: PlacePath::Text, offset: 0 }`（点击展开即可输入）；收起时若光标位于该块
    内，调用核心纯函数移到块后最近可编辑位置（无则块前）。
  - `MediaSourceClose`：同收起逻辑。
  - `MediaSourceCopy`：`ui.copy_text(payload)`；`copied.insert(scope, now + COPY_FEEDBACK)`；
    `ui.request_repaint_after(COPY_FEEDBACK)`（沿用 `expire_copied`）。
  - `MediaZoom`：打开 viewer（§8）；不改文档 / 选区。
  - 除 `MediaZoom`（打开独立 overlay 不抢画布焦点校验同 lightbox）外，点击按钮后回焦 canvas
    （现有 `focus_back` / `ui.focus(canvas)` + `refocus`）。
- 键盘进入折叠媒体块：核心 `query::caret` 上下导航把折叠媒体块作为可停留点（落到该块
  `PlacePath::Text offset 0`）；`input.rs` 在光标移动后检测当前顶层块为折叠媒体块 → 自动插入
  `source_open`（触发展开动画，进度到位后可编辑）。折叠态源码框不排 spans，不经此路径不会出现
  不可见光标。
- `Esc`：源码框内（光标在该媒体块的 `PlacePath::Text`）且无浮层 / 菜单 / 斜杠打开时，收起该块
  源码并移出光标，消费按键（在 `input.rs` Esc 链中处理，保持既有浮层 Esc 优先）。
- 点击媒体本体：不展开源码、不弹 viewer（D5）；不触发失焦 / 拖选（现有文本命中无 spans → 无光标
  落点）。

### 6.3 源码编辑

- 展开态（`source_reveal == 1000` 后）复用现有 `append_source_card` 的模型映射与
  `input_source`/`input.rs` 源码框路径：输入 / 换行 / 选区 / 剪切 / IME / 撤销与公式 / Mermaid
  既有源码框完全一致；编辑后内容高度即时重排（完整展开状态不再按进度裁剪）。
- **图片块源码（D2 = 可编辑）**：`aimio-editor::source_context` 扩 `BlockKind::Image { source }`；
  `query::caret::{editable_pos, block_is_editable_area}` 放行 `BlockKind::Image`（HTML 含图片仍
  只读）；`RichEditor::edit_source_block` 已通过 `source_text(Image)` 支持；保存导出 /
  重导入往返一致，一步撤销。若 D2 选只读：源码卡只展示 `![alt](url)` + 复制按钮，不排可编辑
  spans、无光标进入、不扩 `editable_pos`。
- Mermaid 源码卡不再显示原代码卡的语言 pill / 代码卡头（`append_source_card` 新统一卡头），
  源码原文复制不含围栏；`CodeBlock{lang}` 语言仍为 mermaid（其余代码块路径不动）。
- 编辑后图像 / 图表重渲染走既有 `LayoutCache` 媒体缓存与 `media_requests`；图片延迟解码请求
  （`local_wanted`/`remote_wanted`）沿用既有机制。

## 7. 链接图片 / 徽标编辑面板（追加）

### 7.1 模型事实与范围

- Markdown 链接包图 / 徽标 = **图片对象 run 外层 `marks.link`**：`[![alt](src)](url)` 单图为
  独占式段落（语义 `LayoutFamily::ImageBlock` 但模型是 `BlockKind::Paragraph` 的单个图片 inline
  run）；一排徽标（`[![a](a.svg)](u1) [![b](b.svg)](u2)`）是**同一段落块**里的多个图片 run，
  共用同一段落源码块。`marks.link` 可为 `Inline { url, title }` 或 `Ref { identifier }`（按文档
  定义解析为 URL）。HTML `<a><img></a>` 是 HTML 块 raw，不在本轮范围（D7）。
- `Link` 按钮条件：编辑态 + 该媒体项 `ImageNode.link` 解析为 `LinkTarget::Url { url }` 且 `url`
  以 `http://` / `https://` 开头（大小写不敏感，D7）+ 悬停命中该项（`hover_media`）。
- 能力集：链接单图段落（模型 Paragraph）= 悬停焦点环 + 放大 + `Link`（不出源码钮；点图走既有
  图片编辑入口）；一行多个徽标 = 只出当前悬停徽标的 `Link` 钮（不出焦点环 / 放大 / 源码）；
  独占无链接图片 `BlockKind::Image` = 按 §4/§5 原有能力，无 `Link` 钮。
- **多徽标共用同一源码块 / 同一段落**：悬停、命中、面板字段与写回全部以**单个徽标**的 `DocPos`
  （block + path + 该图片对象 run 的 offset）为键；`hover_media` 序号只负责排版期决定在哪个徽标
  上画 `Link` 钮。**鼠标悬停在哪个徽标上，只有那个徽标出现 `Link` 图标；点它打开的浮层里名称 /
  地址就是那个徽标的 alt 与外层 URL；打开 / 移除 / 应用只作用于该徽标 run，同排其它徽标不受
  影响**（不按 `BlockId` 批量改、不重写整段字符串）。

### 7.2 核心查询与事务（`aimio-markdown::document`）

- `image_link_context(doc, pos) -> Result<ImageLinkContext, EditError>`：`ImageLinkContext { name:
  图片 alt, url: 外层链接解析后 URL, title: Option<String> 外层链接 title（面板不暴露，写回时
  保留）, ref_target: Option<String> }`。校验 `pos` 落在 `InlineObject::Image` / `ImageRef` 对象
  run；`url`/`title` 取 `marks.link`（`Inline → url/title`；`Ref →` 定义表解析 URL，无定义/非 URL
  返回错误）；无 link / 非 http(s) 由调用方筛选不出现按钮。
- `set_image_link(doc, pos, name, url) -> Result<EditPlan, EditError>`（`EditKind::Format`）：
  校验 url 去空白非空、无非法字符（与 `apply_link` 共用 `invalid_link_field` 口径）；name 去空白
  非空；**名称写回该图片对象的 `alt`**（`Image` / `ImageRef` 都保留图片 url/title/identifier），
  **地址写回该 run 的 `marks.link = Some(LinkTarget::Inline { url, title: 既有 Inline title 或
  None })`**（引用式链接应用转内联，与既有链接面板口径一致）；只改目标 run，不动同段其它 run；
  caret 落对象起点（口径同 `set_inline_image_full`）。
- `remove_image_link(doc, pos)`：目标 run `marks.link = None`，保留图片对象 / alt / 其它 run；
  `RichEditor::set_image_link` / `remove_image_link` 包装（`history`），一步撤销。均为纯模型函数。

### 7.3 浮层面板（`richtext/media_link.rs`）

- 状态：`RichEditorState.image_link_edit: Option<ImageLinkEdit>`；`ImageLinkEdit` 字段 =
  `block/path/offset`（该徽标 `DocPos`）、`name`（alt）、`url`、`title`、`anchor: (x,y,w,h)`
  （点击的 `Link` 按钮窗口坐标）、`focus: bool`（首帧/切换目标时地址输入框取焦）。
- 打开：`blocks::render_hits` 收到 `HitPayload::ImageLinkEdit { pos, name, url }` 点击 → 关闭互斥
  面板（`math_edit`/`image_edit`/`link_edit` 同现有口径）→ 预填该徽标 `name`/`url`（`title` 从
  `image_link_context` 取，`anchor` = canvas 原点 + hit rect，`focus = true`）；不修改文档、不落
  画布光标。`richtext::render` 在 canvas 之后调用 `media_link::render_panel(app, ui, &canvas)`
  （与 `render_math_panel` 同级；之后才处理画布输入）。
- 面板布局（自上而下，按需求）：
  1. 标题「编辑链接」（`richtext-media-link-edit`；13 前景色，左对齐）。
  2. 「链接名称」标签（标签在上）+ 全宽 `ui::input::TextField`（`aria_label = 链接名称`，预填
     该徽标 alt；`richtext-media-link-name-label`）。
  3. 「链接地址」标签 + 全宽 `ui::input::TextField`（`aria_label = 链接地址`，预填该徽标外层 URL；
     `richtext-link-url-label`；`.autofocus()` 在 `focus` 帧取焦）。**默认光标落在链接地址输入框
     里**。输入框聚焦态由 `TextField` / `ui::input::frame` 的 `focus_within` 提供 1px `theme.accent`
     蓝色发丝线边框，不手写 `Style::ring`（结构守卫）。
  4. 底部按钮行**右对齐**（`row().justify_end().gap(8)`），并排三个按钮，左→右：
     「打开链接」「移除链接」「应用链接」；「应用链接」为唯一主按钮（primary，`small`），
     其余为次按钮 / ghost（`small`）。
  - 面板：锚定浮层，宽 `360.0.min(win_w - 16.0).max(240.0)`，内边距 12，gap 10/8，圆角
    `theme.radius_lg`(12)，底色 `surface`，1px `border`，`shadow(16, 4, theme.shadow)`；
    位置锚定 `anchor`：优先在按钮下方 6px，下方放不下翻到按钮上方 6px；水平以按钮右缘对齐并
    clamp 到窗口左右 8px 内（复用行内公式浮层的锚定/翻转做法，不改正文流；后续随 Q-201 统一
    浮层宿主迁移）。全窗透明遮罩接住外部点击（不穿透）。
- 交互：
  - 任一输入框 Enter（`.submitted()`）→ 应用链接。
  - **打开链接**：对地址输入去空白，仅 `http://` / `https://` / `mailto:`（复用 `open_in_browser`
    的白名单）可点击；调用既有 `open_in_browser` 打开系统默认浏览器；不改文档、不关闭面板；
    不合法 / 空地址时按钮禁用（不传任意字符串给系统）。
  - **移除链接**：`editor.remove_image_link(&pos)` → 成功 `after_edit(app, true)` + 关闭面板 +
    `refocus = true` 回焦编辑页；失败保留面板并提示（现有 toast/unsupported 口径）。移除后该
    徽标失去网络链接 → 重排后不再有 `Link` 钮。
  - **应用链接**：名称 / 地址去空白后校验非空（空 → 面板内行内错误 `richtext-media-link-required`
    并保持面板，不写模型）；`editor.set_image_link(&pos, name, url)` → 成功 `after_edit` + 关闭
    面板 + 回焦；失败（非法字符等）保持面板 + toast。写回只改该徽标 run。
  - **Esc**：取消不写模型，关闭面板 + 回焦，丢弃输入草稿。**点面板外**：若命中另一个徽标的
    `ImageLinkEdit` 按钮 → 直接切换目标（重新预填新徽标 `name`/`url`/`title`/`pos`，`focus = true`
    光标回地址框），不关闭；否则取消关闭 + 回焦。面板内空白点击不关闭。
  - 面板打开期间编辑页仍每帧排版并 `refresh_hover`（悬停新徽标时其 `Link` 钮照常出现），所以
    「悬停在哪个徽标上就编辑哪个徽标」在面板已开时同样成立；生命周期：`focus_reset` / `clear` /
    `blur` 清空 `image_link_edit`（切文档 / 退出编辑关闭面板）。
  - 无障碍 / 提示：按钮均 Tab 可达、Enter/Space 激活，有 aria label / 名称；`Link` 图标 tooltip /
    aria 为「编辑链接」（`richtext-media-link-edit`）。

## 8. 放大查看 viewer（`preview::lightbox`）

### 8.1 内容模型

`Lightbox` 的 `open: Option<Item>` 改为内容枚举（保持既有图片字段与高清补解码逻辑）：

```rust
enum ViewerContent {
    Image { content: ImageContent, alt: String, source: Option<PathBuf> },
    Diagram { vector: Rc<VectorAsset>, label: String },
}
```

- 打开图表：`MediaZoom` 动作点击时，使用当前 `Scene` 中该块范围的 `DrawOp::Diagram` 的资产
  （`SceneAsset::Vector` → `Rc::clone`）与 `VectorAsset` 尺寸作为 `img_w/img_h`；`label` 取场景
  a11y 名（`mermaid: …`）作 aria 名。退出 viewer 不改编辑页状态。
- 打开图片：复用 `md_base::open_image_lightbox(scene, asset, alt, source, lightbox)` 同一路径（已有
  lightbox 的 `Image` 内容行为不变，本地缩图高清补解码逻辑不动）。

### 8.2 绘制与交互

- 图表矢量按 viewer 当前 `scale = draw_scale((vector.width, vector.height), window, zoom)` 重绘：
  `paint_vector_asset` 新增 `scale: f32` 参数（或 `paint_vector_asset_scaled` 包装），对
  `Fill/Outline/Polygon/Lines/Polyline` 的坐标、圆角、线宽/虚线、以及 `Text` 的坐标与 `FontSpec.size`
  统一乘 `scale`（既有调用方传 `1.0` 零行为变化）；字体仍走 `cpui_font`，3× 内保持清晰。
- 其余交互与既有图片 lightbox 完全一致：全窗 `scrim`、居中、1x 适配（只缩小不放大）+ `zoom`
  1x–3x、滚轮缩放、底部按钮（缩小 / 百分比 / 放大 / 1x）、放大后拖动平移 + 边界钳制、
  Esc / 点遮罩 / 右上关闭按钮退出、`ui.tooltip` 文案沿用 `preview-lightbox-*`。
- 图表 viewer 顶/底控件布局与图片一致（不新造工具栏组件）；图片与图表共用 `apply_zoom` /
  `clamp_pan` / `draw_scale` 纯函数与既有单测。
- 放大失败 / 资产缺失（如图表未成功渲染则本来就不生成 `MediaZoom`）：动作忽略，不崩溃。

## 9. 测试与验收

### 9.1 核心单测（`aimio-markdown` / `aimio-editor`）

- `typeset`：`editing=true` + `source_reveal=0` 时 MathBlock / Mermaid / Image 块无源码框 items 与
  spans、媒体高度与阅读态一致；`source_reveal` 0 / 500 / 1000 的块高单调递增、媒体 item rect 不变、
  源码卡位于媒体下方；1000 时源码卡完整含复制 / 关闭 Action（payload = 源码原文）与可编辑 spans；
  进度中间值只读（无 Action 命中）；失败回退排版不变；`source_reveal` 进入块缓存键（不同进度仅
  该块 miss）。
- `scene` / `build_hits`：新增 4 个 `ActionKind` 的 a11y 名 / 图标 / 按钮仅在 `hovered` 或展开态
  生成；`IconName`（含 `Link`）映射；`ui_accent` 焦点环只在图表 / 图片（及 D3 公式）hover / 展开态
  发出；`Item::ImageLinkAction` 命中为 `HitPayload::ImageLinkEdit`。
- `query`：媒体块悬停命中（媒体 rect 内 / 外、源码卡内、整行空白不命中）；折叠媒体块上下导航
  落点与关闭源码后光标移出纯函数。
- `aimio-editor`：`source_context` / `set_source_block` 对 `BlockKind::Image` 的插入 / 删除 /
  选区 / 撤销；HTML 图片仍拒绝（若 D2 可编辑）。
- 链接图片 / 徽标：
  - `image_link_context`：单图链接、徽标链逐徽标各自 alt/url、引用式链接解析、非图片/无链接报错、
    非 http(s) 不出按钮。
  - `set_image_link`：名称写回 alt、URL 写回外层链接、保留链接 title、Ref 应用转 Inline、空/非法
    字段报错、只改目标徽标（同段另一徽标字节不变）、导出→重导入往返一致、一步撤销。
  - `remove_image_link`：清外层链接并保留图片对象 / alt / 其它徽标；一步撤销。
  - `typeset` / `scene` / `query`：`ImageLinkAction` 仅在编辑态 + 网络链接 + 当前悬停媒体序号
    生成（徽标链只有被悬停的那一个产出）；`HitPayload::ImageLinkEdit` 携带该徽标 `DocPos`/alt/url；
    点击另一个徽标命中不同 `DocPos`；非网络链接、HTML `<a><img>` 不产出；`IconName::Link` 映射。

### 9.2 App Harness（`aimio-app`）

- 几何：悬停媒体本体显出按钮（位置 / 尺寸 / 图标）与焦点环；移出即隐；展开后按钮变 × 且常显；
  源码卡在媒体下方、媒体 rect 不变、下方块 top 下移；收起反向。
- 交互：点击源码钮展开（光标落源码框首行、可直接键入、一步撤销）；再点 / 关闭钮 / Esc 收起且
  光标移出；复制 → `Check` 1.5s 后回 `Copy`（`copied` 反馈）；点放大打开 viewer（图表矢量 /
  图片），滚轮 / 按钮缩放、拖动平移、Esc / 遮罩 / 关闭退出；点击按钮不落光标不拖选；键盘 ↑/↓
  进入折叠媒体块自动展开。
- 动效：手动步进时间采样 `source_reveal` 中间值（0→1 非瞬跳）、中途反向、`reduce_motion` 直切；
  展开期间媒体 item rect 稳定。
- 文案 / 无障碍：每个新按钮的 aria 名 = tooltip 文案（`action_label_key` 经 `Strings` 出中文 /
  英文）；Tab 可达、Enter / Space 激活；`reading_base/overlay.rs` 分支不 panic。
- viewer：`Lightbox` 打开图表后绘制 scale 变化不 panic；`paint_vector_asset(scale)` 像素/几何断言
  （1× 与 2× 尺寸关系）。
- 链接图片 / 徽标：悬停链接单图出 `Link` 钮 + tooltip；一排多徽标只有鼠标所在徽标出 `Link` 钮，
  移过另一个徽标按钮跟着切、画面不闪烁；点击后锚定浮层出现：标题「编辑链接」、名称/地址预填该
  徽标值、光标落在地址输入框且聚焦边框为 1px accent 蓝色发丝线（几何/像素断言）；三按钮右对齐
  （打开 / 移除 / 应用）；打开链接不调用真实浏览器（测试注入或仅断言协议门控 / 按钮禁用态）；
  移除 / 应用一步撤销并关闭面板 + 回焦；Esc / 外点取消不改文档；面板开着点另一徽标 `Link` 钮切换
  目标并预填新值、应用 / 移除只改该徽标；同排其它徽标不变；HTML 链接图无 `Link` 钮。

### 9.3 流程与门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、`cargo xtask selfcheck --perf --shots`、`bash scripts/check-size`、
  `bash scripts/check-secrets` 全通过。
- 视觉走查（standards/10 L2）：亮 / 暗两套主题下悬停按钮、焦点环、源码卡、复制对号、viewer、
  链接浮层（含输入框蓝色发丝线聚焦与三按钮右对齐）；
  所有者在真实渲染目测（A1~A9 验收清单见方案 §7）。
- 性能：长文档（现有 200KB / 1MB 基准 + 多公式 / 多图表文档）滚动与展开动效帧耗、缓存键数量
  检查；结构守卫保持（无自造 Motion / 排版 / 裸输入框）。

## 10. 风险、备选与实施顺序

1. **动画帧路径成本**：`UiState` 每帧变化使 `WindowKey.ui` 变、`try_scroll_layout` 不命中，走完整
   `layout()` 遍历（每块块缓存命中，仍是 O(块数) 查找 + 骨架重建）。若 3000 块文档动画帧超预算：
   备选把 `source_reveal` 从全局 `ui_signature` 拆出（窗口骨架不含它，仅块级 `BlockCacheKey` 含），
   `layout` 复用骨架、只重排变化块并重算后续 tops（`try_scroll_layout` 同款收尾）。先测再决定。
2. **中间进度缓存键**：每个动画帧生成新的 `BlockCacheKey` 变体；动画结束确保上一进度键不长期
   驻留（`CACHE_LIMIT` 兜底，必要时在 `layout` 收尾 prune 非当前 `used` 键）。
3. **无裁剪 API**：源码卡展开按进度裁高度 + 逐行显现（§4.2）；不引入 cpui 快照补丁；若视觉走查
   认为逐行显现生硬，再评估给 `Painter` 补裁剪并登记上游候选（先不改快照）。
4. **光标可达性**：折叠态媒体块无 spans，核心 `query::caret` 必须显式处理上下导航落点与关闭移出；
   实施时先补核心纯函数单测再接 app。图片源码（D2）先扩 `editable_pos` / `source_context` + 往返
   测试；若选只读则源码卡不排可编辑 spans、只生成复制按钮。
5. **多徽标悬停身份**：一排徽标共用同一段落源码块 → `hover_media` 序号仅排版期定位，命中 / 面板
   / 写回全部按单个徽标 `DocPos`；按钮伸出徽标的高度由命中区 ∪ 按钮 rect 兜住，避免跨徽标/闪烁；
   先补核心命中 + 事务单测（多徽标逐个）再接浮层。
6. **链接浮层与遮罩**：面板打开期间要同时支持「点另一徽标 Link 钮直接切换」与「点外部取消」——
   遮罩 pressed 时先查场景 `ImageLinkEdit` 命中再决定切换或取消；`open_in_browser` 只允许既有
   安全协议白名单，测试不启动真实浏览器。
7. 实施顺序：**核心契约（§3 / §4）→ app 展开集合与动效（§6.1）→ 悬停 chrome / 动作（§5 + §6.2）
   → 源码编辑闭环（§6.3）→ viewer（§8）→ 链接图片 / 徽标面板（§7）→ 回归与走查**；每批按
   M1 / M2 / M3 / M4 收口并经所有者实机验收（默认重建安装版、不升版本号）。
