# Phase 22 设计稿 00：编辑器媒体块交互（公式 / Mermaid 图表 / 图片）

- 状态：**二十轮修订已落（2026-12-25；八~十一轮所有者实机验收通过并重建安装版 `dist\aimio-md-0.1.0-setup.exe` 8,321,305 B；二~十五轮见下 + **十二轮**：图片 / 徽标蓝色焦点环贴合媒体本体；**十三/十五轮**：公式 / 图表环上下外扩 8z → 4z → 2z（与源码卡顶 8z 留 6z 缝）；**十四轮**：展开源码框内源码按语言语法高亮；**十六轮**：所有表格复制图标移到表格右上边外（纯图标；HTML 表格源码按钮在复制图标正下方同列堆叠；编辑/阅读、GFM/HTML 表统一）；HTML 表格内图片带可编辑 `<img>` 标签源码卡，表格单元格文字映射整块 raw 可直接原地编辑；**十七轮（验收反馈修复）**：HTML 表格链接之后 / `<br>` 分隔并跨行折行的文字同样可原地编辑；表外复制/源码图标按 `chrome_overhang` 扩宽绘制画布，图标真实绘制；**十八轮（页边距 24 + 滚动槽）**：表外复制/源码图标改贴表格右缘（不再 +4z，24 宽按钮落入右侧 24 页边）；**十九轮**：撤回滚动槽让位（左右对称，不扣滚动条）；**二十轮（页边 38）**：24×24 表外图标 + 滚动条 overlay 极限 12 + 保险 2 = 38，左右对称各留 38（`PAGE_MARGIN_X = 38`、`SCROLLBAR_OVERLAY = 14`；不启用 `scrollbar_gutter`、不扣槽），预览/双栏/编辑/翻译四页同步；**十二~二十轮已由所有者实机验收通过（2026-12-26，编辑页提升到可用，本轮长工作收口），安装版已重建 `dist\aimio-md-0.1.0-setup.exe` 8,328,582 B（2026-12-26 00:43:50，0.1.0 未升）**；后续 Block 4+ 下次继续）**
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
3. **统一媒体域 + 逻辑下沉（ADR-0016 / standards/11）**：全部媒体在 `typeset` 登记 `MediaSlot`
   （几何 / 能力 / 链接），按钮与块级胶囊为静态 `BlockChrome`，场景按瞬态 `UiState` 即时发射（不重排）；
   app 只留瞬态状态、动效采集、动作分发与绘制；悬停命中 / 动作契约 / 光标移出归核心。
4. **统一标准**：焦点环 1px `theme.accent` 像素对齐发丝线（`StrokeStyle::new(1.0)` + 0.5 对齐，
   ADR-0022 / component-standards §2）；公式 / 图表环横向取内容列全宽 + 上下外扩 2z（十五轮；与源码卡顶 8z
   留 6z 缝不叠边），图片 / 徽标环贴合媒体本体（外框 = 图片 rect、圆角 = 图片圆角，十二轮）；图标取
   `IconName::AngleBrackets` / `Expand` / `Close` / `Link`（16、`code_header_ink`）；动效只经
   `ui::motion::fold`（0.2s fold 档，`reduce_motion` 直达终态）；新按钮必须 aria_label + tooltip；
   不新增裸 hex / 裸时长 / 手写 `Motion::new`。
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
| 6. 带链接的图片 / 徽标 / 文字（十轮）：普通点击照常落光标编辑（不弹面板）；悬停显示气泡（链接地址 + 小字「按住 Ctrl 键可点击进入链接的地址」）；按住 Ctrl/Command 悬停变手型、点击打开链接（本地/网络统一）；所有行内徽标/图片带源码按钮与只读源码卡（一行多徽标共用卡位、按槽切内容） | `HitPayload::Link.url` / `ImageLinkOpen.url` → `hits::{hit_link_target, link_cursor, open_link_at, render_link_hint}`；`source_scan::markdown_image_sources` + `images::RowSource`；`MediaSlot.source` + `MediaSourceToggle`；`BlockUiState.source_media` 按槽切换 | A8 |

**边界**：
- 仅编辑态（`DisplayOptions.editing == true`）；阅读 / 译文 / 缩略图不生成源码卡、悬停 chrome、
  放大动作、链接编辑图标（`still` 模式同样不生成）。
  - **Q-226 注记**：代码块与 Mermaid 图表统一为代码家族卡片，预览/编辑/分栏/译文均生成顶栏 chrome
    （折叠、语言名、自动换行/横向滚动、复制）与悬停蓝色焦点环，Mermaid 另含放大显示（lightbox）；
    源码卡、源码按钮、链接编辑图标等其余媒体交互仍仅编辑态生成。Q-226 验收修正：编辑页 Mermaid
    展开源码改为图下方**同卡内联源码区**（1px 常规发丝分隔线，整卡外框/悬停环包住渲染 + 源码，
    不再使用独立源码卡）。
- 媒体范围（统一媒体域，全部登记 `MediaSlot`）：公式（`MathBlock`）；Mermaid（`CodeBlock{lang=mermaid}`
  与 `Diagram{kind=Mermaid}`）；全部图片语法——Markdown 独占 `BlockKind::Image`（源码卡可编辑，D2）/
  单图段落 / 徽标行，HTML 块 `<img>`/`<picture>`、行内 HTML `<a><img>`（`RawHtml` run 拆分）、表格
  单元格图片（槽 + 焦点环 + 放大 + 链接编辑）。**源码卡**：公式 / Mermaid / Markdown 独占图片
  沿用统一源码卡；**四轮**起 HTML 块默认渲染外观，块行右侧（表格改为表右上边外复制图标正下方同列堆叠）源码钮展开块级完整 raw，
  HTML 独占图片与 **HTML 表格单元格图片**媒体钮展开解析后的 `<img>` 标签源码；**六轮**编辑页全局不锁只读：HTML 块级 raw
  （含含图 / 表格块）与 `<img>` 标签源码均可编辑（标签卡映射整块 raw 偏移）；**十六轮**起 HTML 表格单元格文字映射整块 raw
  可直接原地编辑（含嵌套 `<strong>`/`<a>`/实体；非表格 HTML 渲染外观仍不可落光标）；行内 Markdown 图 / 徽标只读源码卡，
  GFM 表格图仍无媒体源码卡；行内公式保持锚定浮层，行内图片 / 引用图不弹顶部裸条（`ImageEdit` 移除）。
- **十轮链接交互标准**：链接浮层已整体移除；普通点击文字链接 / 图片 / 徽标照常落光标、选字、编辑（不弹面板）；悬停链接显示气泡（完整地址 + 小字 `richtext-link-ctrl-hint`「按住 Ctrl 键可点击进入链接的地址」）；按住 Ctrl/Command 悬停光标变手型，Ctrl+点击打开链接（`http(s)/mailto` 走 `open_in_browser` 白名单；非空 `LinkTarget::Url` 全识别，`media_card::linked_url`）。
- **十一轮链接打开方式（编辑页 Ctrl/Command+点击）**：打开目标分类纯逻辑归 `aimio_workspace::links::open_target(raw, current_document) -> OpenTarget`——`Url`（`http(s)/mailto`）→ 默认浏览器；`Anchor`（同文档 `#slug`）→ 当前窗口 `jump_to_anchor`；`Document { path, anchor }`（存在的相对 Markdown）→ **cpui 新窗口**打开目标文档，**不改当前窗口编辑状态**（新窗口独立 `App` 会话、进入所见即所得编辑页）；`LocalFile(path)`（存在的其它本地文件，如 PDF / 图片；**审计 36 Must 6 起收紧**：须位于当前文档目录内且为安全扩展名白名单，可执行/脚本/快捷方式与 `..`/UNC/绝对路径逃逸均 `Ignored`）→ 系统默认关联程序打开（Windows `ShellExecuteW("open")` / macOS `open` / Linux `xdg-open`）；`Ignored`（不存在、非白名单协议 `javascript:`/`file:`、无当前文档路径、越界/非白名单本地文件）→ 静默忽略。阅读页普通点击行为不变（仍同窗口导航 / 浏览器）。
- **多窗口会话（`richtext` 外 `doc_windows.rs`）**：`DocWindows { pending: Vec<{path, anchor}>, sessions: HashMap<Window, Box<App>> }`；Ctrl+点击只 `queue(path, anchor)`；主窗口下一帧 `ui.open_window(Window::named(("doc", n)), options)`（`decorations(false)` / `min_size` / `centered` / 独立窗口非 parent）+ 子 `App::new(None, mock, config.clone(), None, None, provider)`（`config_file=None` 不写盘避免并发覆盖、`startup_done=true` 跳过启动维护与 IPC）；`open_document(path)` 后 `layout=Preview`、`pending_anchor=anchor`、`offscreen_unlock=true`（解析就绪后自动解锁编辑页）；`App::ui` 首按 `ui.window()` 分派到子会话 `ui_frame`；`App::update` 回收 `app.windows()` 中已不存在的会话；`close_requested(window)` 按窗口分派 `handle_close_request`（子窗口未保存确认复用 `unsaved_dialog` + 当前窗口 `ui.request_close()`）。
- 点击由主画布 `richtext/hits.rs::{hit_link_target, link_cursor, open_link_at}` 与 `render_link_hint` 消费（`Action` 放大/源码钮优先；不盖透明 overlay，右键菜单/选区不受遮挡）；文字链接编辑保留 `Ctrl+K` / 右键顶部条（`links.rs`），不再有胶囊 `Link` 按钮。
- 不新增依赖、不改 cpui 快照、不改模型形状（仅新增纯事务与查询）；代码卡 / 表格 / 源码卡悬停胶囊
  一并改走同一瞬时 chrome 路径（修既有悬停重排卡顿）。

## 2. 后端归属判定（standards/11）

| 能力 / 数据 / 状态 | 能否脱离 UI 单测 | 归属 | 公开入口 / 数据所有者 |
|---|---|---|---|
| 媒体域统一注册与编辑态显示态排版（折叠、源码卡、`MediaSlot` 几何 / 按钮 / 环、`BlockChrome` 静态胶囊） | 能 | `aimio-markdown::typeset` | `media_card.rs::{register_media, finish_block_chrome}`、`source_box.rs` / `images.rs`、`types.rs::{MediaSlot, BlockChrome, LaidBlock.media/chrome}`；产物 `LaidDoc` |
| 媒体槽悬停命中（媒体本体 → 槽按钮 → hit_rect，含展开源码卡） | 能 | `aimio-markdown::query` | `query/media_hover.rs::media_hover_at`（按槽几何，body→buttons→hit_rect 优先序） |
| 动作枚举 / a11y 文案 key / 语义图标 | 能 | `aimio-markdown::scene` | `ActionKind` 新增 4 项；`IconName` 新增 `AngleBrackets`/`Expand`/`Close`；`scene/build_items.rs::action_label_key`、`build_hits.rs` |
| `RenderStyle.ui_accent`（焦点环色） | 能（数据字段） | core 定义，app 注入 | `typeset/style.rs::RenderStyle`；app `md_base/adapters.rs::render_style` 取 `ui::tokens::app_theme(is_dark,false).accent` |
| 语义图标 → cpui 图标 / Localizer 文案 | — | app 适配 | `md_base/paint.rs::cpui_icon`；`md_base/adapters.rs::Strings::text`；i18n 双语 ftl |
| 展开集合、动画进度、hover、复制反馈、动作分发、光标落入 / 移出 | 否（瞬态界面状态 / 编排） | app `richtext` | `RichEditorState.source_open`；瞬态悬停写入 `UiState` 顶层（`media_hover`/`block_hover` 等，不入缓存键）；`blocks.rs::{ui_state, apply_action, render_hits}`；`overlay.rs::paint_media_chrome` |
| 源码编辑纯逻辑（`BlockKind::Image` 纳入；关闭源码移出光标；折叠块上下导航落点） | 能 | `aimio-editor` / `aimio-markdown::query::caret` | `source_context`、`editable_pos`、`block_is_editable_area`；`query::caret` 新纯函数；`document::source::edit_source_block` 已支持 `source_text(Image)` |
| 放大 viewer、矢量缩放绘制 | 否（绘制 / 交互） | app `preview/lightbox.rs`、`md_base/paint.rs` | `Lightbox` 内容枚举扩 `Diagram`；`paint_vector_asset` 加 scale；资产仍是核心 `VectorAsset` |
| 图片链接查询 / 写回 / 移除（Markdown + HTML，名称 ↔ alt、URL、保留 title、引用转内联、校验） | 能 | `aimio-markdown::document` | `image_link_{context,set,remove}_at(doc, pos, index)`（旧无 index 委托 0；`image_link.rs` + `image_link_html.rs` 标签扫描 / 写回 + `image_link_runs.rs` 行内 `RawHtml` run 配对；自带实体解码不依赖 `semantic`）；`RichEditor::*_at`（`history`）；只改目标图片槽，一步撤销 |
| 链接命中 / 气泡与 Ctrl+点击 | 能（命中与打开逻辑）/ 否（提示与悬停交互） | `aimio-markdown::scene` + app `hits` | 槽 `MediaSlot.link` → `HitPayload::ImageLinkOpen`；文本 `HitPayload::Link.url`；app `hits::{hit_link_target, link_cursor, open_link_at, render_link_hint}`（i18n `richtext-link-ctrl-hint`） |
| 行内徽标/图片源码卡（十轮） | 能（源扫描、只读槽源码）/ 否（只读展示与按钮） | `aimio-markdown::typeset` + app `blocks` | `source_scan::markdown_image_sources` + `images::RowSource`；`MediaSlot.source` / `MediaSourceToggle`；`is_source_fold_block` 放行 Paragraph/Table；`toggle_source` 只读槽不落光标 |
| 源码卡语法高亮（十四轮） | 能（语言词法、token→主题色、带色合成原子与行内排版） | `aimio-markdown::render` + `typeset` | `render::highlight::{resolve_fence, highlight_source}`（语言表新增 `MERMAID`、`LATEX`，`Language.backslash_commands` 支持 `\cmd`）；`typeset/inline_flat.rs::synthetic_highlighted_at`（`FlatInline.color`）；`inline_spans.rs::text_atom_style` 用 `atom.color` 覆盖基础色；`media_card.rs::layout_source_card(..., language, ...)` + `source_language(kind, source)` |
| 表外操作列绘制扩宽 + `<br>` 跨行文字映射（十七轮） | 能（跨行 span 逐行覆盖、合成空格源占位、`chrome_overhang` 画布扩宽）/ 否（app 画布宽度与像素绘制） | `aimio-markdown::{semantic, typeset}` + app `richtext`/`reading_base`/`panes`/`translate_base` | `semantic/html/table.rs::push_space` 合成 `<br>` 空格带 `SourcePiece { len: 1, offset: None }`；`tree.rs::push_text` 合并前补齐 `last.text.len() - source 总长` 的 `None` 片段（保 text/source 等长，否则整段 `piece_text_source` 退化 Synthetic）；`layout_flow.rs` 对 `out.spans` 按 `html_table` 行逐段覆盖（`at` 前进找覆盖行），跨行折行 span 不再整段置 `Synthetic`；`LaidDoc::chrome_overhang(column)`（types.rs）求块级 chrome 右缘超出列宽最大值；编辑页 `richtext/mod.rs` 与阅读页 `reading_base/mod.rs` 以 `width + overhang.min(side_space)` 扩宽 `PaintConfig.width` / `ui.canvas`，`panes.rs`/`translate_base.rs` 向 `render_document` 传 `geo.side_space()` |
| 左右对称页边 38（十九/二十轮） | 能（几何左右对称、表外按钮贴右缘落入右 38 内侧 24、外侧 14 留给滚动条 overlay）/ 否（cpui 滚动条 overlay 实际绘制；按所有者口径不参与列居中） | `aimio-markdown::render::reading` + app 滚动壳 | **二十轮最终口径**：`render/reading.rs::PAGE_MARGIN_X = 38.`、`SCROLLBAR_OVERLAY = 14.`（24 图标 + 滚动条极限 12 + 保险 2）；`geometry()` 取 `margin = typo.page.margin_x.max(PAGE_MARGIN_X)`，`available = pane - margin×2`、`side_space = ((pane - column)/2).max(margin)`，列 + 两侧页边在整块 pane 内对称分配（全宽/窄窗左右各 38）；`reading_base/shell.rs::reading_scroll_shell` 与 `richtext/mod.rs` 编辑页 `ui.scroll()` 不启用 `scrollbar_gutter()`（滚动条 overlay 在容器右缘，不占列居中区）；`blocks_table.rs` 表复制/HTML 表源码钮 `btn_x = origin_x + min(total, width)` 贴表右缘，24 宽占右侧 38 的内侧 24，外侧 14 给滚动条（极限 12）与保险 2；预览/双栏右栏/编辑/翻译（`translate_base` 共用 `reading_scroll_shell` + `panes` 的 `geo`）同步。十八轮曾加 `SCROLLBAR_GUTTER = 14.0` 扣槽 + `.scrollbar_gutter()` 始终预留槽（左 24 右 38 不对称被否决）；十九轮撤回为对称 24；二十轮明确 24×24 图标 + 滚动条极限 12 + 保险 2 = 38，左右都留 38 |
| 表外操作列 + HTML 表格图片源码/文字原地编辑（十六轮） | 能（HTML raw 字节映射、表格 chrome 几何、悬停命中扩展）/ 否（app 点击分发） | `aimio-markdown::{semantic, typeset, query}` + app `hits/blocks` | `semantic/html/parse.rs::{TextNode, decode_text}` 保留 raw 源片段，`tree.rs::Piece.source` 经空白折叠仍逐字映射；`html_bridge.rs::{table_pieces_to_sourced, html_table_to_layout}` 表单元格 `PlacePath::Text` + `InlineSource::Text`，`LayoutCell.image_tags` 取 `html_image_tag_at`；`blocks_table.rs` 给单元格图片传 `RowSource`（可编辑/整表宽源码卡）并标记 `LaidLine.html_table`、把 `TableCopy` 纯图标贴 `border.right`（十八轮起不加 4z）；`media_card.rs::push_block_source_chrome` 在表复制图标正下方堆叠；`layout_flow.rs` 仅保留 `html_table` 行 spans 非 `Synthetic`；`query/caret.rs::hit_editable_pos` 放行 `source_card || html_table` 行；`query/mod.rs::interactive_block_at_inner` 接受 chrome 右缘外带（编辑/阅读 HTML 表可悬停复制） |

## 3. 显示态模型与契约

### 3.1 `BlockUiState` 与瞬态 `UiState`（核心）

```rust
pub struct BlockUiState {
    // 持久字段：code_unwrapped / copied / frontmatter_open / scroll_x / caret
    /// 源码卡展开目标：`None` = 块级源码（HTML）或唯一媒体槽；`Some(i)` = 第 i 个媒体槽。
    pub source_media: Option<u32>,
    /// 媒体块源码块展开进度（0..=1000 量化；0 折叠、1000 展开；中间值为动画帧）。
    pub source_reveal: u16,
}
```

- 量化 u16 保持 `PartialEq + Eq + Hash`（进入 `BlockCacheKey.ui` / 窗口签名）；1 步 = 0.1% 进度；默认 0 = 折叠；
  `copied` 复用为源码复制 1.5s 反馈（`RichEditorState.copied` 同一张表）。
- 目标辅助：`source_open_block()`（`reveal > 0 && target.is_none()`）与 `source_open_media(i, block_has_source)`
  （`Some(i)`，或普通媒体块 `None` 视作第 0 槽）；`LaidBlock.block_source` 标记本块有 HTML 块级源码卡。
- **悬停是瞬态**：`UiState` 顶层 `media_hover: Option<(BlockId, u32)>` / `media_action_hover`（媒体槽与
  槽按钮）与 `block_hover: Option<BlockId>` / `block_hover_action`（代码卡 / 表格 / HTML 块 / 源码卡胶囊）不进
  `BlockCacheKey` / 窗口签名；换悬停不重排（`LayoutCache.last_misses == 0`），只重发场景 chrome。
- `MediaSlot` / `BlockChrome` 随 `LaidBlock` 缓存复用：槽含 `kind/rect/chrome_rect/hit_rect/ring_rect/
  ring_radius/buttons/zoomable/source*/link`；胶囊含 `kind/rect/icon/text/fill/hover_fill/ink/visible`。
- `DisplayOptions` / `DisplayKey` 不需要新增字段（`editing` 已是显示键）。

### 3.2 `ActionKind` 新增（核心 `scene/mod.rs`）

| 变体 | 生成位置 | 语义 / 点击 |
|---|---|---|
| `MediaSourceToggle` | 媒体本体右上角 / HTML 块行右侧源码钮（折叠态 `AngleBrackets` / 展开态 `Close`） | 切换 `source_open` 目标：`payload` 空 = 块级 raw，`"i"` = 第 i 媒体槽 `<img>`（同目标再点收起） |
| `MediaSourceClose` | 源码卡右上角关闭钮（`Close`） | 收起（`source_open = None` + 渐退），与 `MediaSourceToggle` 展开态同效 |
| `MediaSourceCopy` | 源码卡头部复制钮（`Copy` → `Check`） | `ui.copy_text(payload)`；`payload` = 源码框文本（公式 `tex` 不含 `$$`；Mermaid 源码不含围栏；图片 `![alt](url)` 原文） |
| `MediaZoom` | 图表 / 图片右上角放大钮（`Expand`） | 打开 viewer（图表矢量 / 图片位图）；渲染未就绪 / 失败时不生成该钮 |

- `action_label_key`（`scene/build_items.rs`）：
  - `MediaSourceToggle`: scene 按 `source_open_block()` / `source_open_media(i, block_source)` 选 open / close 文案
  - `MediaSourceClose`: `richtext-media-source-close`
  - `MediaSourceCopy`: `copied` → `richtext-media-source-copied` / `richtext-media-source-copy`
  - `MediaZoom`: `richtext-media-zoom`
- i18n（`zh-CN` / `en-US` `editor.ftl` + `Strings::text`）：`查看源码` / `收起源码` / `复制源码` / `已复制` /
  `放大查看`（en-US：`View source` / `Collapse source` / `Copy source` / `Copied` / `Zoom in`）。
- `IconName`（核心 `scene/mod.rs`）加 `AngleBrackets`、`Expand`、`Close`、`Link`；app
  `md_base/paint.rs::cpui_icon` 一一映射 cpui 同名（`third_party/cpui` 均含）。
- 阅读覆盖层 `reading_base/overlay.rs` 的 `ActionKind` match 补空分支（阅读态不生成这些 Action）。
- **链接图片 / 徽标 / 文本命中（槽统一产出，不走 `ActionKind` 字符串 payload）**：
  - 槽 `MediaLink { pos, index, name, url }` 在编辑态 + 任意非空链接（本地/网络/锚点）登记；`scene::emit_media_chrome` 为槽本体发射 `HitPayload::ImageLinkOpen { pos, index, name, url }`（`slot.rect`，a11y Link 名 = 徽标 alt/URL）；**十轮不再发射胶囊 `Link` 按钮 / `ImageLinkEdit`**。
  - app `hits::{hit_link_target, link_cursor, open_link_at, render_link_hint}` 被主画布 `input.rs` 调用：悬停显示地址 + Ctrl 提示气泡，Ctrl+点击打开链接；普通点击照常落光标 / 选字；`Action` 按钮优先；不盖 overlay。
- **文案 key（`zh-CN` / `en-US` `editor.ftl` + `Strings::text`）**：十轮新增
  `richtext-link-ctrl-hint = 按住 Ctrl 键可点击进入链接的地址`（悬停气泡第二行；旧 `richtext-media-link-*` 保留未用）；
  `richtext-media-link-edit = 编辑链接`（历史 tooltip / aria；十轮起无胶囊按钮）、
  `richtext-media-link-name-label = 链接名称`、`richtext-media-link-apply = 应用链接`、
  `richtext-media-link-required = 请填写链接名称和链接地址`；
  复用既有 `richtext-link-url-label = 链接地址`、`richtext-link-remove-action = 移除链接`、
  `richtext-link-placeholder`（地址占位）；旧 `richtext-link-apply`（应用）保持不动。

### 3.3 `RenderStyle.ui_accent`

`typeset::RenderStyle` 新增 `ui_accent: Color`（与既有 `ui_foreground` 同模式）；app
`md_base/adapters.rs::render_style` 从 `ui::tokens::app_theme(is_dark, false).accent` 注入
`to_core_color(...)`。用于图表 / 图片（及 D3 决策后的公式）悬停焦点环 1px 描边；其它颜色全部复用 `DocumentColors` 既有 token
（`code_pill_fill` / `code_pill_hover` / `code_header_ink` / `code_copied_fill` / `code_copied_ink` / `code_fill` / `code_border` / `code_text`）。

## 4. 排版几何（核心 `typeset`）

### 4.1 折叠态（`source_reveal == 0`）

`layout_editing_block`（`source_box.rs`）对三类块的编辑态处理改为：编辑 / 阅读共用同一排版坐标（`LayoutCache::layout` 的 `running_y` 两态都从 0 起；**九轮**删除五轮的编辑态顶留 `8z`——公式 / 图表环上溢由共用 `page.top` 48px 与不裁剪自身的画布容纳，见 P-062；**十二轮**起图片 / 徽标环贴合媒体本体，不再上溢）：

- **公式 `MathBlock`**：走阅读态 `layout_math`（公式盒 rect / 基线 / 居中与阅读一致；失败仍走 `layout_fallback_source` 错误 + 源码卡常显）。不排源码卡、不生成源码 spans；登记 1 个槽。
- **Mermaid**（`CodeBlock{lang=mermaid}` 与 `Diagram{kind=Mermaid}`）：走阅读态 `layout_mermaid`（成功 = 居中图表画布
  `Item::Mermaid` + 上下 18z；失败 = 错误提示 + 源码回退卡常显）。
- **图片（全部语法共一路径）**：独占 `BlockKind::Image` 走 `layout_image_block`（源码卡可编辑，D2）；单图段落 / 徽标行
  （`layout_image_row`）与 HTML 块 `<img>`/`<picture>`、行内 `RawHtml` `<a><img>` 均逐图登记槽（`typeset/images.rs`、
  `layout_flow.rs`、`html_bridge.rs::object_anchor/image_tag`）；HTML 独占图槽带可编辑 `<img>` 标签源码与 raw 起点偏移（`html_image_tag_at(raw, ordinal)`）；**十六轮**起 HTML 表格单元格图片同样带可编辑 `<img>` 标签源码槽（`LayoutCell.image_tags` → `RowSource`，展开卡用整表宽落在表下），有槽（环 + 放大（就绪）+ 源码 + 链接编辑）；占位图 `zoomable=false`。
- **段落图片流（徽标）**：每张徽标单独成槽（焦点环 + 放大 / `Link`；无媒体源码卡）；徽标链共用段落源码块不影响按槽 `(DocPos, index)` 定位（§7）。
- **HTML 块（四轮 / 六轮 / 十六轮）**：编辑态始终按渲染外观（不再整块替换成源码框）；原始 raw 默认折叠在内容下方（`BuiltBlock.block_source`
  → `LaidBlock.block_source`），全部可编辑（含图 / 表格块不锁只读）；块行右侧源码钮 `BlockChrome(MediaSourceToggle, payload="")`
  展开 / 切换 / 收起（HTML 表格改在表右上边外复制图标正下方同列堆叠）；HTML 独占图与 HTML 表格单元格 `<img>` 标签源码由媒体源码钮展开（可编辑，映射整块 raw 偏移）。**非表格渲染外观 spans 模型在编辑态置 `Synthetic`（无模型映射），点击/键导航不落光标；源码卡 raw 行（`source_card`）与 HTML 表格单元格文字行（`html_table`，`PlacePath::Text` 映射 raw 字节）可编辑。**
- `Definition`（Phase-20 M2）与其它块族维持现有 `layout_editing_block` 处理不变；折叠态媒体块 `items` 与阅读态一致（悬停 chrome 由槽 / `BlockChrome` 在场景发射，见 §5）；**无**源码卡的 items / spans / leaves。

### 4.2 展开态：媒体上、源码卡下

统一源码卡 `media_card::layout_source_card`（由 `finish_block_chrome` 在展开时追加；**五轮**起媒体卡与 HTML 块级卡统一位置公式 = 当前块内容下边 `height + 8z * progress`）：

1. 媒体排版调用阅读态函数，拿到媒体高度 `media_h` 与媒体 rect（不变）。
2. 源码卡（统一组件，公式 / Mermaid / 图片 / HTML 块同款）：
   - 卡片：底色 `colors.code_fill`、1px `colors.code_border`（`inside: true`）、圆角沿用 `typo.code.fallback_radius`；宽度 =
     内容列宽（`width.max(40)`）、**无卡头 / 无分隔线**；卡高随源码行数自适应 `full_h = pad_y * 2 + content_h`（取消固定
     `28z` 卡头）；24×24 复制 / 关闭按钮位于右上角与首行源码同行（关闭距右 4、复制间距 4），首行正文让出按钮列
     （`inline::layout` / `wrap_styled` 支持仅首行收窄的 `first_line_width`），一行不够时在复制钮左侧折行、后续行恢复
     全宽；正文 mono 源码文本（`typo.code` 规格，`append_inline_impl` 映射 `PlacePath::Text` + `synthetic_text`）。
   - 卡片顶 = `height + 8z * progress`（当前块内容下边向下 8px；公式 / 图表 / 图片 / HTML 块级同一公式；**八轮**：编辑态独占图片与阅读态同排 alt 题注，题注计入块内容高）；下方块 tops 由块高累加。
   - 进度 `p = source_reveal / 1000.0`：`visible_h = full_h * p`；卡 `Fill`/`Border` 高度裁剪；复制 / 关闭按钮仅 `reveal == 1000`
     时进 `BlockChrome` 常显；正文 items 仅当底边 ≤ `visible_h` 发出（逐行显现，不依赖裁剪 API）；`spans`/`leaves`/模型映射仅
     `source_reveal == 1000` 完整发出（动画期间只读，见 §6.3）；编辑后内容高即时重排。
   - 返回块高 = `max(media_h, card_y + visible_h)`（保持媒体高度、源码卡展开后自然让位）。
3. HTML 块级 / `<img>` 标签源码卡（四轮 / 六轮 / 十六轮）：`ui.source_open_block()` 时同公式展开整列宽卡（`Path::Text`）；全部 HTML 块级 raw 可编辑（映射整块 raw；含图 / 表格块不锁只读）；HTML 独占图与 HTML 表格单元格（含头像/徽标）`<img>` 标签卡同样可编辑，`synthetic_text_at/synthetic_highlighted_at(source, base_offset)` 把模型偏移锚到整块 raw 的标签起点（`MediaSlot.source_offset`；表格图片槽 `source_x = 表 origin_x`、`source_width = 表 width`）；非表格渲染外观行不可落光标，源码卡 `source_card` 行与 HTML 表格文字 `html_table` 行可编辑（`hit_editable_pos` 接受二者）；与媒体卡互斥（只展开当前目标一张卡）。
4. `source_reveal` 中间值时媒体 `Item::Math` / `Item::Mermaid` / `Item::Image` 的 rect / 坐标 / 绘制内容**完全不变**（满足“媒体不动”）。

### 4.3 失败 / 未就绪态

- 公式渲染失败、Mermaid 解析失败：沿用现有 `layout_fallback_source` / `layout_mermaid` 失败分支
  （错误行 + 源码卡常显，不折叠）；不生成 `MediaZoom`；可选生成 `MediaSourceCopy`（沿用源码回退
  卡既有行为，不新增）。
- 图片未就绪 / 失败：沿用 `layout_image_block` 占位卡（高度不变）；不生成 `MediaZoom`；源码卡仍可展开（D2 可编辑时可直接改地址后重载）。

## 5. 悬停 chrome 与控件规格（核心绘制 + app 代理）

### 5.1 触发与可见范围

- 悬停瞬态（§3.1）：app `blocks::refresh_hover` 用上一帧 `laid` + `last_origin` 调 `query::media_hover_at(laid, pos)`
  （槽几何优先序：媒体本体 → 槽按钮 → 焦点环 `ring_rect`；源码卡展开态按钮常显，不再并入卡 bounding box），
  得 `Option<(BlockId, u32)>` 写 `ui.media_hover` / `ui.media_action_hover`；否则用 `query::interactive_block_at`
  （代码 / 表格 / **HTML 块**；阅读态还含带 chrome 的 HTML 表格）写 `ui.block_hover` / `ui.block_hover_action`（HTML 块行空白 → 块级源码钮）。
  表格复制/源码图标放在内容列右侧外：悬停查询接受到 chrome 最右缘（含表外边距按钮列），chrome 命中区可超出块高（堆叠源码钮）。
- 排版只算静态槽几何与 `BlockChrome`；`scene::build` 每帧按最新 `UiState` 发射可见 chrome 的
  DrawOp + HitRegion + A11y（`scene::emit_media_chrome`、`scene/build_chrome.rs::emit_block_chrome`），
  一次鼠标移动只重发场景、不重排（`last_misses == 0`）；画布 `.track_pointer()` 保证每帧 CursorMoved；
  `richtext/overlay.rs::paint_media_chrome` 画在图片之上（场景在图片之后声明画布）。
- 媒体槽命中区 = `rect ∪ ring_rect ∪ buttons`；多徽标逐槽 rect 命中，只对指针所在槽出 chrome；展开态
  （`source_reveal > 0`）环与按钮常显，不依赖悬停；HTML 图片源码卡展开后整列卡区域算块行悬停（块级钮可见、可切回 raw）。
- 代码卡 / 表格 / 源码卡胶囊同走 `BlockChrome` 瞬态路径（`ui.block_hover*` 换色显隐）；`render_hits` 仅在滚动视口内渲染透明代理。

### 5.2 控件几何与视觉

沿用代码卡胶囊色板（亮暗自动）：

| 控件 | 图标 | 盒 / 圆角 | 位置 | 颜色 |
|---|---|---|---|---|
| 媒体源码钮 / 收起钮 | 折叠：`AngleBrackets`；展开：`Close` | 24×24 / 6（`radius_sm` 档） | 槽按钮组按 `media_card::button_rects`：默认媒体 `chrome_rect` 右上内缩 8z；放不下时水平 / 垂直居中（避免小图 / 邻图重叠）；有 `source` 的槽有（含 HTML 独占图 `<img>` 可编辑源码） | 底不透明 `code_fill`；悬停不透明 `code_border_hover`（叠在徽标 / 图片上不透底）；图标 `code_header_ink`（16，`ICON_MD`） |
| HTML 块级源码钮 | `AngleBrackets` / `Close` | 24×24 / 6 | 非表格 HTML 块：行右侧（x = width − 24 − 4z；高块 y = 4z，单行文本垂直居中）；**HTML 表格（十六轮）**：表右上边外 `TableCopy` 图标正下方同列（x = copy.x，y = copy.y + 24 + 4z）；`BlockChrome.visible=false`，`ui.block_hover` 显隐；payload 空（块级目标） | 同上（不透明底，不露媒体透底） |
| 表格复制图标（十六轮 / 十七轮绘制 / 十八轮贴右缘） | `Copy`；`copied` 期 `Check` | 24×24 / 6，**无文字** | 表格右上边外贴表右缘：x = `origin_x + min(total, width)`、y = 表顶 `origin_y`（所有 GFM / HTML 表，编辑与阅读均如此；24 宽按钮正好占满列右 24px 页边，图标 16 居中自带视觉 4 间距）；`payload` = 前 `row_limit` 行 TSV；悬停显隐 / 复制反馈常显；**十七轮**：编辑页与阅读页绘制画布按 `LaidDoc::chrome_overhang(column).min(side_space)` 向右扩宽，表外图标（含 HTML 表源码钮）画进页边留白而非被列宽 canvas 裁剪；**二十轮**：列在 pane 内左右对称（不为滚动条单独让位），全宽/窄窗左右各 38（内 24 放表外 24×24 图标 + 外 12 滚动条极限 + 2 保险），表外 24 宽图标贴表右缘落入右 38 内侧 24；滚动条为 overlay 不参与列居中 | 底 `code_fill` / 悬停 `code_border_hover` / 图标 `code_header_ink`；`copied` 期 `code_copied_fill` + `code_copied_ink` |
| 放大钮 | `Expand` | 24×24 / 6 | 槽按钮组左邻（放大在左，间距 4）；仅 `zoomable` 槽有 | 同上 |
| 链接钮（十轮移除） | — | — | 不再发射：带链接图片/徽标整块供 Ctrl+点击与悬停气泡（`ImageLinkOpen`），槽按钮组只剩放大 / 源码 | — |
| 徽标链接钮 | `Link` | 24×24 / 6 | 与放大钮共用槽按钮布局（小徽标放不下时居中）；命中区并入该槽 `hit_rect`，不与相邻徽标串 | 同上 |
| 源码卡复制钮 | `Copy`；`copied` 期 `Check` | 24×24 / 6 | 卡片右上角与首行源码同行（关闭钮左邻，间距 4）；首行正文让出按钮列，换行恢复全宽；完整展开后由 `BlockChrome` 常显 | 底 `code_pill_fill` / 悬停 `code_pill_hover`；`copied` 期 `code_copied_fill` + `code_copied_ink` |
| 源码卡关闭钮 | `Close` | 24×24 / 6 | 卡片右上角最右（距右 4，与复制钮同行）；由 `BlockChrome` 常显 | 同上（非 copied 态） |
| 焦点环 | — | 1px 像素对齐发丝线（`StrokeStyle::new(1.0)`，坐标取整 + 0.5，宽高减 1） | 公式 / 图表 `ring_rect` 横向 = 内容列全宽、上下外扩 2z（十五轮；环底 = 内容底 + 2z，源码卡顶 = 内容底 + 8z，留 6z 缝不叠边）、圆角 8z；图片 / 徽标 / 表格图 `ring_rect` = `chrome_rect`（媒体本体，不外扩）、圆角 = 媒体自身圆角（十二轮） | app `overlay::paint_media_chrome` 用 `p.theme().accent` 描边（画在图片之上；非 `Item::Border`） |

- 媒体槽按钮由 `scene::emit_media_chrome` 按瞬时 `UiState` 生成 `HitRegion`（`HitPayload::Action`
  `{ MediaZoom / MediaSourceToggle }`，十轮起无 `MediaLinkEdit`）与
  `A11yRole::Button` + `Localizer` 名称；视觉由 app `paint_media_chrome` 画在图片之上。app
  `blocks.rs` 用透明 canvas 代理（`.focusable().keys(&[Key::Enter, Key::Space]).aria_role(Button)
  .aria_label(name)`）+ 悬停 `CursorIcon::Pointer` + `ui.tooltip(&resp, name)`；点击不落光标 /
  不开始拖选（`point_on_action` 覆盖）。
- 槽按钮条件：有 `source` 出源码钮、`zoomable` 出放大钮、有 `MediaLink`（任意非空链接，本地/网络）出 `Link` 钮；
  占位 / 未就绪图片不生成放大钮；同块多图逐槽独立按钮。
- 源码卡头按钮**完整展开后常显**（`reveal == 1000` 才 push 到 `BlockChrome`），不随悬停隐藏；动画中间进度
  （`0 < source_reveal < 1000`）不生成卡头命中，避免误点 / 光标落到未排好的源码框。
- 源码卡激活态：`BlockUiState.source_active`（光标在该块源码框且聚焦）为真且 `reveal >= 1000` 时边框改 1px
  `ui_accent` 发丝线（`inside: true` 像素对齐），失焦 / 移出恢复 `code_border`。
- 悬停徽标按钮：指针在按钮 rect 上仍视为悬停同一徽标（不切到相邻徽标、不闪烁）；移到另一徽标本体则 `media_hover` 切新槽、旧按钮消失新按钮出现（同帧切场景 chrome，不重排）。

## 6. 交互与源码编辑闭环（app `richtext` + 核心查询）

### 6.1 状态与动效（`RichEditorState`）

```rust
pub(crate) source_open: Option<BlockId>,          // 全页唯一展开源码的块；默认 None
pub(crate) source_fading: Option<BlockId>,        // 显式收起仍播渐退动画的块（切换其它块不设）
pub(crate) source_media: HashMap<BlockId, Option<u32>>, // 展开目标：None=块级/唯一槽，Some(i)=槽 i
```
- `richtext::render` 排版前：先按文档可折叠源码块（MathBlock / mermaid 块 / `BlockKind::Image` / `HtmlBlock`）retain 有效 id；
  全页单一动画 key `motion::fold(ui, "media-source", source_open.is_some())`，进度 0..1 量化 `source_reveal` 只挂到
  `source_open.or(source_fading)` 当前块；`source_media` 只保留当前 / 渐退块目标并写 `BlockUiState.source_media`。
- 单源码框（五轮）：打开新块 / 切到不同目标时 `source_fading = None`、旧块当帧不发光（核心不排旧卡高度，全页只显示
  一个源码框）；显式关闭（同目标再点 / 关闭钮 / Esc）置 `source_open = None` + `source_fading = Some(block)` 播放渐退，
  进度归 0 后清 fading 与 target；`reduce_motion`（`theme.motion == 0`）直达终态；`focus_reset` / `clear` / `blur()` 清空三字段。
- 性能：动画期间 `ui_signature` 每帧变化会走完整 `layout` 路径（块缓存命中其余块），见 §10 风险；动画结束进度恒 1/0 后签名稳定。

### 6.2 动作与光标

- `blocks::render_hits` / `apply_action` 新增分支（编辑页）：
  - `MediaSourceToggle`（payload 空 = 块级 target，`"i"` = 媒体槽 i）：当前 `source_open == Some(block)` 且同 target →
    收起；不同目标或不同块 → 立即替换（HTML 块级 raw ↔ `<img>` 标签、logo 块 ↔ 文本块；旧卡立即收起不共存，
    `source_media` 只留新块；全页最多一个源码框）。全部源码目标可编辑（六轮不锁只读）：光标落到目标源码起点 `offset`（媒体 / 图片 0；
    HTML `<img>` 标签卡 = `MediaSlot.source_offset` 整块 raw 标签偏移）；收起时若光标在该块内，核心纯函数移到块后最近可编辑位置。
  - `MediaSourceClose`：同收起逻辑；`MediaSourceCopy`：`ui.copy_text(payload)` + `copied.insert(scope, now +
    COPY_FEEDBACK)` + `request_repaint_after`；`MediaZoom`：打开 viewer（§8），不改文档 / 选区。
  - 按下不抢焦 `ui.focus(canvas)`：仅动作激活且未打开面板（`MathEdit`/`link_edit` 等）时置 `refocus` 回焦；
    `MediaSourceToggle` 不改 `follow`，修复点击源码 / 放大导致页面跳回文首。
- 键盘进入折叠媒体块：`query::caret` 上下导航落该块 `Path::Text offset 0`；`input.rs` 检测折叠媒体块自动插入
  `source_open` + `source_media=Some(0)`（动画到位后可编辑）；HTML 块不自动展开（保持默认折叠）。原
  `html_head_at`（点击渲染 HTML 落块首自动显源码）删除：点击渲染文本不展开、不落光标。
- `Esc`：光标在该块 `Path::Text` 且无浮层 / 菜单 / 斜杠时收起源码并移出光标（保持既有浮层 Esc 优先）。
- 点击媒体本体：不展开源码、不弹 viewer（D5）；图片 / 引用图不再弹顶部裸条（`ImageEdit` 移除），点击落光标
  或走对象命中；链接打开走 Ctrl+点击（十轮），链接文字普通点击落光标编辑；`inline_edit::open_at` 仅对行内公式打开锚定浮层。
- 点击源码框文本进入源码编辑（落光标）；激活态由 `ui_state` 置 `source_active`，边框显示蓝色焦点环；全部源码框都可编辑（不锁只读）。
  **HTML 表格单元格文字原地编辑（十六轮 / 十七轮）**：HTML `<table>` 单元格文字/链接的模型映射直接指向 `HtmlBlock.raw` 字节偏移
  （`PlacePath::Text`），`LaidLine.html_table` 标记这些行；点击单元格文字落光标到 raw 对应偏移，键入/删除/撤销经现有
  `source_context` + `edit_source_block` 整体写回整块 raw（嵌套 `<strong>`/`<a>`、实体 `&amp;` 与空白折叠均逐字映射）。
  **十七轮**：`<br>` 产生的合成空格带长度占位，`push_text` 合并时补齐缺额，使拼合后的文本 atom 源片段总长等于文本长；
  折行产生的跨行 span 按 `html_table` 行逐段覆盖判断（不再因整段不落入单行而置 `Synthetic`），链接之后跨行折行的正文
  同样可落光标写回。
  **非表格 HTML 渲染外观仍不可落光标**：编辑态 HTML 渲染 spans 模型置 `Synthetic`（仅 `html_table` 行覆盖的 spans 保留 `Consecutive`），
  `hit_editable_pos` 对 HtmlBlock 仅接受 `source_card || html_table` 行，点击非表格预览文本不落光标、不改 raw。

### 6.3 源码编辑

- 展开态（`source_reveal == 1000` 后）复用既有源码卡的模型映射与 `input_source`/`input.rs` 源码框
  路径：输入 / 换行 / 选区 / 剪切 / IME / 撤销与公式 / Mermaid 既有源码框一致；编辑后内容高度即时
  重排（完整展开状态不再按进度裁剪）。
- **图片块源码（D2 = 可编辑）**：`aimio-editor::source_context` 扩 `BlockKind::Image { source }`；
  `query::caret::{editable_pos, block_is_editable_area}` 放行 `BlockKind::Image` 与 **全部 `HtmlBlock`**（六轮不锁只读）；`source_context`
  对 HtmlBlock 返回整块 raw，`edit_source_block` 写回；HTML `<img>` 标签卡（含 **十六轮** HTML 表格内图片）以 raw 偏移编辑同一块 raw；
  **十六轮** HTML 表格单元格文字行（`html_table`）同样以 raw 偏移可编辑（`source_card || html_table` 行放行；非表格渲染行仍 `Synthetic` 不可落光标）；
  导出 / 重导入往返一致，一步撤销。
- Mermaid 源码卡不再显示语言 pill / 代码卡头；源码原文复制不含围栏；图片 / 图表重渲染走既有 `LayoutCache` 媒体缓存与 `media_requests`。
- **源码卡语法高亮（十四轮）**：`layout_source_card` 按源码语言调 `render::highlight::highlight_source` 生成 token，由 `inline_flat::synthetic_highlighted_at` 切成带 `FlatInline.color` 的合成原子（`TokenKind::Text` 与非 token 间隙用 `colors.code_text`，其余取 `DocumentColors.syntax.of(kind)`，亮/暗主题自动跟随）；语言判定 `source_language(kind, source)`：`MediaKind::Math` → `latex`、`MediaKind::Mermaid` → `mermaid`、HTML 块级 raw 固定 `html`、图片槽源码按 trim 开头 `<` 判 `html`（`<img>`/行内 `<a><img>` 标签）否则 `markdown`（`![alt](url)` / 徽标源码）。高亮只改每个文本 span 的颜色，`temp.text` / spans / leaves / 模型偏移（`offset + 字节位置`）与源码编辑、选区、撤销、写回全部不变。语言表新增 `LATEX`（`line_comments: %`、`backslash_commands`：`\cmd` 关键字、`\%`/`\\` 等转义成对跳过）与 `MERMAID`（关键字/方向 builtin、`%%` 行注释），`resolve_fence` 可识别 `latex`/`tex`/`ltx` 与 `mermaid`/`mmd`；未知语言仍回退基础色（`FlatInline.color = None`）。

## 7. 链接交互与徽标源码卡（十轮取代七轮链接浮层）

### 7.1 编辑页链接标准（十轮）

- **链接浮层已整体移除**（删除 `richtext/media_link.rs`、`RichEditorState.image_link_edit`、胶囊 `Link` 按钮与 `ImageLinkEdit` 发射）：普通点击带链接文字 / 图片 / 徽标照常落光标、选字、编辑，不再弹任何面板；文字链接编辑保留 Ctrl+K / 右键顶部条（`links.rs`）。多目标浮层（文字 / 徽标 / 图片）的全窗遮罩与主画布 early-return 在同帧争抢点击、吞点击与 `refocus` 旧光标是根因（P-064）。
- **悬停气泡**：悬停链接文字或带链接图片/徽标 → `hits::render_link_hint` 在链接下方 8px 显示气泡（放不下翻上方、clamp 窗口、无响应不挡点击）：第一行链接地址（13px 单行截断），第二行小字 `richtext-link-ctrl-hint`（「按住 Ctrl 键可点击进入链接的地址」，11px 次要色）。地址取 `HitPayload::Link.url` / `HitPayload::ImageLinkOpen.url`。
- **Ctrl/Command + 点击打开**：`ui.input().command` 按住时悬停链接光标变 `Pointer`；按下帧不落光标/不拖选（`input.rs` `ctrl_on_link`），点击帧 `hits::open_link_at` 按 `aimio_workspace::open_target` 分类执行（十一轮）：`Url`（`http(s)/mailto`）→ `open_in_browser` 安全白名单；`Anchor` → 当前窗口跳锚点；`Document { path, anchor }`（相对本地 Markdown）→ `doc_windows.queue` → cpui 新窗口独立 `App` 会话以编辑页打开（不改当前窗口编辑状态）；`LocalFile(path)`（文档目录内、安全扩展名白名单的 PDF / 图片 / 纯文本等本地文件，审计 36 收紧）→ `open_in_default_app`（Windows `ShellExecuteW("open")` / macOS `open` / Linux `xdg-open`，不走 shell）；`Ignored`（不存在、非白名单协议、无当前文档路径、越界/非白名单本地文件）静默忽略。命中链接消费点击（不落光标）。
- 识别范围不变：非空 `LinkTarget::Url`（本地相对/绝对、网络、锚点，`media_card::linked_url`）；HTML 表格/混合段落徽标补 `FlatInline.link`；`HitPayload::ImageLinkOpen { pos, index, name, url }` 编辑态每槽始终发射（整块图片 rect，a11y Link 名 = 徽标 alt/URL）；`HitPayload::Link` 所有文本链接（含 `edit: None` 系统链接）都可气泡 / Ctrl 打开。

### 7.2 行内徽标 / 图片源码卡（十轮）

- 每个行内徽标 / 图片槽带源码按钮 `MediaSourceToggle` 与源码卡：`typeset/source_scan::markdown_image_sources(raw)` 从段落原文（`LayoutBlock.source` 范围）按出现顺序提取 Markdown 图片、链接包图 `[![alt](src)](url)`、引用式与行内 HTML `<a><img></a>` / `<img>` 片段；`images::RowSource { text, offset, editable }` 传入槽。Markdown 行内源 `editable = false`（只读展示 / 复制，不落光标、不进源码框 spans）；HTML 块 `<img>` 标签源码保持 `editable = true`（映射整块 raw 偏移，可编辑）。
- **一行多徽标共用卡位、按槽切内容**：同段/同块多槽共用 `finish_block_chrome` 的块下卡位 `height + 8z * progress` 与 `BlockUiState.source_media = Some(index)`；点不同徽标源码按钮只切换卡内容（位置、块高不变，不重播展开动画；`media_reveals` 单一 `media-source` key 保持展开进度），同目标再点收起；`is_source_fold_block` / `media_reveals` 放行 `Paragraph` / `Table`；`toggle_source` 对只读槽不 `select_caret`。
- 核心事务（七轮保留，CLI / 将来入口）：`image_link_context_at/set_image_link_at/remove_image_link_at`、`html_text_link_context/set_html_text_link/remove_html_text_link`、`inline_html_link_context/set_inline_html_link/remove_inline_html_link` 与 `LinkEditTarget` 元数据保留；行内 Markdown 徽标源码卡编辑（原文子串写回）留后续，GFM 表格内图片暂无源码卡（边界）；**十六轮** HTML 表格内图片已带可编辑 `<img>` 标签源码卡（整表宽落在表下），HTML 表格文字直接映射 raw 可原地编辑。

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
- 打开图片：`open_media_zoom(app, scene, block, media_index)` 按槽 rect 在场景 ops（递归 `Clip`）或
  `HitPayload::ImageLightbox` 找资产（Vector / Raster / Gif），复用既有 lightbox 路径；打开不 follow、
  滚轮缩放不带动页面滚动（`scrolled_media_zoom_keeps_scroll` 回归）。

### 8.2 绘制与交互

- 图表矢量按 viewer 当前 `scale = draw_scale((vector.width, vector.height), window, zoom)` 重绘：
  `paint_vector_asset` 新增 `scale: f32` 参数（或 `paint_vector_asset_scaled` 包装），对
  `Fill/Outline/Polygon/Lines/Polyline` 的坐标、圆角、线宽/虚线、以及 `Text` 的坐标与 `FontSpec.size`
  统一乘 `scale`（既有调用方传 `1.0` 零行为变化）；字体仍走 `cpui_font`，3× 内保持清晰。
- 其余交互与既有图片 lightbox 完全一致：全窗 `scrim`、居中、1x 适配（只缩小不放大）+ `zoom`
  1x–3x、滚轮缩放、底部按钮（缩小 / 百分比 / 放大 / 1x）、放大后拖动平移 + 边界钳制、
  Esc / 点遮罩 / 右上关闭按钮退出、`ui.tooltip` 文案沿用 `preview-lightbox-*`。
- 图表 viewer 顶/底控件布局与图片一致（不新造工具栏组件）；图片与图表共用 `apply_zoom` / `clamp_pan` / `draw_scale` 纯函数与既有单测。
- 放大失败 / 资产缺失（如图表未成功渲染则本来就不生成 `MediaZoom`）：动作忽略，不崩溃。

## 9. 测试与验收

### 9.1 核心单测（`aimio-markdown` / `aimio-editor`）

- `typeset`：`editing=true` + `source_reveal=0` 时 MathBlock / Mermaid / Image / HtmlBlock 无源码框 items
  与 spans（八轮起编辑态独占图片与阅读态同排 alt 题注；`linked_badge_caption_shows_in_editing_like_reading` 锁定链接包图徽标题注两态一致）；`source_reveal` 0 / 500 / 1000 块高单调递增、
  媒体 item rect 不变、源码卡距媒体视觉框 8px 且无卡头分隔线（`source_card_is_8px_below_media_...` /
  `image_source_card_is_8px_below_image_...`）；1000 时源码卡完整含复制 / 关闭 chrome（payload = 源码原文）
  与可编辑 spans、`source_active` 时边框 1px accent；进度中间值只读；失败回退；`source_reveal` 进缓存键；五轮新增
  `source_card_buttons_share_first_line_and_text_wraps_before_them`（单行同行按钮 / 首行避让 / 次行全宽）与
  `editing_and_reading_share_same_top_without_ring_inset`（九轮：两态 `tops[0]=0`、`total_height` 相等；十二轮：独占图片环贴合图片本体 `ring_rect == rect`、圆角 = 图片圆角、不再上溢）；`phase22_badge_sources` 断言行内徽标槽 `ring_rect == rect` 且圆角跟随徽标圆角；`phase22_media_blocks` 公式槽断言（环横向 = 400 列宽；十五轮起环上下只外扩 2z：`ring_rect.y = chrome_rect.y - 2`、`ring_rect.height = chrome_rect.height + 4`，环底与源码卡顶（内容底 + 8）差 6 不重叠）；`phase22_media_blocks::source_cards_highlight_syntax_with_theme_colors`（十四轮：公式 `\frac` 关键字色 / `%` 注释色、Mermaid `graph` 关键字色 / `%%` 注释色、HTML 块 raw 标签出现语法色且原文完整；`phase22_source_card` 展开态断言 Markdown 图片源码卡出现非 `code_text` 语法色；`render::highlight::common_languages_produce_tokens` 断言 Mermaid/LaTeX 词法、`\%` 转义不成注释、未知语言仍 `None`）；新增 `tests/phase22_align.rs` 4 条（无 align 文档段落徽标 / HTML 徽标 / 独占徽标左对齐；`<div align=center>` 居中；`<p align=center>` 居中且不泄漏到后续 Markdown；`editing_and_reading_share_block_heights_for_baseline_blocks` 编辑 / 阅读逐块同高同顶守卫；P-063）。
- `phase22_html_source.rs`（四轮 / 六轮 / 十六轮 Block 1/2）：HTML 块默认绑定渲染外观；块级按钮在行右侧、媒体按钮在放大旁；
  `source_media=None` 展开完整 raw、`Some(0)` 展开解析后 `<img>` 标签（两者均可编辑：`ModelMap::Consecutive`，标签卡映射整块 raw 偏移）；
  非表格渲染文本点击不落光标；**十六轮** `html_table_text_is_directly_editable_and_block_source_card_stays_editable` 锁定 HTML 表格渲染文字
  直接映射 raw 可落光标且展开 raw 卡后仍可编辑；独立场景标签随当前目标切换；`media_hover_button_tokens_are_opaque` 锁定悬停胶囊不透明底。
- `phase22_table_actions.rs`（十六轮 3 条 + 十七轮 1 条）：HTML 表复制/源码图标在表右边外同列上下堆叠（纯图标）、悬停命中可越出内容列且覆盖表外按钮；
  GFM 表复制图标同样移到表外右侧、阅读态悬停可命中并保留 copied a11y 名；HTML 表格单元格文字经嵌套 `<strong>`/`<a>`/实体
  `&amp;` 逐字映射 raw（`caret_rect` ↔ `hit_editable_pos` 往返），非表格 HTML 渲染文字仍不可落光标；**十七轮**
  `html_table_br_separated_text_keeps_raw_mapping_across_wrapped_lines` 锁定 Kestray 表格 `<br>` 后正文（跨行折行 span）映射 raw
  且可点击命中，并断言 `LaidDoc::chrome_overhang` 等于表外图标右缘超出列宽；**十八轮** 复制图标贴表右缘
  （`x = border.right`）、`right = 列宽 + 24` 占满右侧 24 页边；core `render/reading.rs::geometry_tests` 断言左右对称
  （`2 * side_space + column == pane`）与 `PAGE_MARGIN_X = 38` / `SCROLLBAR_OVERLAY = 14`：标准 1400 窗 `side_space = 290`、
  全宽 1400 列 `1324` 且 `side_space = 38`、窄 600 列 `524`、分栏 700 列 `624`（二十轮口径；十八轮扣 14 槽的
  283/1338/538/638 与十九轮对称 24 的 1352/552/652 已取代）。
- `scene` / `build_chrome`：4 个 `ActionKind` 与媒体槽按钮按瞬时 `UiState`（`media_hover` /
  `block_hover` / `*_action_hover`）发射 HitRegion / A11y 与换色；`IconName`（含 `Link`）映射；
  `MediaLinkEdit` 命中为 `HitPayload::ImageLinkEdit { pos, index, name, url }`；代码 / 表格悬停胶囊
  场景换色断言（`m2_code_table.rs::code_hover_chrome_is_ephemeral_and_recolors_in_scene`）。
- `query`：媒体块悬停命中（媒体 rect 内 / 外、源码卡内、整行空白不命中）；折叠媒体块上下导航
  落点与关闭源码后光标移出纯函数。
- `aimio-editor`：`source_context` / `set_source_block` 对 `BlockKind::Image` 的插入 / 删除 / 选区 / 撤销；
  全部 HTML 源码可编辑（`source_context` 返回整块 raw、`editable_pos` / `block_is_editable_area` 放行 HtmlBlock），
  非表格渲染外观不可落光标、HTML 表格文字行可落光标（`hit_editable_pos` 接受 `source_card || html_table` 行）。
- 链接图片 / 徽标：
  - `image_link_context_at`：单图链接、徽标链逐徽标各自 alt/url、引用式链接解析、非图片/无链接报错、
    非 http(s) 不出按钮；`phase22_html_media.rs` 覆盖行内 `<a><img>` 拆分 run、`<picture>` 块编辑 /
    移除保留 source、裸 HTML 块 `<img>` 序号与槽映射（`skip_tables`）。
  - `set_image_link_at`：名称写回 alt、URL 写回外层链接、保留链接 title、Ref 应用转 Inline、空/非法
    字段报错、只改目标徽标、导出→重导入往返一致、一步撤销；HTML `href`/`alt` 转义与实体解码往返。
  - `remove_image_link_at`：Markdown 清外层链接、HTML 去外层 `<a>` 保留 `<img>`/`<picture>`；一步撤销。
  - `typeset` / `scene` / `query`：`MediaLinkEdit` 只在编辑态 + 网络链接 + 槽按钮生成；`ImageLinkEdit`
    携带 `DocPos`/`index`/alt/url（同段多图按序号区分）；非网络链接不产出；`IconName::Link` 映射。
  - `html_image_blocks_expose_folded_sources_including_table_cell_images`：HTML 图片块默认折叠但带块级 raw 与
    可编辑 `<img>` 标签源码槽；展开块级复制完整 raw、展开媒体复制 `<img>`；**十六轮** HTML 表格内图同样有可编辑
    `<img>` 标签源码、整表宽源码卡（`source_x=0/source_width=400`）与源码钮；GFM 表无媒体槽 / 源码钮 / 源码卡；Markdown 独占图片保留可编辑源码。七轮 `phase22_links.rs` 6 条：第 3 块本地/网络
    文字链接编辑目标与写回；Markdown/表格/行内 HTML 徽标链接识别与写回/移除；`<sub>` 行内 HTML 文本链接；表格
    正文链接 ordinal（含空文本 `<a>` 占位）；场景 `HitPayload::Link.edit` / `ImageLinkOpen` 命中。

### 9.2 App Harness（`aimio-app`）

- 几何：悬停媒体本体显出按钮（位置 / 尺寸 / 图标）与焦点环；移出即隐；展开后按钮变 × 且常显；
  源码卡距媒体视觉框 8px、无分隔线、媒体 rect 不变、下方块 top 下移；收起反向；悬停帧
  `cache.last_misses == 0`（媒体 / 代码 / 表格均为瞬时 chrome，不触发布局重排）。
- 交互：点击源码钮展开（光标落源码框首行、可直接键入、一步撤销）；源码框激活时边框为 accent 蓝环，
  点外部 / 移出恢复常态；再点 / 关闭钮 / Esc 收起且光标移出；复制 → `Check` 1.5s 后回 `Copy`
  （`copied` 反馈）；点放大打开 viewer（图表矢量 / 图片），滚轮 / 按钮缩放、拖动平移、Esc / 遮罩 /
  关闭退出；点击按钮不落光标不拖选、不跳回文首（滚动保持 `scrolled_media_hover_and_action_click_keeps_scroll`
  / `scrolled_media_zoom_keeps_scroll`）；键盘 ↑/↓ 进入折叠媒体块自动展开。
- 动效：手动步进时间采样 `source_reveal` 中间值（0→1 非瞬跳）、中途反向、`reduce_motion` 直切；
  展开期间媒体 item rect 稳定。
- 文案 / 无障碍：每个新按钮的 aria 名 = tooltip 文案（`action_label_key` 经 `Strings` 出中文 /
  英文）；Tab 可达、Enter / Space 激活；`reading_base/overlay.rs` 分支不 panic。
- viewer：`Lightbox` 打开图表后绘制 scale 变化不 panic；`paint_vector_asset(scale)` 像素/几何断言
  （1× 与 2× 尺寸关系）。
- 链接与徽标源码卡（十轮；旧七轮浮层用例已删除，核心链接事务单测保留）：`tests_phase22_links.rs`
  3 条——悬停文字 / 徽标 / HTML 图片链接显示地址 + `richtext-link-ctrl-hint` 气泡、移出消失；普通点击
  链接文字落光标可编辑且 `Ctrl+K` 顶部条仍打开；普通点击徽标不打开链接；Ctrl+点击本地徽标 → 新窗口子会话
  （主窗口文档/内容不变）；`ctrl_click_local_markdown_opens_new_window_editing_without_touching_current_editor`
  驱动子会话直到读盘落地 → 自动解锁进入编辑页并显示目标文档，主窗口内容/路径不变；核心
  `aimio-workspace::links` 单测 `open_target_classifies_urls_markdown_and_local_files` 覆盖 URL 白名单 /
  锚点 / Markdown / 本地文件（PDF、百分号编码、`#fragment`）/ 忽略（`javascript:`、`file:`、盘符绝对路径、
  不存在、无当前文档路径）；`badge_source_buttons_expand_shared_card_and_switch_by_badge`：悬停出源码按钮、
  同段两徽标切换源码卡位置不变/内容切换、同目标再点收起；核心 `phase22_badge_sources.rs` 2 条 +
  `source_scan` 单测 1 条（Markdown 链接包图/引用式/行内 `<a><img></a>` 原文源码只读、HTML 块 `<img>`
  标签仍可编辑；同段两徽标卡位与块高一致、内容按 `source_media` 切换）；
  点击行内图片 / 引用图不弹顶部裸条（`inline_image_click_no_longer_opens_bare_edit_bar`），行内公式浮层保留；
  HTML 块（四轮）：`phase22_html` 用例覆盖 ArcMD Block 1（行悬停右侧块级钮展开完整 raw、图片悬停按钮展开
  `<img>` 标签、切回与再点收起、悬停 `last_misses == 0`）与 Block 2（默认渲染、点渲染文本不展开、块级钮展开可
  编辑 raw 并写回/撤销/Esc 收起回下一块）；`markdown_tables_stay_media_only_without_source_card` 锁定 GFM 表无源码；
  五轮新增 `opening_another_block_source_replaces_the_previous_card_only`（单源码框切换旧卡当帧消失）；六轮
  `html_image_block_sources_are_editable_including_img_tag`（块级 raw 与 `<img>` 标签卡点击 / 键入写回）与
  `html_table_with_images_expands_editable_raw_and_writes_back`（含图表格块级 raw 可编辑，不锁只读）；**十六轮**
  `kestray_table_text_edits_in_place_and_images_and_outside_buttons_work`（Kestray 表格：表外复制/源码图标悬停与点击、
  表格链接文字及 **十七轮** `<br>` 后跨行正文原地键入写回撤销、头像/徽标图片源码卡按槽切换并落 raw 标签偏移；
  **十七轮** 悬停表外复制图标后快照断言按钮中心 16×16 有深色图标像素——画布不扩宽时该断言失败；**十八轮** 切
  `BodyWidth::Full` 后复制按钮右缘 ≤ `col_w + 24`；**二十轮** 断言 `PAGE_MARGIN_X == 38`、`col_x == 38`、左右对称
  `2 * col_x + col_w == 窗口宽 − 侧栏宽`）；`reading_base/tests.rs`
  `base_html_table_copy_icon_outside_table_still_copies_in_reading`（阅读态 HTML 表外复制图标可悬停点击复制 +
  **十七轮** 同样快照深色图标像素断言 + **二十轮** 窄窗断言复制图标右缘 ≤ `窗口宽 − SCROLLBAR_OVERLAY(14)`，
  即外侧 12 滚动条极限 + 2 保险完整留给 overlay）。

### 9.3 流程与门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、
  `cargo xtask selfcheck --perf --shots`、`bash scripts/check-size`、`bash scripts/check-secrets` 全通过。
- 视觉走查（standards/10 L2）：亮 / 暗两套主题下悬停按钮、焦点环、源码卡、复制对号、viewer、
  链接悬停气泡（地址 + Ctrl 提示小字）与 Ctrl+点击手型光标、徽标只读源码卡；
  所有者在真实渲染目测（A1~A9 验收清单见方案 §7）。
- 性能：长文档（现有 200KB / 1MB 基准 + 多公式 / 多图表文档）滚动与展开动效帧耗、缓存键数量
  检查；结构守卫保持（无自造 Motion / 排版 / 裸输入框）。

## 10. 风险、备选与实施顺序

1. **动画帧路径成本**：`UiState` 每帧变化使 `WindowKey.ui` 变、`try_scroll_layout` 不命中，走完整
   `layout()`（块缓存命中，仍 O(块数) 查找 + 骨架重建）；若 3000 块动画帧超预算，把 `source_reveal`
   从全局 `ui_signature` 拆出只重排变化块（先测再决定）。
2. **中间进度缓存键**：每个动画帧生成新的 `BlockCacheKey` 变体；动画结束确保上一进度键不长期
   驻留（`CACHE_LIMIT` 兜底，必要时在 `layout` 收尾 prune 非当前 `used` 键）。
3. **无裁剪 API**：源码卡展开按进度裁高度 + 逐行显现（§4.2）；不引入 cpui 快照补丁；若视觉走查
   认为逐行显现生硬，再评估给 `Painter` 补裁剪并登记上游候选（先不改快照）。
4. **光标可达性**：折叠态媒体块无 spans，`query::caret` 显式处理上下导航落点与关闭移出；图片源码
   （D2）已扩 `editable_pos` / `source_context` + 往返测试。
5. **多徽标悬停身份**：一排徽标共用段落 → 槽序号仅定位悬停 / 绘制与源码卡按槽切换（`source_media`）；
   小徽标按钮居中（`button_rects`）避免外溢串项；核心命中 + 源码卡切换单测覆盖。
6. **链接浮层移除（十轮 / P-064）**：多目标浮层（文字 / 徽标 / 图片）的全窗遮罩与主画布 early-return
   同帧竞态、吞点击与 refocus 旧光标；改为普通点击落光标编辑 + 悬停气泡 + Ctrl/Command 点击打开；
   `open_in_browser` 仍只走协议白名单，测试用本地 `.md` 链接跳转、不启动浏览器。
7. 实施顺序：**核心契约（§3 / §4）→ app 展开与动效（§6.1）→ 悬停 chrome（§5 + §6.2）→ 源码编辑
   （§6.3）→ viewer（§8）→ 链接面板（§7）→ 回归走查**；M1~M4 收口经所有者实机验收（默认重建安装版）。
8. **HTML / 源码卡限制（十八轮更新）**：行内 Markdown 徽标 / 图片与行内 HTML 徽标源码卡为只读展示/复制（原文片段；源码框内编辑留后续）；HTML 表格内图片**有**可编辑 `<img>` 标签源码卡（整表宽落在表下），GFM 表格内图片仍无源码卡；HTML 块（含独占图）`<img>` 标签源码可编辑；HTML 表格单元格文字可原地编辑（含 `<br>` 后与折行文字），但写入走整块 raw 偏移（在映射文字边界退格 / 跨单元格选择删除可能触及 raw 标签，按源码编辑语义；非表格 HTML 渲染外观仍不可落光标）；链接悬停气泡与 Ctrl+点击对本地/网络统一；占位远程图可 Ctrl+打开/气泡但无放大钮（就绪出现）；行内 RawHtml 链接名称改写仅支持单纯文本 run（嵌套格式仅可改 href）；**二十轮**起文档页（预览/双栏右栏/编辑/翻译）列与左右页边在整块 pane 内左右对称，全宽/窄窗左右各 **38**（`2*38 + column == pane`）：内侧 24 放 24×24 表外操作图标，外侧 12 为滚动条 overlay 极限宽、2 为保险余量；不为滚动条单独让位/不扣槽（滚动条 overlay 在容器右缘，不参与列居中）；表外 24 宽图标贴表格右缘落在右 38 内侧 24（初版十八轮扣 14 槽不对称、十九轮对称 24 都已被二十轮取代；仅 pane 小于 76+列最小宽的极端窄窗时才压到列 1px 下限；源码编辑器页不在本次口径内）。
9. **多窗口边界（十一轮）**：编辑页 Ctrl+点击相对本地 Markdown 新开独立会话窗口（不按路径去重，每次新窗）；子会话 `config_file=None`，不写配置/「最近打开」、不同步主窗口后续设置变更；子窗口关闭时有未保存确认（复用 `unsaved_dialog` + `ui.request_close`）；主窗口关闭后若仍有子窗口，单实例 IPC 转交仍落主 App（不重开主窗口）；阅读页普通点击本地 Markdown 仍同窗口导航（本轮仅编辑页 Ctrl+点击）；子窗口转场快照的 `App::paint` 仍取主 App 状态（导航转场不画快照，不影响文档渲染）；相对路径仅支持（盘符绝对路径 / `file:` 忽略）。
9. **悬停瞬态与缓存统计**：`UiState` 悬停字段不入排版键；整窗缓存命中需同步清零 `last_misses`
   并回填 `last_hits`/`last_estimated`（`cache::record_window_hit`），避免旧统计误报重排。
10. **四~六轮 case 驱动口径（取代原三轮无源码规则）**：ArcMD README 逐块案例先做 Block 1/2——HTML 块默认渲染外观，
    块级 raw 与 HTML 独占图 `<img>` 标签源码卡均默认折叠；**六轮：编辑页全局不锁只读**，全部源码卡（含图 / 表格 HTML 块级 raw、
    `<img>` 标签源码、公式 / 图表 / 图片）都能在源码框内编辑；**非表格渲染外观 / 所见即所得预览不可落光标编辑**（渲染 spans 置
    `Synthetic`，仅 `source_card` raw 行与十六轮起的 HTML 表格文字 `html_table` 行可编辑）；媒体悬停按钮底色取不透明 `code_fill` / `code_border_hover` 防徽标透底；
    **八轮**：编辑态独占图片与阅读态同排 alt 题注（恢复预览页已有内容，不在编辑页自造一套缺题注的排版；源码卡按统一卡位在块内容含题注下 8px）；**九轮**：撤销编辑态顶留，编辑 / 阅读共用同一排版坐标（切页不跳高度，P-062）；未显式 align 时图片流 / 徽标行 / 独占图与题注跟随文档默认 `env.align`（Left），仅显式 `<div align="center">` / `<p align="center">` 继承才居中（P-063）；源码卡激活蓝环用 `source_active`（进缓存键）。**十二轮**：图片 / 徽标 / 表格图蓝色焦点环贴合媒体本体（`ring_rect = chrome_rect`、圆角 = 媒体圆角，不再外扩 8z），悬停命中随之收紧为媒体本体 ∪ 按钮（`media_hover_at` 第 3 步对图片无外扩余量）；公式 / 图表环保持内容列全宽（**十三轮**上下外扩由 8z 收为 4z；**十五轮**再收为 2z，与源码卡顶 8z 留 6z 缝不叠边）。**十四轮**：展开源码框内源码按语言语法高亮（公式 LaTeX、图表 Mermaid、Markdown 图片/徽标源码 Markdown、HTML 块 raw 与 `<img>` 标签 HTML），颜色取主题 `SyntaxColors`，可编辑/选区/写回与模型映射不变；语言表新增 Mermaid/LaTeX，未知语言回退基础色。**十六轮**：所有表格复制图标（纯图标无文字）移到表格右上边外（`border.right`，十八轮起贴缘不再 +4z；编辑/阅读与 GFM/HTML 表统一）；HTML 表格块级源码按钮在复制图标正下方同列堆叠；HTML 表格内图片（头像/徽标）带可编辑 `<img>` 标签源码卡（整表宽落在表下）；HTML 表格单元格文字经 HTML 解析 raw 字节映射（含嵌套标签/链接/实体/空白折叠）直接原地编辑，非表格 HTML 渲染文字仍不可落光标。**十七轮**：`<br>` 合成空格补齐源占位 + 合并补齐 text/source 等长；`html_table` 跨行 span 逐段覆盖不再整段退化 `Synthetic`（Kestray 表格链接之后跨行正文可编辑）；编辑/阅读/译文页按 `LaidDoc::chrome_overhang(column).min(side_space)` 扩宽绘制画布（`PaintConfig.width` / `ui.canvas`），表外复制/源码图标真实绘制不被列宽裁剪。**十八轮**：表外复制与 HTML 表源码图标贴表右缘（24 宽占满右侧 24 页边，图标 16 居中自带 4 视觉间距）。**十九轮**：撤回十八轮的 `SCROLLBAR_GUTTER = 14` 扣减与 `.scrollbar_gutter()` 预留（列居中于 `pane − 14` 导致左侧 24/右侧 38 不对称被否决）；`geometry()` 按整块 `pane` 左右对称分配。**二十轮**：24×24 图标底色需 24 + 滚动条极限 12 + 保险 2 = 38，左右页边都改为 38（`PAGE_MARGIN_X = 38`、`SCROLLBAR_OVERLAY = 14`；`geometry()` 取 `typo.page.margin_x.max(38)`），内侧 24 放图标、外侧 14 留滚动条 overlay 与保险；预览/双栏右栏/编辑/翻译同步。**五轮**：编辑态文档顶留 8z 防首块焦点环
    上裁；源码卡取消固定卡头、按钮居右上与首行同行并让首行避让换行；全页单源码框（换块 / 换目标立即替换，显式关闭保留渐退）；
    所有源码卡统一 `height + 8z * progress` 卡位；后续续块。
