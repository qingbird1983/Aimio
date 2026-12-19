# Phase-11 设计稿（下）：UI 交互、性能边界、测试与风险

- 状态：设计定稿（2026-12-19 grilling 一轮按推荐确认；待所有者确认方案后实施）
- 日期：2026-12-19
- 关联：[设计稿（上）模型与规则](00-wysiwyg-writing-flow.md) · [Phase-11 方案](../../plans/phase-11-wysiwyg-writing-flow.md) ·
  [Phase-10 报告](../phase-10/report.md) · [ADR-0013](../../adr/ADR-0013-rich-document-model-wysiwyg.md) ·
  [visual-baseline](../../ui/visual-baseline.md) · [layout-standards](../../ui/layout-standards.md)
- 何时读：实现/修改 Phase-11 的 UI 交互（输入路由/浮动工具栏/斜杠菜单/查找条/表格横滚/复杂块面板）、
  测试计划、性能边界与风险预案之前

## 5. UI 交互规格（`aimio-app/src/richtext/`）

### 5.1 输入路由（`input.rs`）

- 字符输入（IME 文本/预编辑提交）：`type_text` / `ime_commit` 走 `effective_marks`（4.4）；输入成功后若
  规则可能触发（文本末尾为空格/全角空格或 Enter 在整段规则时）调用 `rules::detect_block_rule`，命中则
  `set_block_kind(cleanup = marker)`（Structure 步）；两步各自 `sync_rich_to_app`（可只同步一次但历史保留
  两步；实现可先 apply 输入、再 apply 转换后一次 sync，注意中间 revision 会让查找重算一次——可接受）。
- Enter：`flow::enter(app, shift)`；返回 Unsupported 时回落：表格 `table_enter` / 代码块（现已在 flow 内）/
  源码框 `source_insert("\n")` / 其他文本叶（若 flow 已处理不该出现）。Shift+Enter 在非标题文本叶走硬换行。
- Tab / Shift+Tab：先 `flow::tab`；Unsupported → 现有分支（代码块 4 空格 / 源码框 / 表格 `table_step`）；
  `ui.take_key(Key::Tab)` 保持。
- Backspace：先 `flow::backspace` 返回 Some → 应用；None → 现有分支（源码框/表格首格回退/`delete_backward`）。
- Delete：沿用现有（跨格、源码框、`delete_forward`）；表格内方向/退格回退不新增。
- Esc：若斜杠菜单开 → 关闭；查找条聚焦 → 关查找条；浮层开 → 取消；否则清焦点 + 清 pending。
- 复制/剪切：`clipboard::copy_selection` 调模型 `selection_markdown`；粘贴见 4.6。

### 5.2 命令层（`command.rs`）

- `apply_format(app, mark)`：空选区 → `editor.toggle_pending(mark)`（不 sync、只刷新 UI）；非空 →
  `editor.toggle_format(mark)`；失败 toast `app.message = Some(t!("richtext-edit-unsupported"))`（i18n
  新增/复用 `richtext-edit-unsupported`；原文有 `richtext-parse-failed` 等，新增键）。
- `run_link(app, opener)`、`run_block_target(app, target)`、`run_insert(app, block)`、`run_slash_accept(app)`；
  全部走 `with_editor` + `after_edit`（成功 sync/follow；失败 toast）。斜杠清理与目标在同一模型调用。
- `open_math_popover / open_image_panel / open_callout_panel` 统一入口；面板渲染函数在 `render()` 中、canvas
  之前/之后（锚定浮层在 canvas 绘制后叠加，W3 核对 cpui 布局顺序）。

### 5.3 右键菜单补全（`menu.rs`）

- 延续共享 `ui::menu_system::context` + `RichCommand` 枚举；扩充：
  - 编辑：撤销/重做、剪切/复制/粘贴/**粘贴为纯文本**/全选；
  - 格式六项 + 链接（光标在链接内时改为「编辑链接…」/「移除链接」两项或同项打开面板）；
  - **转换为 ▸**：正文、标题 1~6、无序列表、有序列表、任务列表、引用、代码块（按 4.2 可用性禁用）；
  - **插入 ▸**：表格、代码块、公式块、提示块、分隔线、图片（按 4.2 位置可用性）；
  - 条件项：表格行列/对齐（已有）；代码块：更改语言…/复制代码；提示块：编辑提示块…；行内对象：编辑图片…/
    编辑公式…。
- 子菜单/分组：若 `menu_system` 无原生二级菜单，用 `MenuBuilder::custom` 在菜单内渲染可展开分组/二级列表
  （仍走同一 `RichCommand` 分发），不另建菜单系统；W1 前核对实现并在设计稿记录。菜单项文案补 zh-CN/en-US `.ftl`。

### 5.4 选区浮动工具栏（`toolbar.rs`）

- 显示条件：编辑页聚焦 && `!selection.is_empty()` && 正在拖选（`dragging.is_some()`）为 false && 选区不在
  源码框内（源码框用键盘/原生；不显示）；`toolbar.dismissed_revision` 可在 Esc 后隐藏到下次选区变化。
- 位置：由选区起止点的行盒（`geometry::caret_geom_state`/`block_selection` 首末）取上方一行的 top；工具栏
  宽约 6 按钮 + 转换按钮（~250px），水平居中于选区首行矩形并 clamp 到正文列 `[col_x, col_x+col_w]`；上方
  空间不足（top - 36 < 视图顶 + 8）→ 放选区末行下方；与滚动偏移联动（坐标转屏幕/内容坐标，随视口滚动）。
- 内容：Bold / Italic / Strikethrough / Highlight / InlineCode / Link | Convert ▾（下拉：正文、标题 1~6、
  无序、有序、任务、引用、代码块）。按钮 28px 方/圆角，图标用 cpui IconName 既有图标（无对应图标用文本
  字母/现有图标），tooltip + aria label；激活态（该格式在选区/光标样式全开）用主题点亮样式（参考现有
  菜单 `icon_lit`/按钮样式），亮暗走主题 token。
- 交互：点击按钮调用共享命令层；点击/下拉项后 `ui.focus(&canvas)` + `refocus = true`，不抢编辑器焦点；
  `Convert ▾` 复用 `menu_system::dropdown` 或轻量自绘下拉（同一命令分发）。布局/绘制实现优先核对 cpui
  `popover`/`overlay_for`/`floating_panel`；若需自绘则挂在 `render()` 的 canvas 之后按内容坐标转换绘制，
  命中用 `canvas` 外 UI 按钮（cpui 控件天然可点）。
- 激活态判定：有选区 → 选区内该格式 run 全开（复用模型判定思路）；空选区（不显示浮条）工具栏不显示。

### 5.5 斜杠命令菜单（`slash.rs`）

- 触发：编辑页聚焦、光标/选区在**顶层 `Paragraph`/`Heading`**（空选区；文档开头虚拟空段亦可）且当前输入
  字符为 `/` 且它位于行首或前一个字符是空白 → 进入斜杠模式（`SlashMenu { block, path, trigger_offset,
  query, selected }`，`trigger_offset` 为 `/` 的叶偏移；`/` 已作为普通文本插入）。继续输入非空白字符 →
  `query` 追加对应输入后的文本切片（从 trigger+1 到光标）；输入空白 → 关闭菜单（文本保留）；Backspace
  删除到 `trigger_offset` 之前 → 关闭。失焦/点击外部/Esc → 关闭（保留已输入文本）。
- 候选表（`id`/中文/英文/拼音别名/动作）：

  | 键 | 显示 | 别名（过滤） | 动作 |
  |---|---|---|---|
  | paragraph | 正文 | paragraph / zw / text | 转 Paragraph（当前已是则 no-op 关闭） |
  | h1 ~ h6 | 标题 1~6 | heading1..6 / h1..h6 / bt1.. | 转 Heading(n) |
  | bullet | 无序列表 | list / wxlb / ul / - | 转 BulletList |
  | ordered | 有序列表 | ol / yxlb / 1. | 转 OrderedList |
  | task | 任务列表 | todo / rw / task | 转 TaskList |
  | quote | 引用 | quote / yy / > | 转 Blockquote |
  | callout | 提示块 | callout / tsk / note | 转 Blockquote+Callout(Note)（若已有 callout no-op）或插入提示块 |
  | code | 代码块 | code / dmk / ``` | 插入 CodeBlock / 当前空段转 CodeBlock |
  | math | 公式块 | math / gs / $$ | 插入 MathBlock |
  | table | 表格 | table / bg / \| | 插入 Table{cols:3} |
  | hr | 分隔线 | divider / fgx / --- | 插入 ThematicBreak |
  | image | 图片 | image / tp | 插入 Image 占位源码块 |
  | exit-list | 退出列表（仅列表项内？不触发，不列） | — | — |

- 过滤：query 为空显示全部（按上表顺序，常用在前）；非空按不区分大小写的 `id`/中文名/英文/拼音别名前缀
  或子串匹配（拼音全拼/首字母，简单 contains）；无匹配显示「无匹配项」行。
- 键盘（在 `input.rs` 最前拦截，斜杠模式期间）：↑/↓ 移动 `selected`（循环）、Enter/Tab 确认、Esc 关闭；
  字符仍走 IME/文本输入路径进入文档并更新 query（预编辑不更新直到提交）；Backspace 缩短。点击候选项（行矩形
  命中）确认。
- 确认：`run_slash_accept(app, item)` → 调模型一次 `set_block_kind(cleanup = 选区 [trigger_offset,
  caret_offset])` 或 `insert_block(cleanup = 同上)`（`convert` 的 cleanup 支持跨「待删 `/query` 选区 + 目标
  光标」：接口以 `cleanup: Option<&DocSelection>` 先删查询文本，光标落 trigger_offset 后转换/插入）→ 一步
  `EditKind::Structure`；`selection_after` 落目标文本/新块首叶。关闭菜单并 sync。
- 候选菜单渲染：锚定 `/` 光标矩形（`caret_geom_state` 求 y、x 用行首或 `/` 起点）下方（不足翻上方，水平
  clamp 正文列/窗口），单列行高 32px、最大高度 ≤ 视口 60%（超出键盘滚动/鼠标滚轮滚动，`selected` 保持可见）；
  主题 surface/border/圆角/阴影（对齐右键菜单规格）；亮暗 token；aria label。实现优先 cpui `popover`/
  `floating_panel`/应用层 overlay；不成立先报所有者再退化（顶部面板形式）并登记。

### 5.6 复杂块 UI 与查找条 UI（落点小结）

- 查找条：编辑区底部一行（复用源码 `render_bar` 外形：查询输入 + 计数 + 上/下 + 展开替换 + 替换/全部 +
  关闭；i18n 复用 `editor-search*` 键）；输入聚焦时不抢编辑器快捷键（Esc 关条并 refocus）。
- Callout 头：卡片头（图标+标题行）点击打开 `CalloutEdit` 面板（顶部条：类型选择用官方 `select`/分段 +
  标题输入 + 应用/取消；i18n 类型名 `richtext-callout-note|tip|important|warning|caution`）；右键菜单
  「编辑提示块…」同入口。普通引用头无；右键菜单「转为提示块 ▸ Note/Tip/…」新建 callout 头（`set_callout_head`）。
- Frontmatter：摘要行点击/箭头展开为源码框；源码框顶部保留折叠按钮（点击收起）；焦点在源码框时输入走
  `source_insert`；`rebuild()` 后按 `expanded_frontmatter` 恢复展开态。
- 代码块：`layout_code` 记录 pill 矩形与复制按钮矩形（`boxes.rs` 增 `CodeChrome` 或扩 `CodeBox`）；
  `paint_code` 绘制复制按钮（hover 显示或常显小图标，亮暗 token；已复制 1.2s 图标切换）；`input.rs` 鼠标
  按下先判 pill/复制按钮命中（优先于落光标）：pill → `lang_edit` 打开并预填当前语言；复制 → copy_text。

## 6. 性能与边界

- 目标：200KB 文档 `wysiwyg_200k` 稳态/滚动/输入 p95 ≤ 16.7ms 且不劣于 Phase-10 基线（1.41 / 2.55 / 9.23ms
  为参考），`wysiwyg_code`（85KB/1200 行）保持，`wysiwyg_1m` 沿用 heavy 口径（打开 ≤4s、滚动 p95 ≤50ms、
  输入记录实测，1MB 优化不在本轮）。
- 手段：查找仅按 `(query, revision)` 变化重算（不在每帧）；高亮仅绘制可见块；输入规则只读当前块文本；
  结构/转换/替换只克隆工作文档一次并走现有 `finish_plan` 单次 `resync_diff`；斜杠/浮动条状态渲染按需，
  不新增每帧全文档扫描；`rebuild()` 沿用现有全量收集（性能边界同 Phase-10，未新增来源）。
- 新边界（如实登记，不静默）：
  - 源码框（公式/HTML/图片/frontmatter/定义）文本不参与编辑页查找/替换、不参与复制为 Markdown 片段时的
    内部行内序列化（完整块序列化仍按其源码输出）；
  - 行内对象（公式/图片/引用图/脚注/原始 HTML/换行）不被查找命中跨越；替换仅在单个文本叶内；
  - 查找命中上限 10,000（truncated 标记；全部替换只替换已收集命中）；
  - 块转换仅顶层块（嵌套容器内先用退出/斜杠边界）；列表续行/缩进只作用于光标所在项（不批量多列表项）；
  - 斜杠菜单只在顶层文本块（空段/段落/标题）触发；列表/引用/表格/代码块/源码框内不触发；
  - 标题内 `Shift+Enter` 不支持硬换行；表格单元格硬换行依赖 `<br>` 探针；空 frontmatter/空 HTML 不可保存；
  - 复制为 Markdown 后外部纯文本目标会看到标记（有意）；系统富 HTML 剪贴板不做；
  - 参考调研提到但本轮未做：行内定界符/自动配对/智能标点、表格区域粘贴铺开、合并/底色/列宽、HTML 样式
    预览、图片宽度/裁剪、远程图编辑页加载/GIF、脚注/Definition/Raw 可视化编辑、嵌套容器内斜杠/转换。
- 回退/降级：斜杠/浮层机制不成立 → 先报所有者再退化（顶部面板）并在设计与报告登记；表格 `<br>` 探针失败 →
  单元格 Shift+Enter 不做并登记边界；块转换快捷键冲突 → 菜单入口保留并记录。

## 7. 里程碑与测试计划（对应方案 §4）

| 批次 | 新增/改动测试 | 关键断言 |
|---|---|---|
| W0 模型 | `aimio-richtext/tests/phase11_structure.rs`、`phase11_search.rs`、`phase11_paste.rs`、`phase11_clipboard.rs`；`fuzz.rs` 扩操作 | Enter/Tab/Backspace 路由表逐项 + 往返语料；转换矩阵 + 邻块字节不变 + 一步撤销；输入规则表（含全角、排除上下文、marker 清理）；pending/继承/清除时机；find/replace/replace_all/上限/对象跳过；Markdown/TSV 粘贴与回退；selection_markdown 切片往返；callout 头；表格 `<br>` 往返；fuzz 不变量 + 撤销/重做精确还原 |
| W1 结构/转换/pending/链接 | `aimio-app/src/richtext/tests_phase11.rs`（Harness）+ 更新受影响既有测试 | 列表/引用/callout/代码块输入路由；Shift+Enter 硬换行；块转换快捷键/菜单；输入规则触发与两段撤销；空选区 pending（按 Ctrl+B 后键入/IME/点击/Esc/撤销）；跨叶格式；链接面板新建/回显/修改/移除；失败 toast；源码/分栏零回归 |
| W2 查找 | 同上 + 复用 `editor/find_replace.rs` 既有测试 | Ctrl+F/H 编辑页门控；匹配可见文本/跳过对象/代码块与表格单元格可匹配/源码框不匹配；高亮绘制像素或布局断言（全部/当前）；替换当前/全部替换一步撤销/中文替换/无命中；上限标记；切布局互不污染 |
| W3 浮动条/斜杠/表格 | 同上 + 布局数值断言 | 浮动条显示条件/位置/翻转/点击不丢焦点/激活态/转换下拉；斜杠触发/过滤（中英拼音）/键盘/确认清理一步撤销/上下文不触发；宽表 scroll 几何/offset clamp/命中/光标/选区/滚动条拖动；方向键同列与跨格选区/越界；单元格 Shift+Enter 往返与显示；亮暗 shot |
| W4 剪贴板/复杂块 | 同上 + 既有 `tests_w4`/`tests_w5` 更新 | 复制序列化矩阵（marks/前缀/表格/对象/源码块）；粘贴 Markdown/TSV/回退/粘贴为纯文本/源码框右键粘贴、保真与一步撤销；公式浮层（打开/预览/应用/取消/撤销/右键保留）；图片/引用图面板；代码块语言 pill 点击/复制按钮；callout 类型/标题/清除；frontmatter 展开/编辑/折叠/非法 YAML 保留 |
| W5 收尾 | 全量 + perf + shot + `specs/phase-11/report.md` | A1~A10 逐条证据；`wysiwyg_200k`/`wysiwyg_code`/`wysiwyg_1m` 数字对照；亮暗 shot；无障碍 role/label；门禁五件套 + check-size/check-secrets；所有者实机验收（报告如实记录） |

- 文档同步：`architecture/02-app-modules.md`（richtext 组职责补新模块）、`crates/aimio-richtext/README.md`、
  `crates/aimio-app/AGENTS.md`、根 `AGENTS.md` 仓库地图如需（无新 crate/组则不变）、`CHANGELOG.md`、
  `roadmap`；i18n 键补 zh-CN/en-US `.ftl`；无障碍 aria label/tooltip 齐备。

## 8. 风险与预案

| 风险 | 级别 | 预案 |
|---|---|---|
| 结构编辑/块转换与导出往返不一致（空项、嵌套、空段占位、callout 头丢弃） | 高 | W0 先以行为表 + 矩阵单测 + 语料往返 + fuzz 锁定；所有新块规范化序列化后 `import` 语义等价再进 UI；不支持的组合 `Unsupported` + 提示，不静默 |
| 输入规则在中文 IME/全角/已有格式下误触发或吞字 | 高 | 仅顶层 plain 前导 marker；排除代码/源码框/表格/引用/列表/链接/行内代码/对象；全角映射单测；两段撤销保底；Harness 覆盖 IME 提交与误触发语料 |
| pending 状态生命周期错误（残留样式、撤销后残留） | 中 | 清除集中在 `set_selection`/undo/redo/reload/强事务/失焦；不进历史；单测 + Harness 覆盖连续输入/删除/移动/Esc/撤销/IME |
| 查找替换跨快照错位/全部替换半途、高亮性能 | 中 | 所有替换进模型 `EditPlan`；`replace_all` 内部重新 find + 逆序替换；UI 以 `revision` 失效缓存；高亮仅可见块；上限 10,000 + 截断标记；fuzz/往返测试 |
| 浮动条/斜杠/公式浮层定位、裁剪与键盘焦点在 cpui 下的可行性 | 中 | W3/W4 前核对 `popover`/`floating_panel`/`overlay_for`/`menu_system`/painter 裁剪/滚轮字段；优先官方机制；不成立先报所有者再退化（顶部面板）并登记边界；Harness 验证点击不丢焦点、边缘翻转、Esc、键盘路由 |
| 表格 `<br>` 硬换行在往返/预览/编辑页不一致 | 中 | W3 探针先行；不通过则该项登记已知边界，不阻塞其余 A7；段落硬换行独立可交付 |
| 宽表横滚几何与命中/光标/选区/自动滚动不一致 | 中 | 每表独立 offset + 视口裁剪矩形；几何单测锁换算；滚动只在表格矩形内消费；列宽变化 clamp |
| 新交互使 200KB 性能回退 | 中 | 查找按 `(query, revision)` 重算；高亮只画可见块；输入规则只读当前块；每批跑 `--perf` 对照基线，回退先修再进下批 |
| 复制语义变化影响外部使用 | 低 | 有意行为（Markdown）；粘贴回退 + 粘贴为纯文本可恢复字面；CHANGELOG 写明；单测覆盖 |
| 真实窗口 IME/浮层/横滚手感无法离屏完全验证 | 中 | 每批 Harness + 布局断言；最终所有者实机验收；报告如实记录偏差与未达项 |
| 块转换快捷键 `mod-alt-0..6` 写法/AltGr 冲突 | 低 | W1 开工核对；冲突则菜单入口保留 + 默认键位调整或留空，记录实施记录 |

## 9. 实施记录（W0 起逐批回填）

- 待 W0 开工后按批次回填：交付文件、关键决策微调、门禁证据（`passed / failed / skipped / not run` 分级）、
  性能数字、已知边界与顺延变化。
- **W0 模型规则与事务（2026-12-19，模型层完成，passed）**：`aimio-richtext` 新增 `flow` / `convert` /
  `rules` / `search` / `clipboard` / `callout` 模块并扩展 `paste` / `source` / `edit` / `mutation` /
  `history` / `import` / `inline`；大文件按目录子模块拆分（`flow/`、`convert/`、`edit/`、`history/`）
  以过 `check-size` 源文件 600 行上限。证据：`cargo test -p aimio-richtext --locked`（新增
  `phase11_structure` 20 题、`phase11_search` 6 题、`phase11_paste` 5 题、`phase11_clipboard` 5 题，
  fuzz 扩到 21 类操作）通过；`cargo clippy -p aimio-richtext --all-targets --locked -- -D warnings`、
  `cargo fmt --all -- --check`、`bash scripts/check-size`、`bash scripts/check-secrets` 通过。实施差异：
  硬换行 `Break` 在段落首尾/相邻/表格单元格输出 `<br>`（独立 `<br>` 块导入为仅含 Break 的 Paragraph），
  行内对象保持独立 run 不参与同 marks 合并；`set_callout_head` 增加 selection 参数以产出单步 `EditPlan`。
  W0 未接入 `aimio-app`（W1 起）；W1 前仍待核对块转换快捷键/AltGr 与 cpui 浮层/裁剪/滚轮 API。
- **W1 结构编辑、块转换、pending 与链接面板（2026-12-19，UI 层完成，AI 自测通过）**：`aimio-app/src/richtext/`
  `input.rs` 接入 `flow`（Enter/Tab/Shift+Tab/Backspace/Shift+Enter）与 `rules`（Type/Enter，含全角与两段撤销）、
  IME 提交规则检测；拖选/方向键/失焦/Esc/锁/切布局/离开编辑页清 pending，每次输入单次同步；`command.rs` +
  `link_panel.rs` 提供格式（空选区 pending）/块转换/插入/移除链接与失败 toast `richtext-edit-unsupported`；
  链接面板升级为三字段（非空选区预填文字 + URL/title、空选区新建、光标在链接内回显/编辑/移除、Ref 填 URL
  转 Inline），校验提示 `richtext-link-text-required` 保持面板；`menu.rs` + `menu_groups.rs` 补「粘贴为纯文本」、
  「转换为/插入」可展开分组（按 4.2 可用性禁用）与链接内「编辑链接…/移除链接」条件项；`input_source.rs`
  拆出源码框输入；i18n 补 zh-CN/en-US 菜单/面板/快捷键键。快捷键核对：cpui `mod-alt-0..6` 在非 Apple 平台
  解析为 `Ctrl+Alt+0..6`，与 Windows AltGr 输入字符冲突；故 7 个块转换动作加入 `shell/shortcuts_defs.rs`
  DEFS 但**默认留空**，设置页可录制/冲突检测，`keymap()` 按 DEFS id → cpui 动作名映射配置覆盖（修既有下划线
  id 覆盖不生效），菜单与输入规则入口保留。右键菜单机制：`ui/menu_system.rs` 无原生二级菜单，以
  `MenuBuilder::custom` + 新 `menu_system::custom_item` 在面板内渲染可展开分组（状态 `menu_expand`，同一
  `RichCommand` 分发）；自定义分组行未并入 `state.rows` 上下键循环（鼠标/聚焦激活，标准项键盘导航不变）。
  测试：Harness `tests_phase11.rs`（3 题：结构/规则/pending）+ `tests_phase11_ui.rs`（3 题：链接面板/右键菜单/
  快捷键门控）、`shortcuts_tests.rs`（未绑定默认 + 录制覆盖 + keymap 映射）；门禁 fmt/clippy/test/check-size/
  check-secrets 通过；`selfcheck --perf --shots` 属 W5，本轮 not run。
- **W2 编辑页查找/替换（2026-12-19，UI 层完成，AI 自测通过）**：新增 `aimio-app/src/richtext/find.rs`：
  `FindEdit` 状态（`open/replace_open/query/replacement/results/current/searched_query/searched_revision` +
  `focus_query/bar_focused/scroll_pending` 与按叶分组 `marks` 索引），仅在 query 或 `editor.rev()` 变化时
  调用 `aimio_richtext::search::find` 重算，`current` clamp/查询变化归零；`paint.rs` 对可见可编辑叶叠加命中
  背景（全部 `HIGHLIGHT_CURRENT.alpha(0.22)`、当前实色 `0xfab818`，绘制函数 `find::paint_line_highlights`，
  不改 layout 缓存），命中滚动 `find::scroll_to_match` 用命中起点 `DocPos` 的 caret 几何或估算块 y 调整滚动
  偏移一次，不改编辑器选区；替换当前用模型 `RichEditor::replace_match`（独立 `EditKind::Other` 步）后在
  新 revision 上定位到替换点之后的下一个命中，全部替换用 `replace_all`（`EditKind::ReplaceAll` 一步撤销），
  失败走 `richtext-edit-unsupported` toast；10,000 上限在计数旁显示 `+` 并附 tooltip。`editor/find_replace.rs`
  抽共享外壳 `render_find_bar`（`FindBarState`/`FindBarAction`，源码与编辑页各自持有状态）；搜索算法改调
  `aimio_richtext::search::find_ranges` 单一真源。快捷键门控在 `shell/shortcuts.rs`：`is_editing_page()` 走
  `rich_toggle_find/replace`，其余 `editor_visible` 走原 `toggle_find/replace`，两套查找状态互不污染。
  Esc 只在 `bar_focused`（上一帧查找条输入框聚焦）时由查找条消费并回焦编辑区；编辑区聚焦且条打开时
  `input.rs` Esc 关条并 `refocus`。共享外壳 additive 行为：查询框 Shift+Enter = 上一个、替换输入 Enter =
  替换当前（源码查找 Enter/按钮/全部替换原行为保持）。i18n 新增 zh-CN/en-US `editor-replace-current`/
  `editor-replace-toggle`/`editor-search-close`/`editor-search-truncated`。测试：Harness
  `tests_phase11_find.rs` 4 题（Ctrl+F/H 与布局互不污染/Esc 回焦、可见叶匹配/跳过行内对象与公式源码框/
  代码块与表格单元格/10,000 上限 `+`、当前实色与其它淡色像素断言/Enter 与 Shift+Enter 跳转滚动/不改选区、
  替换当前与全部替换一步撤销/中文/无命中 toast）；既有 `editor/find_replace.rs` 单测（算法改调
  `find_ranges`）与 `tests/source_editor.rs` 10 题回归通过。门禁 fmt/clippy/test/check-size/check-secrets
  通过；`selfcheck --perf --shots` 属 W5，本轮 not run。已知边界：查找条为顶部/底部行式外壳（非浮层），
  路径/命中计数每次重算受 10,000 上限截断。
- **W3 浮动工具栏、斜杠命令与表格修复（2026-12-19，UI 层完成，AI 自测通过）**：新增
  `richtext/toolbar.rs`（`ToolbarState { dismissed, convert_open, first, seen }`：非空选区、聚焦、非拖选、
  非源码框时显示；自绘非聚焦 `Role::Button` canvas + tooltip + aria label，按下时 `ui.focus(canvas)` 防
  焦点被清；`Ui::overlay(Place::At)` 按选区首行居中并 clamp 正文列/窗口，上方不足翻到选区下方；格式激活
  态按选区内可见文本全开（链接全在 link run 亦点亮）；Convert 下拉经 `menu_groups::convert_choices` +
  `run_block_target` 同命令分发；Esc 仅收起浮条保留选区与焦点直到选区变化）、`richtext/slash.rs`
  （`SlashMenu { block, path, trigger_offset, query, selected, first }`：顶层 Paragraph/Heading 行首或空白
  后输入 `/` 打开，17 候选按 id/中文/英文/拼音别名子串过滤，`↑↓`/Enter/Tab/Esc/点击，无匹配行，确认以
  `cleanup = [trigger, caret)` 调 `set_block_kind`/`insert_block` 单步 Structure 撤销；锚定 `/` 光标行、
  翻转/clamp、最大高 60% 视口滚动；`validate` 读取 `editor.doc` live 文本避免同帧 display 未重建）与
  `richtext/popup.rs`（共用 32px 行自绘弹层，`Role::MenuItem`，外部点击遮罩，不抢焦点）；表格侧
  `table_scroll.rs`、`TableMetrics/TableBox` 增 `content_w/viewport_w/scrollable/offset_x` 与
  `RichEditorState.table_hscroll/table_drag`，布局每帧 clamp/retain；`paint_table.rs` 按视口裁剪网格/表头
  底色/边线并绘制表底滚动条（轨道/滑块，拖动按比例改偏移）；`paint.rs` 拆分 `paint_inline.rs`（原文件
  594→约 480 行以过 600 行上限），单元格文本/选区/高亮/对象按字形手工裁剪（cpui `Painter` 无公开裁剪）；
  `geometry.rs` 命中/光标按偏移换算，`navigate.rs` 表格内 `↑↓` 同列移动（Shift 保留 anchor 跨格选区，
  表头再上/末行再下越界到相邻可编辑叶），`scroll_caret_into_view` 调用 `ensure_cell_visible` 最小滚动使
  目标格可见。i18n 补 zh-CN/en-US `richtext-slash-empty`。证据：新增 Harness
  `tests_phase11_w3.rs` 4 题 + `tests_phase11_w3_table.rs` 4 题（浮条显示/位置/翻转/激活态像素/点击不丢
  焦点/转换下拉/Esc/源码框隐藏；斜杠触发/过滤/键盘/点击/一步撤销/空白与 Esc/滚动/上下文门控；宽表偏移
  clamp/横向与 Shift+滚轮/滚动条拖动/命中与光标偏移/视口外背景像素；同列方向键/Shift 跨格/越界；方向键
  自动滚动表格；单元格 `<br>` 往返/编辑页 2 行布局与行高/预览不出现字面 `<br>`），`tests_w4` 在
  Shift+Tab 选区后点击表头前补 Esc 收起浮条；`cargo fmt --check`、`clippy --workspace --all-targets
  --locked -- -D warnings`、`test --workspace --locked`（`aimio-app` lib 414 passed）、Git Bash
  `scripts/check-size`（仅 briefs/tmp 本地目录软提醒）与 `scripts/check-secrets` 通过；`selfcheck --perf
  --shots` 属 W5，本轮 not run（亮暗 shot 未单独产出）。cpui 核对：`Painter` 无裁剪 API → 表格视口手动
  裁剪（网格裁矩形、行内按字形截断）；`Input.scroll/scroll_x/shift` 可用，但 `Context::route_scroll` 在
  App UI 前把纵向滚轮路由给外层页面 scroll → 表内 Shift+滚轮通过 `set_scroll_offset(previous)` 抵消并
  消费为横向偏移（Harness 验证 `view_offset` 不变）；浮条/斜杠/下拉统一用 `Ui::overlay(Place::At/Fill)`
  + 自绘非聚焦 canvas（未复用会接管焦点的 `menu_system`），遮罩接外部点击并在按下帧请求焦点回 canvas。
  已知边界：单元格 `<br>` 在锁定阅读预览渲染为空格而非换行（模型往返与编辑页折行/行高均通过，编辑页
  `Shift+Enter` 保留）；浮条悬浮会遮挡选区上方正文（Esc 收起或点别处；`tests_w4` 已相应更新）；表格横向
  滚轮仅在指针位于可滚表视口内消费，非可滚表/表外仍滚页面；转换下拉/斜杠行不提供键盘循环（斜杠有
  ↑↓，转换下拉为鼠标点击）；窄窗口下转换下拉 12 项可能限制在 60% 视口高度以内而不可滚动。
- **W4 剪贴板与复杂块 UI（2026-12-19，UI 层完成，AI 自测通过）**：新增 `richtext/clipboard.rs`（复制/剪切改走
  模型 `selection_markdown`，`geometry.rs` 删手写 `selected_markdown`/`object_markdown`；粘贴统一入口：
  `looks_structured_markdown` 命中先 `paste_markdown`，失败/非结构化回退 `editor.paste`，`plain=true` 强制
  纯文本，源码框内走 `source_insert` 修右键粘贴；IME pasted、右键 Paste/PastePlain 共用）、
  `richtext/inline_panels.rs`（`MathEdit` 锚定胶囊的 `Ui::overlay(Place::At)` + `Place::Fill` 遮罩：TeX 输入
  autofocus + `MathCache` 实时预览 + 错误行 + 应用/取消，点击胶囊或对象选区 Enter 打开，Esc/外点取消，
  浮层改在 `handle_input` 前渲染避免当帧 Enter 被输入框当提交；`ImageEdit` 扩 `ImageKind::{Image,ImageRef}`
  三字段 url/alt/title 或 identifier/label/alt，右键与点击胶囊/对象选区 Enter 同一入口，import shorthand 的
  label 等于 identifier 时预填为空）、`richtext/callout_panel.rs`（`CalloutEdit` 顶部条：应用层分段控件 5 类
  + 无 + 标题 + 应用/取消，点击 callout 头/右键编辑进入，`set_callout_head` 一步撤销；普通引用右键「转为
  提示块 ▸」经 `menu_groups::callout_choices` 直接设置默认标题）、`richtext/chrome.rs`（代码卡 pill/复制
  按钮命中、callout 头命中、frontmatter 展开/折叠命中、行内对象胶囊矩形 `object_rect_state` 与点击/选区
  命中）、`display_stamp.rs`（展示项修订戳从 `display.rs` 拆出守 600 行）。`BlockLayout` 增
  `chrome_pill/chrome_copy/chrome_fold`；`paint_code` 常显复制图标与 1.2s 已复制切换（`copied_code` 按
  `ui.elapsed` 过期重绘），右键菜单加「复制代码」；frontmatter 展开为 `SourceKind::Frontmatter` 源码框
  （`collect_display` 接收 `expanded_frontmatter`，卡片右上折叠按钮收起；文本走 `source_insert`，
  `set_source_block` 拒绝空 raw 保持原值，非法 YAML 原样 raw 保留不重解析）。i18n 补
  `richtext-code-copy-action`、`richtext-image-title-placeholder`、`richtext-image-ref-*`、
  `richtext-inline-math-error`、`richtext-callout-*`。证据：Harness `tests_phase11_w4.rs` 4 题 +
  `tests_phase11_w4_blocks.rs` 2 题（复制 Markdown、结构化 Markdown/TSV 粘贴/回退/纯文本/源码框粘贴；代码
  pill/复制按钮/复制菜单；公式浮层点击与对象选区 Enter/应用/Esc、图片 title 与引用图标识/alt、右键入口；
  callout 编辑/清除/引用转换/右键入口；frontmatter 展开编辑/空 raw 拒绝/非法 YAML 保留/折叠/公式源码框
  粘贴），`tests_w4` 图片面板断言改为 3 输入；`cargo fmt --check`、`clippy --workspace --all-targets
  --locked -- -D warnings`、`test --workspace --locked`、Git Bash `scripts/check-size`（仅 briefs/tmp 软提醒）
  与 `scripts/check-secrets` 通过；`selfcheck --perf --shots` 属 W5，本轮 not run（亮暗 shot 未产出）。cpui
  核对：行内公式浮层沿用 W3 的 `Ui::overlay(Place::At/Fill)`；text_input 在遮罩上层 overlay 中可正常输入与
  提交，需在 `handle_input` 前渲染避免同帧 Enter 误提交；`Input.text` 注入粘贴在 Harness 可模拟 IME 粘贴
  路径，系统剪贴板右键粘贴由 `menu_clipboard` 打开菜单帧读取一次。已知边界：代码块 pill/复制按钮与
  frontmatter 折叠按钮为画布内自绘命中区（编辑器 canvas 统一 aria label，无独立按钮无障碍节点）；空
  frontmatter raw 删除被静默拒绝（保持原值）；公式浮层外点取消有遮罩实现，Harness 以 Esc 覆盖取消路径；
  源码框复制仍按整个块源文本输出（部分选择输出选中源文本行内切片口径见模型）。
- **W5 收尾与验收（2026-12-19 自检；2026-12-20 所有者实机验收通过并构建安装版）**：新增 `richtext/chrome_ui.rs`：
  为代码卡语言 pill、复制代码/已复制代码、callout 头、frontmatter 展开/折叠、行内公式/图片/引用图胶囊叠
  透明非聚焦 `Role::Button` + aria label + tooltip 的 overlay 按钮，按视口 `ys.partition_point` 只收集可见
  块；动作与画布路径一致（语言面板/复制+`copied_code`/callout 面板/frontmatter 切换/行内对象面板），
  `input.rs` 移除重复画布命中分支；公式浮层实时预览 canvas 增 `Role::Image` + `richtext-inline-math-preview`。
  i18n 增 `richtext-code-copied`、`richtext-frontmatter-expand/fold`、`richtext-inline-math-preview`。新增
  Harness `tests_phase11_w5.rs` 1 题（chrome 按钮 Role/aria/点击动作、frontmatter 展开折叠、callout 面板、
  语言面板、复制后标签切换与 1.4s 回退、公式/图片胶囊可访问名称与面板、工具栏按钮/下拉 MenuItem、公式
  预览 Image、斜杠菜单 MenuItem）；`tests/code_block.rs` 4 题改用 `common::wait_until` 等待后台解析，
  修复自检竞态 flake。门禁证据：`cargo fmt --check`、`clippy --workspace --all-targets --locked -- -D
  warnings`、`test --workspace --locked`（`aimio-app` lib 421 passed）、`cargo xtask selfcheck --perf
  --shots` 全 PASS、`scripts/check-size`（仅 briefs/tmp 软提醒）、`scripts/check-secrets` 通过。性能（release，
  1300×820 亮色）：200KB `document` 12.4/1.7ms、`preview` 12.1/1.2ms、`wysiwyg_200k` open 150.8ms / steady
  p95 1.56ms / scroll p95 3.90ms (max 4.00) / type p95 9.98ms (max 14.45)（≤16.7ms PASS；独立复跑
  1.56~2.33 / 3.53~4.55 / 9.98~12.26ms；相对 Phase-10 基线 1.41/2.55/9.23 略高 +0.15/+1.35/+0.75ms，预算内
  如实登记偏差）；`wysiwyg_code` 25.9/0.47/2.38/9.19ms PASS；1MB heavy open 2260.1ms（≤4s）、steady
  12.63ms、scroll p95 21.23ms (max 22.65，≤50ms)、type p95 53.56ms PASS（heavy 口径；输入为已知边界）；
  `gallery` p95 1.9ms。
  亮暗截图：`tmp/shots/selfcheck/` 9 页亮色；`tmp/shots/w5/{light,dark}/` 9 页暗色 + `wysiwyg.png` /
  `wysiwyg-w5.png`（`w5-mini.md` 含 frontmatter/callout/代码卡/宽表/行内胶囊），逐张自查无截断/重叠、亮暗
  token 一致。无障碍复核：编辑 canvas 为 `MultilineTextInput` + label/value（>256KB 截断前缀）；浮层按钮/
  菜单项/输入/分段控件/公式预览角色齐全；已知边界：透明 chrome 按钮为非聚焦 canvas（有 Role/名称/tooltip，
  不等同 Tab 焦点控件），表格横向滚动条无独立 ScrollBar 节点（键盘方向键/Tab 自动滚入），完整读屏逐块
  编辑语义不作硬验收。所有者已实机验收通过（2026-12-20），验收后构建
  `dist/aimio-md-0.1.0-setup.exe`（7,213,816 B，`cargo build --release -p aimio --locked` +
  `ISCC.exe installer\aimio-md.iss`，0.1.0 未升版）。详见 [阶段报告](report.md)。