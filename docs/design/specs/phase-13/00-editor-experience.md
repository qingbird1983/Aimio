# Phase 13 设计稿：统一基座上的编辑页体验回归

- 状态：进行中（2026-12-21 所有者确认开工；M1a/Q-173 与 Q-172 已验收；M1b/Q-174 实现完成待验收）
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
  - `DisplayOptions.mark_visibility = MarkVisibility::Shown` 时，行内 spans 构建（`inline_spans`）
    按原子序列合成规范标记并以次要色（`colors.caption`）排入展示文本：
    标题 `# ` 前缀、粗体 `**`、斜体 `*`、删除线 `~~`、高亮 `==`、行内代码反引号、
    链接 `[text](url)`（引用链接 `[text][id]` 由 `FlatInline.link_markup` 保留闭合片段）。
  - 标记 span 的 `ModelMap` 为 `Synthetic`（不对应模型偏移）；展示文本含标记，模型偏移不变。
  - 缓存键已含 `DisplayOptions`，显隐切换自动重排。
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

## 4. M1c/M2 设计待补

- M1c 选区工具栏/右键菜单/斜杠命令：统一命令入口（`richtext/command.rs`）供三套 UI 调用；
  几何/定位来自基座选区/行盒查询；设计评审后补。
- M2 属性块编辑重设计：单独设计稿 `01-attribute-block-editing.md`（代码块→表格→容器/源块→图片），
  先定「可编辑状态表达（RichDoc 事务/基座源投影）+ Scene 命中入口 + 浮层交互」，再实现。
