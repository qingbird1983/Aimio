# Phase 13 M2 设计稿：属性块编辑重设计

- 状态：已完成并验收（2026-12-22 收尾，Phase-13 验收后已重建安装版）· 分批实施：Q-176 M2a（代码块 + 表格）已验收，Q-177 M2b（容器与源块）已验收，图片类编辑暂全部跳过（Q-178 暂缓，另开版按所有者要求实现）；本阶段报告见 [report.md](report.md)
- 日期：2026-12-22
- 关联：[Phase-13 方案](../../plans/phase-13-editor-experience-restore.md) ·
  [M1 设计稿](00-editor-experience.md) · [ADR-0017](../../adr/ADR-0017-editor-display-uses-base.md) ·
  [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [M4d 报告](../phase-12/m4d-report.md) · [roadmap](../../roadmap/00-roadmap.md) ·
  [CONTEXT](../../../../.agents/CONTEXT.md)
- 何时读：实现 Phase-13 M2 任一块族（代码块/表格/callout·frontmatter·HTML·脚注/独占图片）之前。

## 1. 总原则与接缝（不可违反）

1. **显示层唯一基座（ADR-0017）**：属性块编辑态外观仍由 `typeset`/`scene`/`md_base::{paint_ops,
   paint_media}` 产出；编辑态差异只允许由 `DisplayOptions.editing` 与 `UiState` 参数表达
   （源码框、可编辑叶映射、操作命中区），禁止在 app 自绘块外观或自算行盒。
2. **可编辑状态 = 基座映射**：块可落光标的前提是 `LaidBlock.spans/lines/leaves` 带
   `ModelMap::Consecutive(DocPos)`（代码行、表格单元格、源码框）。只有显示项的合成文字
   （语言胶囊/占位/摘要）没有模型映射；编辑入口由 `Scene.hits` 与 `query` 查询给出。
3. **修改只走模型事务（ADR-0013/0016）**：代码块文本、表格单元格与结构、callout 头、
   frontmatter/HTML/脚注/Raw 源文本、独占图片元信息都经 `RichDoc`/`RichEditor` 公开入口
   （已有 `edit_table`/`set_callout_head`/`edit_source_block`/`set_code_language` 或本轮新增），
   一步撤销；app 不直接改文档字段、不自写算法。
4. **几何与命中归核心**：点击/光标/选区来自 `query::caret`/`selection_rects`/`caret_rect`；
   块级操作来自 `Scene.hits`（`HitPayload::Action`/`ScrollRegion`/`ImageLightbox`）；横向
   滚动偏移进 `UiState.scroll_x` 并由核心 `scroll_clip` 同步平移行盒，查询几何与绘制一致。
5. **守卫**：`tests/structure_guard.rs` 与 `aimio-markdown/tests/dependency_guard.rs` 随每个
   块族扩展（新模块不得出现自造排版符号；核心不依赖 cpui/app）。

## 2. 编辑页统一交互状态（Q-176 前置，全部 M2 共用）

- `RichEditorState` 增持久交互态（随 `focus_reset` 清空）：
  `unwrapped: HashSet<BlockId>`、`frontmatter_open: HashSet<BlockId>`、
  `copied: HashMap<BlockId, Duration>`（1500ms 反馈，到期重绘）、`hover: Option<BlockId>`、
  `action_hover: Option<(BlockId, ActionKind)>`、`scroll_x: HashMap<BlockId, i32>`。
- 每帧构建 `UiState`（代码不折行/frontmatter 展开/复制态/悬停块/逐按钮悬停/横滚偏移）
  传入 `cache.layout_windowed_with_ui` 与 `md_base::scene`；编辑页不再使用 `UiState::default()`。
- 悬停：用上一帧 `LaidDoc` + 编辑 canvas 原点 + `query::interactive_block_at`（仅代码/表格）；
  变化时重绘。
- 操作叠加层（编辑 canvas 之后渲染，与 M1b/M1c 同一方式）：消费 `Scene.hits` 渲染窗口
  坐标可访问按钮/代理滚动（`Role::Button` + `aria_label`/tooltip），`input.rs` 的点击/拖选
  在 `Scene.hits` 的操作/滚动命中区上跳过（点击按钮不落光标、不夺焦点）。
  - `HitPayload::Action`：`CodeWrap` 翻 `unwrapped`；`CodeCopy`/`TableCopy` 写剪贴板 +
    `copied` 反馈；`CodeLanguage` 打开 `lang_bar`；`FrontmatterToggle` 翻 `frontmatter_open`；
    `CalloutEdit` 打开 callout 面板（Q-177）。
  - `HitPayload::ScrollRegion`：指针在滚动区命中内时，由横向滚轮（`Input.scroll_x`）或
    Shift+纵向滚轮（`Input.shift` + `Input.scroll`）更新 `UiState.scroll_x`（clamp 到
    `content_w - rect.width`）；**不叠加**拦截单元格点击的代理滚动容器（实现时发现
    `scroll().flex_row()` 覆盖层会吞掉表格点击，故改用输入通道驱动，单元格可正常编辑）；
    窄表/折行代码无滚动区不处理。
  - 核心 `typeset/scroll_clip` 在平移 items/leaves 之外同时平移命中区内的 `LaidLine.left`，
    使滚动后的 `query::caret_rect`/`hit_test`/`selection_rects` 与裁剪绘制一致。

## 3. 块族设计

### 3.1 代码块（Q-176）

- **外观**：沿用基座代码卡（`layout_code`：语法高亮/行号/语言胶囊/卡头操作胶囊/不折行横滚）；
  不再把普通代码块当只读，点击代码行直接落光标（行内 `Consecutive` 映射已具备）。
- **编辑范围**：`query::caret::editable_pos` 放开全部 `BlockKind::CodeBlock`（Mermaid 仍走源码框
  + 预览输入路径 `input_source`）。
- **输入/结构规则**：文本输入按 plain 叶（不继承/不施加行内格式）；Enter 续行保留当前行缩进、
  Tab/Shift+Tab 单行/多行缩进（`flow::enter`/`flow::tab` 已有）；粘贴保留原始换行（模型已有）。
  Backspace/Delete 在代码块首/尾不跨出块（核心边界守卫）。
- **操作**：
  - 语言胶囊：基座新增 `ActionKind::CodeLanguage` 命中区（矩形=胶囊），点击打开
    `lang_bar` 顶部条（`set_code_language` 一步撤销，M1c 已有；右键「代码语言…」并存）；
  - 卡头 `CodeWrap`：切换 `UiState.code_unwrapped`（不折行时生成 `ScrollRegion`）；
  - 卡头 `CodeCopy`：写剪贴板 + 1.5s `copied` 反馈（「已复制」胶囊）。

### 3.2 表格（Q-176）

- **外观**：基座表格卡（表头/对齐/边框/复制胶囊），编辑态叶映射到单元格（`Cell(row*cols+col)`，
  `Consecutive` 已有）；不另画表格。
- **空单元格可编辑（核心）**：基座对空单元格也产出 0 宽占位行（hidden 占位 span 锚定
  `ModelMap::Anchor(DocPos{ path: Cell(i), offset: 0 })`），使空表头/新插入行列可点击、可显示
  光标与选中；不影响绘制与阅读态。
- **光标与导航**：
  - 点击单元格落光标（`editable_pos` 放开 `PlacePath::Cell` 有效格）；左右按文本流跨格；
    上下按视觉行自然落同列（视觉行组按列距离择优），越界按视觉行进出表格；
  - `Tab`/`Shift+Tab`：下一/上一单元格（行主序）并全选目标格内容（核心新查询
    `table_step_selection`；首/末格停留不动）；
  - `Enter`：同列下一行（表头→首体行；中间行→下一行同列，保持列内偏移 clamp）；末行 Enter
    经核心 `edit_table(InsertRowBelow)` 新增一行并落同列（一步撤销）；`Shift+Enter` 单元格内
    硬换行 `InlineObject::Break`（模型已有）；
  - `Backspace`/`Delete` 在单元格首/尾不跨格删除；跨格选区删除保留模型既有截断/清空语义。
- **结构菜单（右键）**：光标在表格单元格时菜单追加：上插行/下插行/删行/左插列/右插列/删列/
  对齐（默认·左·中·右），经核心 `RichEditor::edit_table(block_id, row, col, TableEdit::*)`
  （已有事务，一步撤销）；表头行禁「上插/删除行」、单列禁「删除列」（禁用态）；可用性来自
  核心只读判定（`table_edit_available(doc, block, row, col, op)`），app 零规则。
- **粘贴**：单元格内纯文本走既有规则（多段粘贴拒绝并回退）；顶层文本块粘贴 TSV 网格成表格
  走既有 `paste_markdown`（结构化粘贴）。
- **宽表横滚**：`ScrollRegion` 代理 + `UiState.scroll_x`（见 §2）；复制胶囊 `TableCopy` 悬停显示
  与 copied 反馈。

### 3.3 容器与源块（Q-177 / M2b，已验收）

- **Callout/引用**：
  - 放开 callout 正文子段编辑（`editable_pos`/`editable_block` 不再拒绝 callout 子树）；
  - 基座 `layout_callout` 在标题/头部生成 `ActionKind::CalloutEdit` 命中区；点击标题（或右键
    「编辑提示块…」）打开顶部面板：5 类型选择（`CalloutKind::ALL`）+ 标题输入 + 应用/取消，
    经核心 `document::callout::parse_head` 回显、`RichEditor::set_callout_head` 写入（移除类型 →
    普通引用），一步撤销；Esc 取消回焦。
- **Frontmatter**：
  - 折叠态 = 基座摘要行（`FrontmatterToggle` 翻转 `frontmatter_open`，与 M1c 右键/点击共用）；
  - 展开态（编辑页）= 源码框（`append_source_card` 的 `Consecutive` 映射指向 raw 文本），
    可输入/选区/删除，经 `edit_source_block`（空源拒绝；非法 YAML 保留原文不丢内容）；
  - 阅读态保持键值表卡片，不回归预览口径。
- **HTML / Raw / 脚注**：
  - 编辑态**纯文本** HTML 块显示为源码框（原文 `Consecutive` 映射，不展开 HTML 子块；阅读/
    预览仍展开渲染），编辑经 `edit_source_block`；**含图片的 HTML 块**（`<img>`/`<picture>`、
    行内图片或表格单元图片）编辑态保持原图片渲染（不退化源码框、不开放源码编辑）——
    图片类编辑暂跳过，另开版按所有者要求实现；`RawFallback` 源码框同样可编辑；
  - 脚注定义放开正文子段编辑（`block_is_editable_area` 允许 `FootnoteDefinition`）；
    `Definition` 块布局高度 0，其编辑入口记 backlog（不阻断日常写作）。
  - 源码框输入统一复用并扩展 `input_source`（按块类型读 `source_text`，写入 `set_source_block`）。

### 3.4 独占图片（Q-178 / M2c，暂缓 · 另开版）

> 所有者口径（2026-12-22）：**图片类编辑暂全部跳过**（本地/网络图片、Markdown 独占图片与
> HTML 图片均按原图片渲染，不退化源码、不进入编辑）；图片类编辑有单独实现要求，后期另开版
> 按所有者要求重新设计。以下为原设计草案，仅留作参考，不作为当前排期。

- **外观**：独占 `BlockKind::Image { source }` 始终按预览渲染（`layout_image_block`：图片/
  占位卡 + alt 题注），**不隐藏为源码框**；点击图片（`Item::Image`/`A11yImage` 命中）或选中后
  Enter 打开顶部编辑面板。
- **命中（核心）**：`HitPayload::ImageLightbox` 增 `block: Option<BlockId>`（独占图片块填块 id；
  行内图片用既有 `anchor`），编辑页据此区分「编辑独占图片」与「打开行内图片面板」；阅读页
  忽略 `block` 仍走 lightbox。
- **面板**：URL / alt / title（引用图：标识 + alt + label）三字段 + 应用/取消；
  应用经核心新事务 `set_image_block`（`document/source.rs`：校验 URL/标识非空，合成
  `![alt](url "title")` / `![alt][id]`，一步撤销）；Esc 取消回焦。
- **尺寸**：Markdown 独占图片语法无尺寸字段（`ImageSizing` 仅来自 HTML width）；本轮面板
  不发明新语法，尺寸编辑记 backlog（HTML `<img width>` 仍只读）。

## 4. 实施分批与验证

| 批次 | 范围 | 核心出口 | app 路径 | 验证 |
|---|---|---|---|---|
| Q-176 / M2a | 统一 UiState+操作层；代码块全量；表格编辑/导航/结构菜单/横滚 | `query::caret` 放开代码/表格；`document::table::{table_step_selection, table_enter_nav, table_edit_available}`；`scroll_clip` 平移行盒；空单元格占位锚点；`ActionKind::CodeLanguage` | `richtext/blocks.rs`（Action/ScrollRegion 叠加与 UiState 维护）、`richtext/input.rs` 表格 Enter/Tab 与边界、`richtext/context_menu.rs` 表格分组、`richtext/mod.rs` 传 UiState | 核心 `tests/m2_code_table.rs`（导航/空单元格/滚动翻译/可用性）；app `richtext::tests::m2a`（代码块输入·Enter 缩进·Tab·语言 pill·复制反馈·折行横滚；表格点击·Tab 选中·Enter 下一行/新增行·Shift+Enter 硬换行·不跨格退格·右键行列/对齐一步撤销·宽表横滚）；结构守卫扩展 |
| Q-177 / M2b | callout 头面板+正文；frontmatter 展开源码框；HTML/Raw 源码框（含图 HTML 保持图片预览、不开放编辑）；脚注正文 | `ActionKind::CalloutEdit`；编辑态源码框投影（frontmatter/HTML/Raw）；`editable_pos` 放开（含图 HTML 除外）；`table` 无 | `richtext/callout_bar.rs`、`input_source` 扩展、`blocks.rs` 命中处理 | 核心 `m2_containers` 3 条；app `richtext::tests::m2b` 3 条 |
| Q-178 / M2c | **暂缓 · 另开版**：图片类编辑（本地/网络、独占图片与 HTML 图片）按所有者单独要求另开版；本阶段编辑页图片一律保持原图片渲染 | —（草案：`HitPayload::ImageLightbox.block`、`set_image_block`） | —（草案：`richtext/image_block.rs`） | 本阶段仅回归：编辑页图片与阅读一致、不退化源码（`m2_containers`/`tests_m2b`） |

### 4.1 Q-176 自验要点

- 代码块：点击进入光标（基座行映射）、输入/撤销、Enter 续行缩进、Tab/Shift+Tab 单行与多行、
  首/尾退格不跨块、语言胶囊点击开条改语言一步撤销、悬停复制写剪贴板并出现已复制胶囊（超时
  恢复）、不折行按钮切换并出现 `ScrollRegion`、右键代码语言与复制仍可用。
- 表格：点击表头/体行/空单元格落光标（空格可见光标）、输入/撤销、Tab/Shift+Tab 全选目标格、
  Enter 同列下一行（表头不改文档）/末行新增一行/Shift+Enter 硬换行、单元格首退格不删上一格、
  多行粘贴拒绝、右键六项行列操作与四项对齐一步撤销（禁用态）、悬停复制胶囊、TSV 粘贴成表格、
  宽表 `ScrollRegion` 代理滚动 `scroll_x` 生效且光标/命中跟随平移。
- 门禁：fmt / clippy `-D warnings` / `cargo test --workspace --locked --offline` /
  `scripts/check-size` / `scripts/check-secrets` / `cargo xtask selfcheck --shots`。

### 4.2 Q-176 实施记录（2026-12-22）

- 核心：`query::caret` 放开全部 `CodeBlock` 与 `Table` 单元格（`editable_pos`/
  `block_is_editable_area`）；`document/table.rs` 增 `TableContext`/`table_context`/
  `table_step_selection`/`TableEnter`/`table_enter_action` 与 `RichEditor::{table_tab, table_enter}`
  （沿 `document/mod.rs` 导出）；`history` 代码块/单元格首尾退格删除不跨叶；`typeset` 空单元格
  编辑态 `Anchor` 占位行（`inline::empty_anchor_line`，高度 0、不改行高、阅读态不生成）；
  `typeset::scroll_clip` 平移滚动区内 `LaidLine.left`；`Scene::ActionKind::CodeLanguage` 与
  `code.rs` 编辑态语言胶囊命中、`scene::build`/`md_base::adapters` 文案映射；
  `inline_query::base_offset_for_model` 支持行内对象（硬换行）之后的位置映射（修复单元格
  Shift+Enter 后光标被规范化回文首）。
- app：新增 `richtext/blocks.rs`（编辑页持久交互态 + 每帧 `UiState`、悬停、复制反馈计时、
  `Scene.hits` 的 `Action` 按钮叠加与路由、`ScrollRegion` 横向滚轮驱动、表格上下文/结构菜单
  执行）；`RichEditorState` 增 `last_origin`/`laid` 字段与交互态，`focus_reset` 清空；`mod.rs`
  传 `UiState` 并接 `blocks::render_hits`；`input.rs` 编辑叶文本改 `text_at`、操作按钮点击不落
  光标、Enter/Tab 接 `table_enter`/`table_tab`；`context_menu.rs` 追加表格行/列/对齐项
  （禁用态来自核心 `TableContext::can`）；`tests.rs` 原「代码块只读」断言更新为可编辑。
- 测试/守卫：核心 `tests/m2_code_table.rs` 3 条（代码块作用域/操作命中/边界、空单元格锚点与
  表格导航事务/可用性、横滚平移查询几何）；app `richtext::tests::m2a` 3 条（代码块输入/撤销/
  缩进/Tab/语言胶囊/复制反馈/折行/结构边界、表格空单元格编辑/Tab/上下同列/Enter 新行/
  Shift+Enter `<br>`/首格退格/右键行列与对齐/复制 TSV、宽表横滚后单元格仍可编辑）；结构守卫
  新增 M2a 断言（`UiState` 不再用 default、`blocks.rs` 只消费 `Scene.hits` 与模型事务）；
  既有 `m4_edit_display` 作用域断言按 M2a 新口径更新。
- 边界：Q-177（callout 头面板/正文、frontmatter 展开源码框、HTML/Raw 源码框、脚注正文）与
  Q-178（独占图片面板）未做；代码块右键「复制代码」仍只写剪贴板无胶囊反馈（悬停按钮有）。

### 4.3 Q-177 实施记录（2026-12-22）

- 核心：`query::caret` 放开 callout 子树、`Frontmatter`/`HtmlBlock`/`Raw` 文本与
  `FootnoteDefinition` 子树（`block_is_editable_area` 允许 `FootnoteDefinition`）；
  `Scene::ActionKind::CalloutEdit`（`layout_callout` 仅 `editing` 态在头部生成命中区，
  `scene::build`/`md_base::adapters` 文案映射，阅读 overlay 忽略）；`source_box::
  layout_editable_source` 复用 `append_source_card` 作编辑态源码框；`layout.rs` 编辑态 HTML
  走源码框（不展开子块）、frontmatter 展开为「摘要行（含折叠按钮）+ 可编辑源码框」（阅读
  展开仍键值卡，`layout_frontmatter_summary` 编辑态跳过键值卡）。
- app：新增 `richtext/callout_bar.rs`（顶部面板：无/5 类型 + 标题输入 + 应用/取消，回显走
  核心 `parse_head`，写入走 `RichEditor::set_callout_head` 一步撤销，Esc 取消回焦）；
  `blocks.rs` 处理 `ActionKind::CalloutEdit`（打开面板不抢焦点）并缓存右键 callout 上下文
  （`menu_callout`）；`context_menu.rs` 增「编辑提示块…」；`input_source.rs` 扩展
  `Frontmatter`/`HtmlBlock`/`Raw` 源文本读写（复用 `edit_source_block`）；`mod.rs` 接入
  `callout_edit` 面板与 `focus_reset`/选区工具栏抑制。
- 测试/守卫：核心 `tests/m2_containers.rs` 2 条（callout 头命中/正文编辑/改类型·去类型一步
  撤销；frontmatter 展开源码框编辑与空源拒绝、HTML 源码框编辑、脚注正文编辑）；app
  `richtext::tests::m2b` 2 条（callout 正文/头面板/右键/转普通引用/Esc；frontmatter 展开
  源码框输入/撤销/非法 YAML 原文保留/折叠、HTML 源码框编辑、脚注正文）；结构守卫新增 M2b
  断言；既有 `m4_edit_display` 作用域与 HTML/frontmatter 断言按 M2b 新口径更新。
- 图片类跳过：`layout_flow::html_blocks_have_image` 检测 HTML 展开块组是否含图片（独占
  `ImageBlock`、行内 `InlineNode::Image` 或表格单元图片），含图时编辑态不进入源码框、保持
  原图片渲染；`query::caret::{editable_pos, block_is_editable_area}` 对含图片 `HtmlBlock` 返回
  false（不可编辑）；Markdown 独占/行内图片原本保持预览。本地/网络图片同口径（`tests_m2b`
  各一条）。
- 测试/守卫补充：核心 `m2_containers` 增 `html_image_blocks_keep_preview_and_skip_editing`；
  app `richtext::tests::m2b` 增 `html_image_keeps_preview_and_is_not_editable`（本地/网络
  HTML 图片保持预览、无源码框、点击不改文档）。
- 边界：`Definition` 块编辑入口顺延；图片类编辑（本地/网络、独占与 HTML 图片）暂全部跳过、
  后期另开版；HTML 编辑态源码框编辑期间不展开预览（切阅读/预览仍展开，与设计一致）；Raw
  复用既有 `layout_fallback_source` 源码框与 `input_source`。

## 5. 边界与顺延

- 不新增 Markdown 语法（图片尺寸写回不发明语法）；表格合并单元格/列宽拖拽/底色/区域粘贴铺开
  仍为明确排除项；引用定义 `Definition` 编辑入口顺延。
- 横滚不叠加代理滚动容器（避免拦截单元格点击），改由横向/Shift+滚轮输入驱动 `scroll_x`；
  滚动条拖拽不做（记 M3 细节）。
- M1c 的代码块右键「复制代码」无需反馈；Q-176 起代码卡复制按钮提供反馈，右键项保留写剪贴板。
