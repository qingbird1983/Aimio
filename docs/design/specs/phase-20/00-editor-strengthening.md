# Phase 20 设计稿 00：编辑器强化（输入手感 + 容器与定义编辑 + 块级重排）

- 状态：设计定稿（2026-12-24 grilling 三轮所有者「按推荐」确认）· M1 输入手感已验收通过（2026-12-24，安装版重建）；M2 嵌套容器与 Definition 已验收通过（2026-12-24，安装版重建）；M3 块手柄/块菜单/`Alt+↑/↓` 实施中；M4 拖拽排序待实施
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

> 2026-12-24 实现定稿（口径按实现收敛，下述为准）：自动配对收窄为 `(` `[` `"` `'`——`*` `_` `~`
> `=` `` ` `` 与定界符自动转换共用字符，空选区补闭合会直接冲突（键入 `**粗**` 被补多余字符），
> 这几类格式改用已有选区工具栏/快捷键；`--` 智能标点在行首/空白后保留，保护 `---` 分隔线输入。

### 3.1 规则集（纯逻辑归核心）

- 新增核心模块 `document/inline_rules.rs`（与 `rules.rs` 同级；公开入口 `apply_input_assist`，
  `RichEditor::type_text_assisted` 封装）：`Ok(Some(plan))` 命中规则、`Ok(None)` 走普通键入。
  - **定界符自动转换**：`**x**` / `__x__` → 加粗、`*x*` / `_x_` → 斜体、`~~x~~` → 删除线、
    `==x==` → 高亮、`` `x` `` → 行内代码。触发：刚键入闭合定界符末字符（双字符优先，单字符 `*`/`_`
    避开 `**`/`__`）；开/闭定界符匹配后中间内容非空、不含 U+FFFC/换行/同定界符字符且首尾非空白；
    开定界符外侧与闭定界符后（若存在）不能紧贴 ASCII 字母/数字（防 `a*b*c`/`2*3*4`；中文、空白、
    标点、行首尾允许）；开定界符不能被反斜杠转义或属更长连续字符（`***`）。结果：删除两段定界符
    并给中间文本加对应 marks（保留原有 marks），**一个事务**；光标落内容末尾。
  - **自动配对**：开字符表 `(`→`)`、`[`→`]`、`"`→`"`、`'`→`'`。空选区键入开字符时插入开+闭、
    光标居中（右侧为 ASCII 字母/数字/`_` 或已是该闭字符时不补）。有选区时键入配对字符 → 同叶内
    以开+选区+闭包裹（保留原选区文本与 marks，光标落闭后）；跨叶不处理。**不做** `*` `_` `~` `=`
    `` ` `` 配对；首版不做退格成对删除。
  - **智能标点**：仅 ASCII 序列 `--` → `—`（前一个 `-` 前为行首/空白/`-` 时不转，保护 `---`
    分隔线输入）、`...` → `…`（再前一个 `.` 时不转）。**不做**引号弯引号转换；链接 `[text](url)`
    不自动转换。
- **触发域排除**：代码块内**不做**定界符转换与智能标点，仅保留括号/引号配对；源码框（公式/Mermaid/
  HTML/Raw/frontmatter/Definition）走源文本事务，不经过本入口；表格单元格与普通文本叶同口径；
  全角、IME 组合提交、粘贴、多字符输入不触发（app 只对单个 ASCII 键入调用辅助）。
- **撤销语义**：规则计划 kind = `EditKind::Typing`，与键入同分组（不另占撤销步、不残留字面定界符；
  光标移动/失焦/选区变化仍按既有分组规则断开）；`pending_marks` 保持不清。块级输入规则的两段撤销
  口径不变。
- **接缝**：app `richtext/input.rs::insert_text` 非 IME 提交路径按 `Config.input_assist` 选择
  `editor.type_text_assisted(&text)` 或原 `type_text`；规则不读 app 状态，不引入每帧扫描（仅
  `RichEditor::type_text_assisted` 对 11 个触发字符先做门控，其余字符零开销）。

### 3.2 开关

- `Config.input_assist: bool`（默认 `true`；结构缺字段由 `#[serde(default)]` 补默认值，不升格式
  版本）；「设置 › 外观 › 文档」新增一行「输入辅助」开关（`settings-input-assist` 中英文案），
  持久化与测试口径同 `show_markup`。关闭后三条规则全部失效，键入行为退回现状。

### 3.3 M1 验证要点

- 核心：每条规则的命中/边界/不误触发/一步撤销单测（含 `a*b*c`、`* *`、代码块、源码框、全角、
  光标右侧单词字符、`---`）。
- app Harness：键入 `**粗**` 加粗一步撤销、`(` 补 `)` 居中、选区包裹、`--` 变 `—`、开关关闭后
  普通键入、粘贴不触发、IME 提交不触发；200KB 输入 perf 不劣化。

### 3.4 M1 实施记录（2026-12-24）

- 核心：`document/inline_rules.rs`（`apply_input_assist`：定界符转换/智能标点/自动配对；
  `find_delimiter` 用借用切片匹配，仅命中才克隆 work）；`document/history::RichEditor::type_text_assisted`
  （单 ASCII 触发字符门控 → 取有效 marks → 规则事务或普通 `type_text`）；`document/mod.rs` 导出。
- 配置/设置/文案：`Config.input_assist` 默认 `true`；`settings/mod.rs` 外观›文档加开关；
  `locales/{zh-CN,en-US}/settings.ftl` 加 `settings-input-assist` / `-desc`；`richtext/input.rs`
  按开关接 `type_text_assisted`。
- 测试：核心 `tests/phase20_input_assist.rs` 5 条（7 种定界符转换+往返+整组撤销、代码块/边界/
  空内容/中文边界、智能标点与 `---` 保留、自动配对/选区包裹/右侧字母/代码块配对、`type_text` 原语义）；
  app `richtext/tests_phase20_m1.rs` 2 条（编辑页转换/配对/标点/撤销/开关关闭、代码块与公式源码框
  排除）；设置 `settings::reading::tests::input_assist_switch_updates_config_and_persists`。
- 边界：`*` `_` `~` `=` `` ` `` 不做自动配对（见本节开头口径收敛）；代码块内引号也配对；源码框
  不经过输入辅助；粘贴/多字符/IME 提交不参与。
- 证据（2026-12-24）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked
  --offline -- -D warnings`、`cargo test --workspace --locked --offline`（91 target 全过，含新增 8 条：
  核心 5 + app 2 + 设置 1）、`scripts/check-size`、`scripts/check-secrets` 全通过；
  `cargo xtask selfcheck --perf` 通过（`wysiwyg_200k` steady p95 2.98ms / scroll 5.82ms / type 7.94ms，
  预算 16.7ms；`wysiwyg_code` type p95 12.94ms；1MB heavy 可开/可滚 PASS；宫格 p95 1.2ms）。
  所有者 2026-12-24 实机验收通过，并重建安装版 `dist\aimio-md-0.1.0-setup.exe`（0.1.0 未升）。

## 4. M2 设计：嵌套容器与 Definition（A2/A3）

### 4.1 嵌套容器内斜杠与块转换

- **核心作用域扩展**：`can_convert_target` / `can_insert_block` 支持「选区所在局部兄弟块序列 +
  所在容器」；`convert` 的转换/插入在容器 `children` 内完成，保持路径定位与 `DocPos` 迁移。
  不复制第二套算法：复用既有 `convert_one`/`merge_*` 局部序列操作。
- **作用域规则（实现定稿）**：
  - 顶层 `List` 控目标（`Paragraph` / 无序 / 有序 / 任务列表）保留 Phase-11 容器级转换
    （列表类型切换与解散列表）；顶层 `Blockquote` 控目标（`Paragraph` / `Blockquote`）保留容器级
    转换（退出引用 / callout 归一普通引用）。
  - 其余目标走**局部转换**：在最近公共父容器的局部兄弟块上转换（标题/引用内列表/列表内引用/
    代码块等），结果留在容器内，不脱出容器；脚注正文全部局部转换。
  - 容器内插入一律局部：段首/段尾直接在当前块前/后拼接（不产生空段落壳），中间拆分保留首段 +
    新块 + 尾段；嵌套表格单元格不支持转换/插入。
- **容器范围**：列表项内段落、引用正文段、callout 正文段、脚注正文段；不可表达的局部目标由核心
  可用性矩阵给出禁用，UI 不猜。
- **app 门控**：`slash_menu` 由「仅顶层 Paragraph/Heading」扩为「任意段落/标题文本叶」（顶层或
  嵌套容器内；仍排除表格单元格、代码块、源码框）；右键「转换为 / 插入」同源可用性；确认执行走
  同一命令层与事务，清理 `/query` 与目标一步撤销。
- **不纳入**：嵌套容器内的块级输入规则（`# ` 等）；拖拽/块手柄不作用于嵌套块。
- **行为变化（相对 Phase-11）**：列表/引用内 caret 转换到「标题 / 列表内引用 / 列表内代码块 /
  引用内列表」原为整个顶层容器转换，现改为只改当前局部块（Phase-20 M2「不脱出容器」；Phase-11
  的列表类型切换/解散与引用退出保持原行为）。

### 4.2 Definition 编辑入口

- **布局**：编辑态把 `BlockKind::Definition` 按原文位置投影为源码框（复用
  `source_box::layout_editable_source` / `append_source_card` 的 `Consecutive` 映射）；阅读/预览/
  翻译/缩略图保持高度 0（`typeset/cache.rs` 的全 Definition 跳过只在非编辑态生效）。
- **编辑**：放开 `query::caret` 对 Definition 文本叶的可编辑判定；输入经既有源文本事务
  `edit_source_block`（`aimio-editor::source_box` 源码上下文加入 Definition），空源拒绝、一步撤销；
  引用解析随重解析生效。
- **验证**：核心（编辑态布局有高/映射可编辑、阅读态 0 高、编辑与撤销往返、空源拒绝）；app
  Harness（Definition 源码框出现/编辑/撤销/阅读页隐藏）；导出重导入一致。

### 4.3 M2 实施记录（2026-12-24）

- 核心：新增 `document/convert/nested.rs`（`convert_scope` / `can_convert_local` /
  `can_insert_nested` / `set_block_kind_local` / `insert_block_nested`）；`convert/apply.rs`
  `set_block_kind_with` 接入嵌套分支、`insert_block` 接入嵌套插入；`convert/availability.rs`
  `can_convert_target` / `can_insert_block` 扩嵌套判定；`document/source.rs` 拒绝空 Definition
  源；`typeset/source_box.rs` 编辑态 Definition 源码框；`typeset/cache.rs` 编辑态不再跳过全
  Definition 块组；`query/caret.rs` 放开 Definition 可编辑；`aimio-editor/source_box.rs` 源码
  上下文加入 Definition。
- app：`richtext/slash_menu.rs` 门控改为 `is_text_block`（`query::caret::resolve_block` 判
  段落/标题，顶层与容器内均可）；右键「转换为/插入」与选区工具栏经核心判定自动支持容器内。
- 测试：核心 `tests/phase20_m2.rs` 3 条（嵌套转换矩阵：列表/引用/callout/脚注 + 控目标保留；
  嵌套插入矩阵：列表/引用/callout/脚注 + 嵌套表格拒绝；Definition 编辑态源码框/阅读隐藏/源码
  事务与空源拒绝）；app `richtext/tests_phase20_m2.rs` 2 条（列表项内 `/code` 插入代码块、
  引用内 `/table` 插入表格；Definition 源码框可见、编辑与一步撤销）；既有测试按新口径更新
  （`phase11_structure` 局部转换期望与嵌套插入成功、`m1c_menu_state` 列表内可插入、app
  `tests_m1c` 斜杠门控只排除代码块/表格）。
- 证据（2026-12-24）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（全过，含新增
  5 条与更新旧断言）、`scripts/check-size`、`scripts/check-secrets` 全通过；
  `cargo xtask selfcheck --perf` 通过（`wysiwyg_200k` steady p95 2.51ms / scroll 5.77ms /
  type 7.68ms；`wysiwyg_code` type p95 12.04ms；1MB heavy PASS；宫格 p95 1.4ms）。
  已知边界：编辑态窗口化滚动时离屏 Definition 的估算高度仍为 0（`typeset/cache_estimate.rs`），
  进入视口后按实测源码框高度替换，仅影响视口外滚动条占位。所有者 2026-12-24 实机验收通过，
  并重建安装版 `dist\aimio-md-0.1.0-setup.exe`（0.1.0 未升）。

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
