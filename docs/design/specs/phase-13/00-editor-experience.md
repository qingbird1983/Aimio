# Phase 13 设计稿：统一基座上的编辑页体验回归

- 状态：进行中（2026-12-21 所有者确认开工；M1a/Q-173 已实现，待所有者实机验收）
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

## 3. M1b/M1c/M2 设计待补

- M1b 链接面板与行内公式/图片浮层：基于 `Scene.hits`（Link/Image/Math 等）与 `query` 几何
  定位，浮层输入经 `RichEditor.apply_link`/`set_inline_image_full`/`set_inline_image_ref` 与
  行内公式事务；设计评审后补本节。
- M1c 选区工具栏/右键菜单/斜杠命令：统一命令入口（`richtext/command.rs`）供三套 UI 调用；
  几何/定位来自基座选区/行盒查询；设计评审后补。
- M2 属性块编辑重设计：单独设计稿 `01-attribute-block-editing.md`（代码块→表格→容器/源块→图片），
  先定「可编辑状态表达（RichDoc 事务/基座源投影）+ Scene 命中入口 + 浮层交互」，再实现。
