# Phase 13 设计稿：统一基座上的编辑页体验回归

- 状态：已完成并验收（2026-12-22 收尾，所有者验收通过并重建安装版；Q-172、M1a/Q-173、M1b/Q-174、M1c/Q-175、M2a/Q-176、M2b/Q-177、M3/Q-179 均已所有者验收通过；M4 收尾完成；图片类编辑暂缓另开版；[阶段报告](report.md)）
- 日期：2026-12-21
- 关联：[Phase-13 方案](../../plans/phase-13-editor-experience-restore.md) ·
  [ADR-0017](../../adr/ADR-0017-editor-display-uses-base.md) ·
  [M4d 报告](../phase-12/m4d-report.md) · [roadmap](../../roadmap/00-roadmap.md) · [CONTEXT](../../../../.agents/CONTEXT.md)
- 何时读：实现 Phase-13 任一里程碑、改编辑页显示/交互/覆盖层之前。

## 1. 总原则（不可违反）

1. **显示层唯一基座（ADR-0017）**：编辑页视觉/几何/命中/排版全部来自 `aimio-markdown`
   的 `typeset → scene → query` + app `md_base::{paint_ops, paint_media}`；app `richtext/`
   只做输入/IME/命令接线、覆盖层与浮层 UI。禁止回潮编辑专用排版层、自算行盒或自造绘制。
2. **编辑真源唯一（ADR-0013）**：所有修改经 `RichDoc`/`RichEditor` 事务（`apply` 计划、
   撤销/重做/导出保真）；app 不直接改文档模型，不持有第二份文本/查找/几何数据。
3. **临时显示态进基座排版**：会改变文本占位或行内样式的显示态（IME 预编辑、显示标记、
   属性块编辑态）以派生数据或基座参数表达，覆盖层不叠画自算文字（P-054）。
4. **几何查询归核心**：命中、光标、选区、滚动定位等需要几何的查询放核心 `query`，app
   只消费结果；新增交互先评估是否能复用/扩展既有查询出口。
5. **结构守卫**：新增编辑页能力不得引入第二套排版符号；`tests/structure_guard.rs` 与
   `aimio-markdown/tests/dependency_guard.rs` 随实现同步扩展。

## 2. M1a 设计（本轮实施）

### 2.1 显示 Markdown 标记开关（`Config.show_markup`）

- 配置字段/文案/持久化测试已存在（Q-171 前的 M4c-1 遗留），本轮恢复设置开关与渲染。
- **核心 `typeset`**：
  - `DisplayOptions.mark_visibility = MarkVisibility::Smart`（设置开关打开时的智能识别）时，
    行内 spans 构建（`inline_spans`）默认不插入任何标记；仅光标所在顶层块（`BlockUiState.caret`）
    接触到的元素才以次要色（`colors.caption`）合成标记：
    - 前后标记（粗体 `**`、斜体 `*`、删除线 `~~`、高亮 `==`、行内代码反引号、链接
      `[text](url)`）：光标落入该元素模型范围或紧贴两端时整段显现；
    - 单边标记：标题 `# ` 仅在光标位于标题内容首位置（offset 0）时显现；列表/任务按光标在
      该项内容首位置时把圆点/序号/复选框切换为 `-`/`[ ]`/`[x]` 源码标记；引用按首位置显示 `>`；
      代码块按首位置在卡头语言胶囊显示开围栏 ```` ```lang ````（卡片内容即源码，闭合围栏不叠加）；
    - 表格保持网格渲染（单元格内行内标记随光标规则显现）；图片/徽标保持渲染；HTML 源码框在
      智能模式下平时按渲染外观，光标落入该 HTML 块时显示源码框（点击渲染态 HTML 落块首；
      含图 HTML 保持渲染）；公式/Mermaid 保留源码+渲染同显；frontmatter 保持摘要/展开源码框。
    - `MarkVisibility::Shown` 保留为核心显式全显（测试/特殊场景），app 设置开关使用 `Smart`。
  - 标记 span 的 `ModelMap` 为 `Synthetic`（不对应模型偏移）；展示文本含标记，模型偏移不变。
  - 缓存键已含 `DisplayOptions` 与 `BlockUiState.caret`（仅光标所在块重排），显隐切换自动重排。
- **偏移映射（核心 `inline_query`）**：
  - `offset_for_model`（光标/命中用）落在模型边界时越过该处紧随的合成标记（光标在开标记后、
    闭标记后）；新增 `offset_for_model_before` 给选区终点（不越过闭标记），`selection_rects`
    起点用前者、终点用后者，保证选区/查找高亮只覆盖正文文本。
  - 光标左右移动跳过仅标记位置（目标模型位置不变的合成字符不返回）；命中落在合成标记上
    时映射到相邻正文边界。
- **app**：编辑页 `DisplayOptions { editing: true, mark_visibility }` 取 `Config.show_markup`；
  阅读/翻译/缩略图固定隐藏；设置 › 外观 › 文档恢复「显示 Markdown 标记」开关（写回配置）。
- **边界**：仅对经 `build_spans` 的文本叶生效（段落/标题/列表项文本/引用正文/表格单元格/
  callout 标题/footnote 头）；代码块/公式/Mermaid 源码框及含行内公式的专用排版路径首轮
  不叠加标记（后续按需补齐）；hash 中无变化。

### 2.2 编辑页查找/替换

- 2026-12-22 修订：显示 Markdown 标记由整页全显改为智能识别（见 §2.1 第一项）：开关开启后
  编辑页整体保持渲染外观，仅光标落处显现标记；同步修复表格单元格末字之后点击命中丢失
  （`inline_query::model_at` 叶边界回落）。

- 复用模型层 `aimio_markdown::document::search`（`find`/`replace_match`/`replace_all`、上限
  10,000、ASCII 大小写不敏感、跳过行内对象占位、不跨叶/块/单元格）与 `RichEditor` façade
  （`replace_match`/`replace_all` 已有，替换当前独立撤销步、全部替换一步撤销）。
- app 新增 `richtext/find.rs`：`FindEdit`（open/replace_open/query/replacement/results/current/
  缓存键 revision 与 query/命中索引/滚动待办）；按叶分组的 marks 仅作绘制/滚动定位；
  关闭/重导入清空；与源码 `App.find` 状态隔离。
- 底部查找条复用 `editor/find_replace.rs::render_find_bar`（查询/计数/上一下一/替换展开/
  替换当前/全部替换/关闭/Esc）；关闭后 `refocus` 回焦编辑画布。
- 高亮在覆盖层绘制（基座 `paint_ops` 之前）：按命中模型范围经 `query::selection_rects`
  转为内容坐标矩形，当前命中实色 `HIGHLIGHT_CURRENT`、其余 0.22 透明；按视口过滤。
- 跳转滚动：当前命中位置用 `query::caret_rect`（未实排块用 `LaidDoc.tops` 估算回退）
  定位并滚动到可见；不移动编辑器模型选区。
- 快捷键门控沿用 `shell/shortcuts.rs`：编辑页 `Ctrl+F/H` 走 `rich_toggle_find/replace`，
  源码布局仍走 `App.find`。

### 2.3 M1a 验收

- 核心测试：标记显隐、标题/行内/链接标记与偏移映射（光标/选区/移动）、缓存键重排。
- app 测试：设置开关持久化；编辑页切换配置后标记显示/隐藏；查找门控隔离、命中范围（代码块/
  表格命中、公式源码框不参与、上限标记）、高亮像素或矩形、跳转滚动、替换当前/全部撤销、
  中文替换、Esc 关查找回焦。
- 门禁：fmt/clippy/test workspace/check-size/check-secrets/selfcheck --shots。

### 2.4 M1a 实施记录（2026-12-21）

- 核心：新增 `typeset/inline_markup.rs`；`FlatInline` 增 `link_markup`；`Leaf` 增 `mark_visibility`/
  `heading_level`（`append_heading_inline_at` 仅标题传入）；`inline_query::{offset_for_model,
  offset_for_model_before, model_at}` 与 `query::selection_rects` 起终点映射；`query/caret.rs`
  左右移动跳过纯标记位置。
- app：设置 › 外观 › 文档恢复开关；`richtext/mod.rs` 按 `Config.show_markup` 传 `DisplayOptions`；
  新增 `richtext/find.rs` 与 `tests_m1a.rs`；结构守卫允许 `find.rs` 并要求其消费核心 query。
- 测试：核心 `tests/m1a_show_markup.rs` 2 条；app `richtext::tests::m1a` 4 条 + 设置测试 1 条。
- 未覆盖/边界：含行内公式的段落走 `math_inline` 专用排版，不叠加显示标记；属性块仍只读（M2）。
- 证据：fmt/clippy/test workspace/check-size/check-secrets/selfcheck --shots 全绿（另见 CHANGELOG Q-173）。

## 3. M1b 设计（链接面板与行内对象浮层）

### 3.1 链接面板

- **入口**：编辑页聚焦 `Ctrl+K`（`App::rich_open_link` → `richtext/command::open_link_shortcut`
  → `links::open_panel`）；面板打开期间快捷键不重复触发。
- **上下文查询（核心）**：`aimio_markdown::document::link_context(doc, selection)` 返回
  `LinkContext { mode, text, url, title, ref_target }`。判定与 `apply_link` 同口径：
  - 非空选区：单叶、非代码块、trim 后非空、不跨行内对象；`text` 为 trim 后选区文字，
    起始处若已有链接则回显其 URL/title 或引用标识。跨块/跨叶/代码块/空白/含对象 →
    `Err` → app toast `richtext-edit-unsupported` 且不打开面板。
  - 空选区：光标在链接 run 内（含首尾边界）→ `EditExisting`，回显整段链接文字与目标；
    否则 `NewAtCaret`（空文档空选区同样可用）。代码块/只读块 → `Err`。
  - 引用链接（`LinkTarget::Ref`）回显 `ref_target = identifier`、URL 留空（占位「引用标识：x」）；
    填 URL 应用即转内联链接。
- **顶部条（`richtext/links.rs`）**：三字段（链接文字 / 链接地址 / 标题可选）+ 应用 +
  移除（仅 `EditExisting`）+ 取消；Esc 取消回焦；Enter 在任一输入框提交。
  - 校验：文字必须非空（新建空选区时 URL 也必须非空），失败 toast
    `richtext-link-text-required` 且面板保持；其余拒绝 toast `richtext-edit-unsupported`。
  - 写入：应用 `RichEditor::apply_link(Some(text), Some(url), Some(title))`；移除/清空地址
    `apply_link(None, None, None)`（保留文字去链接）。成功后 `after_edit` 同步 + 一步撤销、
    清面板并回焦画布。
- **位置**：编辑页顶部条（与查找条同级，位于编辑滚动区之前），不依赖自算几何。

### 3.2 行内对象命中与定位（核心）

- **对象锚点进基座**：L1 `InlineSource::Anchor(offset)` 经 L3 传到 `Item`：
  - `Item::Math { anchor: Option<DocPos>, .. }`：行内公式取 `Span.model` 的 `ModelMap::Anchor`；
    块级公式 / Mermaid 源码框为 `None`。
  - `Item::Image { anchor: Option<DocPos>, .. }` 与占位 `Item::A11yImage { anchor: Option<DocPos>, .. }`：
    段落图片流（含未解析/加载中占位）与源自行内对象的 `ImageBlock` 取对应 `InlineSource::Anchor`；
    HTML 展开、表格单元格内图、独占 `BlockKind::Image` 块无模型行内对象（`None`，编辑入口留待 M2）。
- **场景命中**：`scene::build` 对锚点非空对象生成命中区：
  - 行内公式与占位对象 → `HitPayload::InlineObject { pos: DocPos }`；
  - 图片 → 既有 `HitPayload::ImageLightbox` 增 `anchor: Option<DocPos>`（阅读页忽略锚点仍走 lightbox）。
  - 命中区 `rect` 即对象矩形（内容坐标）；块公式/块图/HTML/表格不进入对象编辑入口。
- **对象识别**：app 从 `HitPayload` 取 `DocPos`，经模型 `text_at(pos)` 的 run 读 `InlineObject`
  决定打开公式浮层或图片/引用图面板；无锚点或非目标对象忽略。不改文档模型。
- **对象选区 Enter**：`DocSelection` 非空且恰好覆盖一个 `InlineObject` run（长度 1 字符）时，
  Enter 不走拆段，等价于点击该对象进入编辑；Esc 取消不改选区/文档。

### 3.3 行内公式浮层（`richtext/inline_edit.rs`）

- 锚定在对象命中区下方，窗口底部不足翻到上方，左右 clamp 在窗口内；全屏透明遮罩接外部点击
  与右键（按取消处理）。
- 内容：TeX 输入框（autofocus）+ 实时公式预览（`preview::math::MathCache::layout` +
  `draw_box`，复用预览同口径字体/颜色/字号；布局失败显示错误行）+ 应用/取消。
- Esc/取消/外部点击：关闭并回焦编辑画布，文档不变。
- 应用：核心 `RichEditor::set_inline_math(&pos, &tex)`（已有 façade）；成功 →
  `after_edit` + 清浮层 + 回焦（一步撤销）；失败 toast 且浮层保持。

### 3.4 行内图片/引用图面板（`richtext/inline_edit.rs`）

- 入口：点击图片命中区（含占位）或对象选区 Enter。
- 顶部条三字段：
  - 普通图片：URL / alt / title → `RichEditor::set_inline_image_full`；
  - 引用图：标识 / alt / label（label 回显为空则按 identifier 占位）→
    `RichEditor::set_inline_image_ref`。
- Esc 取消回焦；应用成功 `after_edit` + 一步撤销；失败 toast 且面板保持。

### 3.5 M1b 验证

- 核心：`tests/m1b_inline_hits.rs`（行内公式/图片/占位锚点生成真实 `Scene.hits` 且矩形与
  `LaidDoc` 对象一致；块公式/HTML/表格不生成 `InlineObject` 命中；`link_context` 新建/回显/
  引用/拒绝分支；`RichEditor::set_inline_math` 事务与撤销）。
- app Harness `richtext::tests::m1b`：
  - 链接：有选区新建三字段+标题往返与撤销；已有链接回显改 URL/文字与移除；空选区新建校验
    保持面板后写回；引用链接 `ref_target` 回显并填 URL 转内联；跨块拒绝 toast 不开面板；
  - 公式：点击命中打开（1 个 TextInput），改 TeX 应用一步撤销；Esc 取消不动文档；对象选区
    Enter 打开；
  - 图片/引用图：点击打开三字段，改 alt/title 往返；引用图改标识/alt；Esc 取消。
- 结构守卫：允许 `richtext/links.rs`、`richtext/inline_edit.rs`（旧 `link_panel.rs`/
  `inline_panels.rs` 仍在禁止回潮列表），要求浮层/面板只消费 `Scene.hits`/核心 query 与模型事务。

### 3.6 M1b 实施记录（2026-12-21）

- 核心：`semantic::LayoutBlock.object_anchor`（独占源自行内对象的图片块）；`typeset` 的
  `Item::Math`/`Item::Image`/`Item::A11yImage` 增 `anchor: Option<DocPos>`（公式取
  `Span.model` 的 Anchor，段落图片流/ImageBlock 取 `InlineSource::Anchor`）；`scene`
  新增 `HitPayload::InlineObject { pos }` 与 `ImageLightbox.anchor`；新增
  `document/link.rs::{link_context, LinkContext, LinkContextMode}` 并导出。
- app：新增 `richtext/links.rs`（顶部条 + 校验/应用/移除）与 `richtext/inline_edit.rs`
  （图片/引用图顶部条、公式浮层 + 实时预览 + 遮罩外点取消）；`RichEditorState` 增
  `link_edit`/`image_edit`/`math_edit`；点击对象经 `Scene.hits` 锚点打开，对象选区 Enter
  等价进入；`command::open_link_shortcut` 接链接面板；`md_base::LayoutCache::layout_math`
  让浮层预览复用基座公式缓存。
- 测试：核心 `tests/m1b_inline_hits.rs` 3 条（锚点命中、链接上下文、行内公式一步撤销）；
  app `richtext::tests::m1b` 3 条（链接面板全链路、公式浮层/选区 Enter/Esc、图片与引用图
  面板字段往返）；结构守卫断言新模块只用 `Scene.hits`/核心查询/模型事务。
- 未覆盖/边界：独占 `BlockKind::Image` 块编辑（属 M2 图片编辑重设计）；HTML 展开/表格内
  图片无模型锚点；右键菜单/选区工具栏（M1c）。

## 4. M1c 设计（选区浮动工具栏 / 右键菜单 / 斜杠命令）

三套入口共用命令层与基座几何：格式/块转换/插入/剪贴板/链接统一经 `richtext/command.rs` 与模型
事务；定位只用核心 `query::selection_rects` / `query::caret_rect`（内容坐标 + `canvas.rect()` 转
窗口坐标，边界用滚动容器 `scroll_resp.rect()` 上下左右 clamp），不自算行盒。弹层列表（工具栏转换
下拉与斜杠菜单）共用一个轻量自绘列表 `richtext/popup_list.rs`（非聚焦行 canvas）。

### 4.1 核心查询补充

- `document/activity.rs`：`SelectionActivity { bold, italic, delete, highlight, code, link }` 与
  `selection_activity(doc, selection)`——按 `RichDoc::editable_leaves()` 遍历与选区相交的叶，
  只统计可见正文 run（忽略行内对象/空白），全部可见文本带该标记才置真（空选区全假）。
- `document/convert`：新增 `can_convert_target(doc, selection, target)` 与
  `can_insert_block(doc, selection)`（原 app `menu_groups` 的可用性规则下沉核心，覆盖 12 个
  `BlockTarget` 与插入块门控；空文档仅允许插入）。

### 4.2 选区浮动工具栏（`richtext/selection_toolbar.rs`）

- 可见条件：编辑页聚焦、非空可编辑选区且起终点叶为段落/标题（不含公式/Mermaid 源码框）、
  未拖动、无斜杠菜单/持续面板、未被 Esc 收起（`ToolbarState { dismissed, convert_open, first,
  seen }`，选区变化自动复位 `dismissed/convert_open`）。
- 几何：`query::selection_rects` 首行/末行矩形（内容坐标）；x 居中首行矩形并 clamp 在正文列
  (`col_x/col_w`) 与窗口内；默认放首行上方，若上方低于滚动视口顶则翻到末行下方；y clamp 在
  滚动视口内。
- 内容：五项格式（粗/斜/删/高亮/行内代码，`selection_activity` 点亮激活态）+ 链接 + 分隔线 +
  「转换为 ▾」下拉。按钮为非聚焦 canvas（按下/拖动在面板内时 `ui.focus(canvas)` + `refocus`，
  点击不夺编辑器焦点与选区），带 `Role::Button` 与既有文案 `aria_label`/tooltip；激活态用
  `nav_fill`/accent。
- 动作：格式 `apply_format`；链接 `links::open_panel`；转换下拉复用 `popup_list` 与
  `command_choices::convert_choices`（不可用项禁用），选中后 `run_block_target`，一步撤销并回焦。
- Esc：下拉打开先关下拉；否则收起工具栏直到选区变化（保留焦点与选区）。

### 4.3 右键菜单（`richtext/context_menu.rs` + `richtext/command_choices.rs` + `richtext/lang_bar.rs`）

- 复用 `ui::menu_system::context`（`App.menu` 单开；菜单行聚焦、键盘导航、Esc/外部点击关闭内置）。
- 打开上下文：`input.rs` 处理右键点击——点在带锚点行内对象上记录 `menu_object = Some(pos)`；
  否则落光标（选区外）或按 `query::block_at` 命中只读代码块时记录 `menu_code = Some(block_id)`；
  打开时缓存 `menu_clipboard = ui.clipboard_text()`；`menu_expand` 保存转换/插入分组展开态。
- 菜单项：撤销/重做、剪切/复制/粘贴/粘贴为纯文本/全选（`clipboard` 既有门控与实现）；五项格式
  （`apply_format` 门控）；链接（光标在链接内回显「编辑链接…」并追加「移除链接」，否则「插入链接」，
  都走 `links`/`apply_link`）；转换为/插入分组（`MenuBuilder::custom` 内可展开列表，可用性来自
  核心 `can_convert_target`/`can_insert_block`，i18n 标签与快捷键提示）；命中代码块时追加
  「代码语言…」（顶部条 `lang_bar`，经 `RichEditor::set_code_language` 一步撤销）与「复制代码」
  （复制块文本）；命中行内公式/图片时追加「编辑公式…/编辑图片…」（`inline_edit::open_at`）。
- 执行后统一 `after_edit` + 回焦；编辑类命令保持一步撤销。表格行列/对齐、callout 编辑不纳入
  M1c（随 M2 属性块编辑重设计）。

### 4.4 斜杠命令菜单（`richtext/slash_menu.rs`）

- 状态：`SlashMenu { block, path, trigger_offset, query, selected, first }`；只对顶层
  `Paragraph`/`Heading`（`path == Text`、非嵌套容器/表格/代码块/源码框）且光标前一个字符是
  行首或空白时，在文本输入（含 IME 提交）产生尾随 `/` 后打开。
- 校验与过滤：每帧 `validate` 按实时叶文本 `[trigger+1, caret)` 重算 query；光标离开/选区非空/
  失焦/出现空白即关闭；候选目录 17 项（正文/标题 1-6/无序·有序·任务列表/引用/提示块/代码块/
  公式块/表格/分隔线/图片），id/中文/英文/拼音别名大小写不敏感包含过滤，无命中显示
  `richtext-slash-empty` 禁用行。
- 交互：`input.rs` 按键前 `intercept_key`——↑↓ 循环、Enter/Tab 确认、Esc 关闭（保留文本与焦点）；
  鼠标点击行确认；全屏透明遮罩接外部点击关闭不穿透。面板用 `query::caret_rect` 锚定 `/` 光标
  行（下方/上方翻转 + 滚动视口 clamp），`popup_list` 允许高度 ≤ 视口 60% 并保持选中行可见。
- 确认：清理 `[trigger, caret)` 选区与目标转换/插入同一模型事务（`set_block_kind(target,
  Some(cleanup))` / `insert_block(block, Some(cleanup))`），`EditKind::Structure` 一步撤销并回焦。

### 4.5 M1c 验证

- 核心 `tests/m1c_menu_state.rs`：`selection_activity` 五项+链接（单/混合/跨叶/对象与空白忽略）；
  `can_convert_target` / `can_insert_block` 可用性矩阵。
- app Harness `richtext::tests::m1c`（拆工具栏/斜杠/右键菜单，守 600 行）：
  - 工具栏：首行下方翻转、非首段上方、28px 按钮/列内边界、点击格式保选区与焦点、转换一步撤销、
    激活态像素、Esc 收起且选区变化重现、源码框隐藏；
  - 斜杠：触发/过滤/无命中/键盘↓+Enter 清理与一步撤销/点击确认/空白与 Esc 关闭、非空白前不触发、
    60% 视口滚动、列表/引用/代码块/表格不触发、标题允许；
  - 右键：段落菜单项、加粗/转换/插入一步撤销、光标在链接内显示编辑/移除链接、代码块右键
    「代码语言…/复制代码」与语言顶部条应用撤销、行内公式/图片「编辑…」打开 M1b 浮层。
- 结构守卫：旧 `toolbar.rs`/`menu.rs`/`menu_groups.rs`/`slash.rs`/`popup.rs` 仍在禁止回潮列表；
  新模块必须消费核心 `query::selection_rects`/`query::caret_rect` 与命令层，禁止自造排版符号。

### 4.6 M1c 实施记录（2026-12-21）

- 核心：新增 `document/activity.rs`（`SelectionActivity`/`selection_activity`）与
  `document/convert/availability.rs`（`can_convert_target`/`can_insert_block`，经 convert 与
  document 重导出）；测试 `tests/m1c_menu_state.rs` 2 条。
- app：新增 `richtext/selection_toolbar.rs`（核心 `selection_rects` 定位 + `selection_activity`
  激活态 + 转换下拉）、`richtext/slash_menu.rs`（核心 `caret_rect` 定位、17 项候选、键盘拦截）、
  `richtext/context_menu.rs`（复用 `ui::menu_system::context`，`query::block_at` 定位只读代码块，
  转换为/插入分组）、`richtext/command_choices.rs`（核心可用性门控 + i18n/图标/快捷键）、
  `richtext/popup_list.rs`（转换下拉/斜杠菜单共用非聚焦列表）、`richtext/lang_bar.rs`（代码语言
  顶部条）；`ui::menu_system` 恢复 `is_open_on`/`custom_item`；`command.rs` 增 `run_insert`，
  `links.rs` 增 `caret_in_link`/`remove_link`，`inline_edit.rs` 增 `object_at`；`input.rs` 接
  右键落点、斜杠键拦截/文本触发、Esc 先收工具栏；`mod.rs` 渲染顺序与状态清理。
- 测试：app `richtext::tests::m1c` 3 条（工具栏翻转/激活态/转换/源码框隐藏；斜杠触发过滤/键盘/
  点击/清理一步撤销/视口滚动/上下文门控；右键转换·插入·链接·代码语言条·公式编辑入口）；
  结构守卫新增 M1c 模块只消费核心 query 与命令层断言。
- 边界：右键菜单不含表格行列/对齐与 callout 编辑（随 M2 属性块编辑）；代码块 pill/复制按钮仍
  待 M2（本轮右键「复制代码」仅写剪贴板，无 pill 反馈）；斜杠候选为固定 17 项目录。

## 5. M2 属性块编辑重设计

- 已拆为独立设计稿 [01-attribute-block-editing.md](01-attribute-block-editing.md)
  （统一基座编辑态表达 + 代码块/表格/容器源块/独占图片四个块族 + 分批 Q-176~Q-178）。
  代码块 pill/复制按钮、表格行列/对齐与 callout 编辑归 M2。

## 6. M3 交互细节与回归（Q-179）

- 状态：2026-12-22 已验收（所有者实机验收通过；图片类编辑按所有者口径暂全部跳过，不补独占图片编辑/lightbox 交互）。
- 原则：不加第二套排版/不新增交互体系；盘点 M1/M2 已接线能力，补齐 Harness 行为回归，
  跑性能与亮暗截图回归；发现的真实缺口按根因在共享代码修复，不靠补丁测试掩盖。

### 6.1 回归清单与自验

- **块输入规则**（`richtext/input.rs` → 核心 `detect_block_rule`/`apply_block_rule`）：行首
  `# `/`> `/`- `/`1. `/`- [ ] ` + 空格触发标题/引用/无序/有序/任务项；空隙围栏 ` ```lang ` +
  Enter → 代码块；`---` + Enter（非首块）→ 分隔线；marker 清理与块转换一步撤销。
- **跨叶格式与 pending**：跨两段选区 `Ctrl+B` 两段加粗、再次取消、一步撤销；空选区 `Ctrl+B`
  后输入包裹 `**x**`；跨只读块（如代码块边界）拒绝且文档不变。
- **剪贴板**：跨叶复制输出 Markdown（含行内样式/列表标记）；粘贴结构化 Markdown 生成对应块
  一步撤销；右键「粘贴为纯文本」保留在当前叶不拆块；源码框（公式/HTML）内粘贴/剪切走源事务、
  其余块不变；表格 TSV 已由 M2a 覆盖。
- **悬停胶囊与无障碍名**：代码卡复制/折行/语言按钮与表格复制按钮的 i18n 名称可从
  `Role::Button` 取到（`Scene` Action 文案映射）；复制 1.5s 反馈超时恢复；frontmatter
  展开/折叠按钮名（M2b 已断言）。
- **性能与亮暗**：`cargo xtask selfcheck --perf` 记录 200KB steady/scroll/type（p95 ≤16.7ms）、
  1MB 可打开/滚动、宫格帧耗基线；`shot --page editor/preview --theme dark` 对照记录。

### 6.2 边界

- 图片类（本地/网络、独占/行内/HTML 图片）编辑与 lightbox 交互跳过；`Definition` 引用定义
  编辑入口顺延；表格合并单元格/列宽拖拽/底色/区域粘贴铺开仍排除。

### 6.3 Q-179 实施记录（2026-12-22）

- **回归测试（Harness）**：新增 `richtext/tests_m3.rs` 3 条——
  - 块输入规则：行首 `# `/`> `/`- `/`1. `/`- [ ] `/全角 `＃ ` 空格转换与转换一步撤销回段落、
    再撤销回原文；` ```rust ` + Enter → 代码块（保留语言）；段尾回车新起一段输入 `---` + Enter
    （非首块）→ 分隔线，同样两步撤销。
  - 跨叶格式：跨两段选区 `Ctrl+B` 两段加粗、一步撤销；空选区 `Ctrl+B` 后输入包裹 `**hi**`；
    带格式全选 `Ctrl+C` 输出 Markdown（含 `**bold**` 与其余块）。
  - 剪贴板：结构化 Markdown 粘贴生成标题/列表块并一步撤销；纯文本粘贴留在段落内不拆块；
    公式源码框与 HTML 源码框内粘贴走源事务、其余块不变、一步撤销。
- **发现并修复的真实缺口**：
  - **新建/清空的空段落光标被拉回文首**：`normalize_caret` 对无模型 span 的空叶回落
    `initial_pos`，导致 Enter 新拆空段后下一帧光标回第一段（续写文字落到前段）、空段不可点且
    光标不显示。修复：`typeset::blocks::layout_empty_paragraph`（原 `layout.rs` 分支移出）在
    `editing` 态用 `inline::empty_anchor_line` 补零宽锚点行（保持正文行高；阅读态保持原行为）；
    核心回归 `tests/m3_editing_flow.rs::empty_paragraph_keeps_caret_hit_and_editing_anchor`。
  - **大代码块编辑重排超性能预算**（`cargo xtask selfcheck --perf` `wysiwyg_code` type p95
    30.48ms > 16.7ms）：定位 `layout_code` 每键重排 ~1200 行耗时构成（layout 6ms / items
    3.4ms / push 4.7ms / chunks 1ms / 全量高亮 1.7ms + 事务/场景等）。优化（语义不变）：
    - `render/highlight/incremental.rs`：`HighlightCache` 未命中时以最近一次结果做行级增量
      高亮（公共前/后缀复用、变化行重算并按行状态传播、重收敛复用后缀）；核心单测覆盖单行
      编辑/块注释状态传播/增删行/语言切换与全量逐行等价；高亮 1.7ms → ~0.3ms。
    - `inline::layout_code_line` 单行未超宽快路径：分片宽度测一次并回传、整行 `font_metrics`
      一次、直接构造单行（跳过通用折行与 `measure_range` 再测）；超宽仍走 `layout_built`。
    - `typeset/code.rs`：行号字体/度量提循环外并按位数缓存宽度；快路径直接按回传分片宽度
      生成文本项（免 `inline_query::items` 二次 shaping）并用 `push_fast_code_line` 消费
      `InlineLayout`（免 `push_inline` 克隆 span 与 `measure_range` 三次测宽）；容器预留容量；
      `inline_query::items_into` 避免逐行临时 `Vec`；折行回退路径保持原通用实现。
    - 实测（release，`examples/perf`）：`wysiwyg_code` type p95 30.48 → 12.89ms（`selfcheck
      --perf` 复跑 13.41ms）、open 39.4 → 26.7ms、steady 0.36ms；`wysiwyg_200k` steady 1.99ms /
      scroll 4.88ms / type 7.19ms；`document`/`preview` p95 2.1/4.9ms；1MB heavy open 2229ms /
      scroll p95 27.44ms、宫格 p95 1.9ms 均 PASS。核心快路径回归
      `tests/m3_editing_flow.rs::code_block_fast_path_lays_lines_items_and_leaves`。
- **验证**：核心 `m3_editing_flow` 2 条 + `render::highlight::incremental` 单测；app
  `richtext::tests::m3` 3 条；`cargo fmt --all -- --check`、`cargo clippy --workspace
  --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`、
  `scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --perf --shots`；亮/暗
  `shot --page editor/preview --theme dark` 对照。图片类编辑仍跳过。
