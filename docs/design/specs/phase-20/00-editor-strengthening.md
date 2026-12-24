# Phase 20 设计稿 00：编辑器强化（输入手感 + 容器与定义编辑 + 块级重排）

- 状态：设计定稿（2026-12-24 grilling 三轮所有者「按推荐」确认；待实施）
- 日期：2026-12-24
- 关联：[Phase-20 方案](../../plans/phase-20-editor-strengthening.md) ·
  [Phase-13 设计稿 00](../phase-13/00-editor-experience.md) ·
  [Phase-13 设计稿 01](../phase-13/01-attribute-block-editing.md) ·
  [ADR-0013](../../adr/ADR-0013-rich-document-model-wysiwyg.md) ·
  [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [ADR-0017](../../adr/ADR-0017-editor-display-uses-base.md) ·
  [standards/10](../../standards/10-ui-delivery.md) · [standards/11](../../standards/11-backend-first.md) ·
  [research/24](../../research/24-wysiwyg-editor-references.md) ·
  [icons](../../ui/icon-system.md) · [typography](../../ui/typography.md)
- 何时读：实现 Phase-20 任一里程碑（M1 输入手感 / M2 嵌套容器与 Definition / M3 块手柄与菜单 /
  M4 拖拽排序）之前；改编辑页输入路由、块级覆盖层、`document/rules`、`document/convert`、
  源码框布局之前。

## 1. 总原则（继承 Phase-13 §1，不可违反）

1. **显示层唯一基座（ADR-0017）**：块手柄、块菜单、拖拽指示线都是覆盖层，几何只消费基座
   `LaidDoc` 顶层块位置 + 滚动容器/canvas 窗口坐标换算；不新增自造排版或行盒符号。
2. **编辑真源唯一（ADR-0013）**：输入规则、自动配对、智能标点、块移动/删除、容器内转换/插入都
   产出模型事务，经 `RichEditor` 公开入口提交；app 不直接改文档模型。
3. **逻辑归后端（ADR-0016）**：规则与可用性判定在 `aimio-markdown::document`（零 UI）；app
   `richtext/` 只做输入路由、开关读取、浮层绘制与快捷键接线。
4. **结构守卫**：`tests/structure_guard.rs` 与 `aimio-markdown/tests/dependency_guard.rs` 随实现扩展；
   新模块不得出现自造排版符号。
5. **许可纪律**：自动配对/智能标点本仓自研（plinth 现仓库为 GPL-3.0-or-later，只读思路禁抄）。

## 2. 现状事实

- **块级输入规则**：`document/rules.rs::detect_block_rule` 只认**顶层 plain 段落**的行首前缀
  （`# `、`> `、`- `、`1. `、`- [ ] `、围栏语言行、`---`，含全角映射），`apply_block_rule` 清理
  marker + 转换/插入（Phase-13 两段撤销口径：先前缀键入、后结构转换）。**没有行内规则**。
- **行内字符输入**：`document/edit` 的插入事务带待生效 marks 与样式继承；app 输入路由在
  `richtext/input.rs`；IME 预编辑走临时显示态（P-054），提交才写模型。
- **嵌套容器**：`convert/availability.rs::{can_convert_target, can_insert_block}` 只按顶层块计算；
  `convert/apply.rs` 只做顶层块转换/插入；`richtext/slash_menu.rs` 只对顶层 `Paragraph/Heading`
  （`PlacePath::Text`）且行首/空白后 `/` 触发；列表项/引用/callout/脚注正文内没有转换/插入入口。
- **Definition**：`BlockKind::Definition { raw }` 已在模型/导入/导出/语义层存在；排版对
  `LayoutFamily::Definition` 返回高度 0，编辑页看不到、改不了。
- **块级覆盖层基础设施**：`richtext/mod.rs` 按 canvas → 覆盖层顺序渲染；`blocks.rs` 维护编辑页
  `UiState` 与 `Scene.hits` 路由；`selection_toolbar.rs`/`slash_menu.rs`/`context_menu.rs`/
  `popup_list.rs` 是现成的非聚焦浮层与列表先例；`input.rs` 已处理拖选指针与 `drag_origin`；
  `ui::menu_system` 已有打开/关闭/键盘导航/外部点击关闭机制。
- **配置与设置**：`Config.show_markup` 是「设置 › 外观 › 文档」分组既有开关先例（持久化/测试口径）；
  设置页 8 分区：通用/外观/文档/模型/翻译/资料库/快捷键/关于。
- **快捷键**：`shell/shortcuts.rs` + 可录制动作表；`Alt` 修饰已有解析。块级动作与翻译/查找门控
  沿用 `rich_editor` 聚焦判定。

## 3. M1 设计：输入手感（A1）

### 3.1 规则集（纯逻辑归核心）

- 新增核心模块（暂名 `document/inline_rules.rs`，与 `rules.rs` 同级；入口随实现定）：
  - **定界符自动转换**：`**x**` → 加粗、`*x*` / `_x_` → 斜体、`~~x~~` → 删除线、
    `==x==` → 高亮、`` `x` `` → 行内代码。触发：刚键入闭合定界符末字符；光标前存在匹配开定界符，
    中间内容非空、不含对象/换行；开定界符位于行首/空白/标点边界（避免 `a*b*c` 误伤）；中文全角
    不触发。结果：删除两段定界符并给中间文本加对应 marks，**一个事务**。
  - **自动配对**：开字符表 `(` `[` `` ` `` `"` `'` `*` `_` `~` `=`。键入开字符时插入开+闭字符、
    光标居中（**一个事务**）。有选区时键入配对字符 → 用开+选区+闭包裹（替换选区）。门控：光标
    右侧为字母/数字时不补闭合；仅 ASCII 键入；IME 组合提交不触发；粘贴/多字符输入不触发。首版不做
    「退格成对删除」（逐字符删除，行为可预期）。
  - **智能标点**：仅 ASCII 序列 `--` → `—`、`...` → `…`（替换前两字符为单字符，一个事务；再前
    一字符为同符号时不触发，避免 `---` 连续歧义）。**不做**引号弯引号转换；链接 `[text](url)`
    不自动转换。
- **触发域排除**：代码块与源码框（公式/Mermaid/HTML/Raw/frontmatter/Definition）内**不做**定界符
  转换与智能标点，仅保留括号类配对（`(` `[` `` ` `` `"` `'`）；表格单元格与普通文本叶同口径。
- **撤销语义**：规则与键入合并为单事务（一步撤销回到触发前状态）；块级输入规则的两段撤销口径不变。
- **接缝**：app 字符输入路径先查核心规则（返回可应用计划/说明）→ 命中则走 `RichEditor` 事务并
  `after_edit`，未命中走既有 `insert_text`。规则不读 app 状态，不引入每帧扫描。

### 3.2 开关

- `Config.input_assist: bool`（默认 `true`）；「设置 › 外观 › 文档」加一行「输入辅助」开关
  （i18n 键中英），持久化、测试同 `show_markup`。关闭后三条规则全部失效，键入行为退回现状。

### 3.3 M1 验证要点

- 核心：每条规则的命中/边界/不误触发/一步撤销单测（含 `a*b*c`、`* *`、代码块、源码框、全角、
  光标右侧单词字符、`---`）。
- app Harness：键入 `**粗**` 加粗一步撤销、`(` 补 `)` 居中、选区包裹、`--` 变 `—`、开关关闭后
  普通键入、粘贴不触发、IME 提交不触发；200KB 输入 perf 不劣化。

## 4. M2 设计：嵌套容器与 Definition（A2/A3）

### 4.1 嵌套容器内斜杠与块转换

- **核心作用域扩展**：`can_convert_target` / `can_insert_block` 支持「选区所在局部兄弟块序列 +
  所在容器」；`convert` 的转换/插入在容器 `children` 内完成，保持路径定位与 `DocPos` 迁移。
  不复制第二套算法：把顶层序列与容器子序列统一为同一局部序列操作。
- **容器范围**：列表项内段落、引用正文段、callout 正文段、脚注正文段；**不脱出容器**，不可在容器内
  表达的目标显式禁用（由核心可用性矩阵给出，UI 不猜）。
- **app 门控**：`slash_menu` 由「仅顶层 Paragraph/Heading」扩为「容器内文本叶」（仍排除表格单元格、
  代码块、源码框、纯容器自身）；右键「转换为 / 插入」同源可用性；确认执行走同一命令层与事务，
  清理 `/query` 与目标一步撤销。
- **不纳入**：嵌套容器内的块级输入规则（`# ` 等）；拖拽/块手柄不作用于嵌套块。
- **验证**：核心可用性矩阵（各容器 × 各目标）；容器内插入/转换后导出并重导入语义一致的往返语料
  （列表项内表格/代码/引用、callout 内列表、脚注内代码块等）；app Harness（容器内斜杠/右键/撤销）。

### 4.2 Definition 编辑入口

- **布局**：编辑态把 `BlockKind::Definition` 按原文位置投影为源码框（复用
  `source_box::layout_editable_source` / `append_source_card` 的 `Consecutive` 映射）；阅读/预览/
  翻译/缩略图保持高度 0。
- **编辑**：放开 `query::caret` 对 Definition 文本叶的可编辑判定；输入经既有源文本事务
  （`edit_source_block` 或专有入口），空源拒绝、一步撤销；引用解析随重解析生效。
- **验证**：核心（编辑态布局有高/映射可编辑、阅读态 0 高、编辑与撤销往返、空源拒绝）；app
  Harness（Definition 源码框出现/编辑/撤销/阅读页隐藏）；导出重导入一致。

## 5. M3 设计：块手柄、块菜单与上下移动（B1）

- **范围**：仅**顶层块**（嵌套容器内块不显示手柄）。
- **手柄**：悬停或光标所在顶层块时显示于正文列左缘外侧（gutter）；窄窗/窄列时钳制在窗口内，不
  覆盖正文首字符。图标/尺寸走 [icon-system](../../ui/icon-system.md) 与官方按钮原子（Q-197 语法口径），
  非聚焦不抢编辑器焦点与选区，带 `Role::Button`、`aria_label` 与 tooltip。
- **块菜单**：点击手柄打开，复用 `ui::menu_system`（或现成非聚焦列表）机制；四项：上移、下移、
  复制 Markdown（写剪贴板，不改文档）、删除块；首块上移/末块下移禁用。Esc/外部点击关闭且回焦。
- **快捷键**：`Alt+↑` / `Alt+↓` 上下移动当前顶层块；动作进快捷键表可录制（设置 › 快捷键），
  编辑页聚焦门控与既有动作一致。
- **事务**：核心新增块移动/删除入口（`RichEditor` façade，`EditKind::Structure` 一步撤销）；移动后
  光标/选区随被移动块保持相对 offset；删除后落邻块起点；落空/单块等边界确定性处理。
- **验证**：核心事务单测（上下移动/边界/删除/撤销/光标）；app Harness（手柄显隐、菜单位置与
  禁用态、四项动作、一步撤销、快捷键、窄窗钳制、无障碍名、嵌套块不显示）。

## 6. M4 设计：拖拽排序（B2）

- **拖动状态**：手柄 pointer down + 移动超阈值进入拖动（源块 id、指针 y、目标插入 index、自动滚动）；
  Esc/右键/失焦取消并还原；拖拽中不触发选区、块菜单与全局动作。
- **落点计算**：指针 y 与各顶层块顶/底中点比较得插入 index；显示块间水平指示线（正文列宽，
  accent 2px，亮暗走 theme token）；落回原位无操作；仅顶层块之间（不可拖进容器）。
- **自动滚动**：指针靠近滚动容器上下边缘时按帧滚动；长文档窗口化估算块的 tops 按 `LaidDoc`
  近似值 clamp，释放后缓存失效重排。
- **事务**：释放时核心 `move_top_block` 重排事务（一步撤销）；取消无文档变更。
- **前置核对**：开工先核对 cpui 官方指针事件/捕获/拖拽能力（[cpui-docs] 技能与 `third_party/cpui`），
  不成立先报所有者定退化方案，不静默降级。
- **验证**：核心重排事务（上移/下移/跨多块/撤销/字节保真）；app Harness（拖动阈值/落点/指示线/
  取消无变更/边缘自动滚动/一步撤销/暗亮主题）。

## 7. 文档/文案/守卫

- i18n：输入辅助开关、块手柄 aria、块菜单四项文案（中英）。
- 文档：各里程碑实施记录回填本设计稿；方案/设计/实施记录进 `specs/phase-20/`，阶段报告收尾落盘。
- 守卫：`structure_guard.rs` 要求 `richtext` 新手柄/拖拽模块只消费 `LaidDoc`/`Scene`/`query` 与
  模型事务；`dependency_guard.rs` 保持核心零 cpui/app。

## 8. 验收与风险

- 验收以 [方案 §5](../../plans/phase-20-editor-strengthening.md) A1~A8 为准；每批对应 A 条目记入
  `specs/phase-20/report.md`。
- 风险与对策见 [方案 §6](../../plans/phase-20-editor-strengthening.md)；实现中暴露的新边界按
  standards/06 回写本设计稿与全景看板 backlog。
