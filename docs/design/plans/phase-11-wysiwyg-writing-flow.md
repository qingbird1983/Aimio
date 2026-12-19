# 方案：Phase 11 所见即所得编辑器完善（写作闭环 + 交互体验）

- 状态：规划完成 · 待所有者确认后实施（2026-12-19 grilling 一轮按推荐确认）
- 日期：2026-12-19
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1 · [设计稿](../specs/phase-11/00-wysiwyg-writing-flow.md) ·
  [Phase-10 方案](phase-10-wysiwyg-editor.md) · [Phase-10 报告](../specs/phase-10/report.md) ·
  [ADR-0013](../adr/ADR-0013-rich-document-model-wysiwyg.md) · [research/24](../research/24-wysiwyg-editor-references.md)
- 何时读：接手 Phase-11 工作、确认本轮范围 / 不做边界 / 验收条目 / 里程碑之前

## 1. 目标

把 Phase-10 的所见即所得编辑页从「能编辑已有块」推进到「能从头写完整文档并放心日常使用」：
补齐 Phase-10 A5/A6 顺延缺口（结构编辑、块创建与转换、pending marks、编辑页查找/替换），并补上
高感知的轻量体验（块级输入规则、选区浮动工具栏、斜杠命令、链接与行内公式就地编辑、表格基础修复、
Markdown/TSV 剪贴板、代码块 / callout / frontmatter 手感）。

- 给谁用：希望直接在排版后的正文、列表、表格里写作的写作者；先翻译阅读、再切编辑改原文的译者。
- 解决什么问题：当前编辑页无法从零新建列表 / 标题 / 引用 / 代码 / 表格块；列表回车不能续项、Tab 无缩进；
  键入会丢样式、空选区格式命令无入口；没有查找替换；复制丢 marks 与块结构、粘贴不懂 Markdown；
  宽表在正文列被裁切；行内公式、链接只能靠右键/非空选区面板改。写作者会被迫不断切回源码布局。

## 2. 范围

### 做

- **结构编辑（A5）**：列表（无序/有序/任务）续行、中间拆分、空项退出、Tab/Shift+Tab 缩进与反缩进、
  项首退格（反缩进 / 并入前项 / 退出列表）；引用与 callout 段尾续段、空段退出、段首退格退出；
  代码块 Enter 自动缩进、单行/多行 Tab 与 Shift+Tab；分隔线经跨块退格/选区删除；
  `Shift+Enter` 硬换行（段落/引用/列表项首段 + 表格单元格，统一为 `Break` 对象）。
- **块创建与转换**：块类型转换（段落 / 标题 H1~H6 / 无序列表 / 有序列表 / 任务列表 / 引用 / 代码块；
  顶层块作用域，多块一次事务一步撤销）；插入块（表格 / 代码块 / 公式块 / 提示块 / 分隔线 / 图片；
  经斜杠菜单与右键菜单）；块级 Markdown 输入规则（`# `、`- ` / `* ` / `+ `、`1. ` / `1) `、`> `、
  `- [ ] ` / `- [x] `、围栏代码、`---` 分隔线，含中文全角映射；两段式撤销）。
- **pending marks 与格式**：空选区格式命令设 pending marks（连续键入 / 删除 / IME 生效；显式移动、
  选区变化、Esc、失焦、撤销重做、块转换清除）；正常键入继承光标处文本样式 marks（修复当前变 plain 的缺陷）；
  跨叶格式命令（按叶应用，跳过代码块与行内对象）并给失败可见提示。
- **编辑页查找/替换（A6）**：复用源码查找条 UI 与匹配口径（ASCII 大小写不敏感子串、计数、Enter / Shift+Enter、
  上一个/下一个、替换当前/全部、全部替换一步撤销、命中高亮）；作用于模型可见文本（不匹配标记、跳过
  行内对象占位、不跨叶/块/单元格；源码框不参与）；命中上限 10,000。
- **交互入口**：右键菜单补全（转换为 / 插入 / 编辑链接 / 粘贴为纯文本 / 提示块 / 代码语言与复制）；
  选区浮动工具栏（加粗/斜体/删除线/高亮/行内代码/链接/转换下拉；激活态；点击不夺焦点）；
  斜杠 `/` 命令菜单（顶层文本块触发；中文/英文/拼音过滤；键盘操作；清理 `/query` 与转换/插入合并一步事务）。
- **链接与行内对象**：链接面板升级（空选区新建文字+URL、已有链接回显修改/移除、title、引用链接转内联；
  跨块/对象失败 toast）；行内公式就地编辑浮层（点击胶囊或对象选区按 Enter，TeX 输入 + 实时预览，
  Esc 取消；右键面板保留）；行内图片与引用图胶囊统一编辑入口（alt/url/title，或引用标识/label/alt）。
- **表格基础修复**：>5 列宽表编辑页横向滚动（每表独立偏移、底部滚动条 + 横向滚动输入、几何/命中/光标/
  选区同步）；表格内方向键同列上下移动（Shift 扩选跨格，首尾越出到相邻块）；单元格 `Shift+Enter` 硬换行
  （`<br>` ↔ 模型 `Break`，探针不通过则登记为已知边界，不阻塞其余验收）。
- **剪贴板**：复制输出规范 Markdown（行内 marks、块前缀/围栏、整表 GFM、单元格选区 TSV）；粘贴纯文本
  Markdown/TSV 识别为块（保守触发 + 无法解析回退普通粘贴 + 右键「粘贴为纯文本」）；源码框右键粘贴修复。
- **复杂块手感**：代码块标题栏语言 pill 点击改语言、复制按钮；callout 类型/标题可编辑（5 类型 + 清除）；
  frontmatter 展开为可编辑源框（折叠摘要 ↔ 展开源码框，走现有源字符串事务；非法 YAML 不丢内容）。
- **测试与文档**：`aimio-richtext` 纯函数规则/往返单测 + fuzz 扩展；Harness 行为矩阵 + 布局数值断言；
  亮暗 shot 自查；200KB / 代码块 / 1MB 性能回归；设计稿回填、architecture/02、crate README、CHANGELOG、
  roadmap、阶段报告 `specs/phase-11/report.md`。

### 不做（明确排除）

- 不推翻 [ADR-0013](../adr/ADR-0013-rich-document-model-wysiwyg.md)：继续富文档模型 + 未编辑顶层块原字节保留 +
  锁/阅读编辑两态 + 翻译互斥；不改 `BlockKind` / `RichText` / `Marks` 形状，不新增外部依赖，不改 cpui 快照。
- 顺延 backlog（2026-12-19 所有者确认本轮不纳入）：
  - 行内定界符自动转换（`**粗**` 等）、自动配对、智能标点；
  - 块拖拽排序、多选块、块手柄、属性面板；
  - 表格合并单元格 / 底色 / 列宽拖拽写回（GFM 无法表达，需先立 ADR）与表格区域粘贴铺开；
  - 系统富 HTML 剪贴板双向（cpui 只暴露纯文本剪贴板）；
  - HTML 块样式预览、编辑页远程图片加载 / GIF 播放、图片宽度拖拽缩放 / 独立题注、脚注定义 / Definition /
    Raw 可视化编辑、嵌套容器内斜杠或块转换；
  - 1MB 打开/输入性能优化（单独立项，本轮只守 200KB 不回归）；预览与编辑统一排版渲染层；
  - 选区翻译进入所见即所得编辑页（翻译互斥口径不变）；多光标、代码折叠、斜杠以外的命令面板。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 先扩模型规则、后接 UI | `aimio-richtext` 新增 `flow`（结构编辑）/ `convert`（转换与插入）/ `rules`（输入规则检测）/ `search`（查找替换）/ `clipboard`（复制切片）模块，扩展 `paste` / `source` / `edit` / `mutation` / `history`；全部走 `EditPlan` + `RichEditor` façade，W0 纯逻辑先行 | 结构编辑、替换、粘贴解析是高风险逻辑；先在模型层用单测 + fuzz 锁住不变量与字节保真，UI 只做路由与展示；不改模型形状，不推翻 ADR-0013 |
| 输入规则两段撤销、斜杠一步事务 | 块级输入规则 = 先输入前缀（Typing 合并步，UI 层）→ 再结构转换（Structure 独立步，模型层）；斜杠确认把清理 `/query` 与转换/插入合并为一个事务 | 第一次 Undo 只退转换、第二次退前缀（对齐 plinth/quiet-md 经验）；斜杠查询文本不是用户要保留的字面内容，不应多占撤销步 |
| pending marks 是会话态，键入继承进模型规则 | `RichEditor.pending_marks: Option<Marks>`（只含 5 个文本样式位）；`insert_text_in_work` 接受文本样式 marks；清除时机集中在 `set_selection` / undo / redo / reload / 强事务 / 失焦；link 与 inline 不自动继承 | pending 不进撤销快照（撤销恢复精确文档 + 选区，不恢复临时格式态）；一次修掉「粗体里打字变 plain」这个现状缺陷 |
| 查找条复用 UI，匹配算法单一真源 | 把 `editor/find_replace.rs::matches` 抽到 `aimio_richtext::search`；源码与编辑页共用查找条外壳与匹配算法，各持独立 `FindState`；模型 `replace_all` 产出单个 `EditPlan`（`EditKind::ReplaceAll`） | 两套查找必须同口径，算法单一真源避免漂移；全部替换走模型事务保证多块一次补丁、一步撤销 |
| 入口统一命令层，浮层先核对官方机制 | 右键菜单 / 浮动工具栏 / 斜杠菜单 / 快捷键都调用同一组命令（`apply_format` / `run_link` / `run_block_target` / `run_insert`）；浮动条与斜杠实现前核对 cpui `popover` / `floating_panel` / `menu_system` 能力，W3 前做表格 `<br>` 探针 | 对齐参考实现「菜单项与键盘同一动作分发避免漂移」；遵守 AGENTS「官方优先」；探针前置拦截不成立项，不静默降级 |
| 剪贴板在纯文本层闭环 | 复制用 `inline_markdown` 切片 + `serialize_block`（整块/整表）拼 Markdown；粘贴用现有 `import` 解析片段并保守触发，失败回退纯文本粘贴 | cpui 只提供 `clipboard_text` / `copy_text`；在现有能力内做完整 Markdown 往返，不为平台层破坏「不改 cpui」红线 |

> 详细取舍过程见看板决策日志 §4（此处只留结论）。

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| W0 模型规则与事务 | `aimio-richtext`：`flow.rs`（Enter/Tab/Backspace/硬换行结构规则）、`convert.rs`（块转换/插入块/带清理的目标应用）、`rules.rs`（块级输入规则检测 + 全角映射）、`search.rs`（find / replace / replace_all）、`clipboard.rs`（选区 Markdown 切片）；`paste.rs` 增 Markdown/TSV 粘贴解析；`source.rs` 增 callout 头/图片 title/引用图；`edit.rs` 增跨叶格式、完整链接命令、带 marks 插入；`history.rs` 增 `pending_marks`、`revision` 与新 façade 方法；`import/inline` 补表格 `<br>` ↔ Break 往返 | `cargo test -p aimio-richtext --locked`：结构矩阵、转换矩阵、输入规则（全角/两段撤销语义）、pending/继承、查找/替换/一步撤销/上限、Markdown/TSV 粘贴保真与邻块字节不变、callout、`<br>` 往返；`tests/fuzz.rs` 扩展随机结构/替换操作并保持不变量与往返一致 | [roadmap §1](../roadmap/00-roadmap.md) |
| W1 结构编辑、块创建与格式接线 | `aimio-app/src/richtext/`：`input.rs` 路由接入 Enter/Tab/Shift+Tab/Backspace/Shift+Enter 新规则；块转换命令与快捷键（`mod-alt-0..6` 先核对键位/AltGr）、右键菜单补全（转换为 / 插入 / 粘贴为纯文本 / 链接编辑）；输入规则执行（含全角、两段撤销）；pending marks 与跨叶格式、失败 toast；链接面板升级（空选区新建/回显/修改/移除/title）；`shell/shortcuts.rs` 快捷键门控 | Harness `richtext::tests_phase11`：列表/引用/代码块/硬换行/转换/输入规则/pending/跨叶格式/链接面板；源码布局零回归；布局数值断言；`cargo fmt/clippy/test` | 同上 |
| W2 编辑页查找/替换 | `richtext/find.rs`（独立 `FindEdit` 状态 + 重算缓存）；`editor/find_replace.rs` 抽共享查找条外壳与 `aimio_richtext::search` 匹配；编辑页底部查找条与快捷键门控（`editor_visible` 或编辑页）；命中高亮绘制（全部淡色/当前实色）、跳转滚动到命中（不改选区）；上限提示 | Harness：查找/替换当前/全部替换一步撤销/命中高亮几何/跳转/上限/代码块与表格单元格匹配/行内对象跳过；既有源码查找测试全过（行为零回归） | 同上 |
| W3 浮动工具栏、斜杠菜单与表格修复 | `richtext/toolbar.rs`（选区浮动条：格式/链接/转换下拉，定位与翻转、点击不夺焦点、激活态）；`richtext/slash.rs`（`/` 菜单：触发/过滤/键盘/确认、按上下文过滤、清理+目标一步事务）；表格：`table_layout.rs`/`boxes.rs`/`paint_table.rs`/`geometry.rs` 宽表横滚（每表偏移、滚动条、输入、裁剪、命中/光标/选区同步）、`navigate.rs`/`input.rs` 方向键同列、单元格 `Shift+Enter`（`<br>` 探针后） | Harness：工具栏显示/点击/键盘/激活态/位置翻转；斜杠触发/过滤/键盘/确认一步撤销；宽表横滚几何/命中/滚动条；表格方向键同列/跨格选区/越界；单元格硬换行；亮暗 shot | 同上 |
| W4 剪贴板与复杂块补齐 | `geometry.rs` 复制改走 `aimio_richtext::clipboard`（marks/块前缀/整表 GFM/单元格 TSV）；`input.rs`/`menu.rs` 粘贴解析（触发判定/回退/粘贴为纯文本/源码框右键粘贴）；行内公式就地浮层（复用/扩展 `math_edit`：点击胶囊、对象选区 Enter、TeX 输入 + 实时预览、Esc）；行内图片/引用图统一面板（title/引用字段）；代码块标题栏语言 pill 点击 + 复制按钮；callout 头编辑面板；frontmatter 折叠摘要 ↔ 展开源框编辑 | Harness：复制序列化矩阵（marks/标题/列表/引用/表格/源码块/对象）；粘贴 Markdown/TSV/回退/一步撤销/保真；公式浮层与图片面板；代码块语言/复制；callout 类型/标题/清除；frontmatter 展开编辑与往返 | 同上 |
| W5 收尾与验收 | 全量门禁与 perf 复测（`wysiwyg_200k`/`wysiwyg_code`/`wysiwyg_1m`）；亮暗全页 shot 自查；无障碍复核；文档回填（设计稿 §实施记录、architecture/02、crate README、CHANGELOG、roadmap、`specs/phase-11/report.md`）；所有者实机验收后按惯例构建安装版（沿用 0.1.0 不升版） | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`cargo xtask selfcheck --perf --shots`、`bash scripts/check-size`、`bash scripts/check-secrets`；A1~A10 逐条 + 所有者实机验收 | 同上 |

## 5. 验收方式

> 逐条可执行；验收结果如实记录（passed / failed / skipped / not run，不混用）。

- [ ] A1 **结构编辑**：无序/有序/任务列表项内回车续项（中间拆分保留后半文本、任务新项未完成）；空项回车退出
      列表（嵌套层级先反缩进）；Tab 缩进到前一项子列表、Shift+Tab 反缩进/顶层退出为段落；项首退格依次走
      反缩进→并入前项→退出列表；引用/callout 段尾续段、末空段回车退出、首段段首退格退出；代码块 Enter
      继承当前行缩进、Tab/Shift+Tab 单行与多行缩进；`Shift+Enter` 在段落/表格单元格产生硬换行并可往返导出；
      保存后重开语义一致、未编辑块字节不变。
- [ ] A2 **块创建与转换**：顶层段落可转换为标题 H1~H6 / 无序 / 有序 / 任务 / 引用 / 代码块并再转回；
      多块选区转换一次撤销；列表容器可切换无序/有序/任务并可解散为段落；右键菜单 / 快捷键 / 斜杠菜单均可
      触达；输入 `# `、`- `、`1. `、`> `、`- [ ] `、围栏语言行、`---` 与全角对应标记触发块转换，第一次
      撤销只退转换、第二次撤销退前缀输入；代码块 / 行内代码 / 链接 / 表格 / 源码框内不误触发。
- [ ] A3 **pending marks 与格式**：空选区按 Ctrl+B / Ctrl+I / 删除线 / 高亮 / 行内代码后键入文本带对应样式
      （IME 提交同样生效），连续键入与退格保持；点击/方向键/Esc/失焦/撤销后清除；在已有粗体 run 内键入
      保持粗体；跨块选区加粗/取消一步撤销；跨块或跨对象失败有 toast 提示。
- [ ] A4 **查找/替换**：编辑页 Ctrl+F / Ctrl+H 可用；匹配模型可见文本（不匹配 `**`/`#` 等标记，跳过行内
      对象，不跨叶/块/单元格，源码框不参与）；全部命中淡色 + 当前命中实色高亮；计数、Enter/Shift+Enter、
      上一个/下一个、Esc 关闭；替换当前（独立步）、全部替换（一步撤销）与中文替换正确；源码/分栏布局查找
      行为不变；命中超过 10,000 有上限标记。
- [ ] A5 **浮动工具栏与斜杠菜单**：非空选区稳定后显示浮动条（格式六项 + 转换下拉），激活态与选区/光标样式
      一致，点击不丢编辑器焦点，无选区/失焦隐藏，靠近窗口边缘翻转不溢出；顶层段落输入 `/` 弹出斜杠菜单，
      支持中/英/拼音过滤、上下键/Enter/Esc/点击确认，选择后清理 `/query` 并完成转换或插入且一步撤销；
      表格/代码块/源码框/列表内不触发斜杠；右键菜单含转换为/插入/粘贴为纯文本。
- [ ] A6 **链接与行内对象**：非空选区 Ctrl+K 预填文字并显示/编辑 URL 与标题；空选区 Ctrl+K 可输入文字+URL
      新建链接；光标在链接内可回显、修改、移除链接；引用链接可转内联；跨块/对象拒绝并 toast。点击行内
      公式胶囊或选中对象按 Enter 打开就地浮层，TeX 输入实时预览、Enter 应用一步撤销、Esc 取消；右键面板
      保留；行内图片（alt/url/title）与引用图（标识/label/alt）胶囊有统一编辑入口。
- [ ] A7 **表格**：>5 列宽表在编辑页可横向滚动（底部滚动条拖动 + 横向滚动输入），滚动后绘制、命中、光标、
      选区一致且不溢出正文列；表格内方向键同列上下移动（Shift 跨格扩选，首尾越出到相邻可编辑位置）；
      单元格 `Shift+Enter` 硬换行往返正确（若探针判定不可行则如实登记边界）；既有 Tab/Enter/行列增删/对齐/
      单元格编辑零回归。
- [ ] A8 **剪贴板与粘贴**：复制选区输出规范 Markdown（marks、标题/列表/引用前缀、代码围栏、整表 GFM、
      单元格选区 TSV、行内对象源码）；粘贴含标题/列表/引用/代码/表格的 Markdown 或 TSV 网格时成为对应块
      并一步撤销，未触达块字节不变；普通文本粘贴行为不变；右键「粘贴为纯文本」保持字面；源码框右键粘贴
      可用。
- [ ] A9 **复杂块手感**：代码块标题栏点击语言 pill 可改语言、复制按钮复制代码并可辨已复制；callout 头
      可改类型（5 种）/标题/清除为普通引用，一步撤销；frontmatter 摘要行可展开为可编辑源框并折叠回去，
      编辑/撤销往返正常，非法 YAML 不丢内容；亮暗主题与空/载/错/禁用态正常。
- [ ] A10 **门禁与性能**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D
      warnings`、`cargo test --workspace --locked`、`cargo xtask selfcheck --perf --shots`、
      `bash scripts/check-size`、`bash scripts/check-secrets` 全通过；200KB 编辑页稳态/滚动/输入 p95 ≤ 16.7ms
      不回归（对照 Phase-10 基线 1.41 / 2.55 / 9.23ms），`wysiwyg_code` 不回归，`wysiwyg_1m` 沿用 heavy 口径；
      视觉 shot 自查与无障碍复核；所有者实机验收通过。

## 6. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| 块转换 / 列表缩进 / 引用退出的语义与 Markdown 导出往返（空项、嵌套、列表拆分、空段占位） | 风险（最高） | W0 先以纯函数行为表 + 矩阵单测 + 往返语料 + fuzz 锁定；导出后重导入语义一致再进 W1；不支持的组合明确 `Unsupported` + UI 提示，不静默失败 |
| 输入规则误触发 / IME 冲突（全角、中文输入、代码/公式/行内代码上下文） | 风险 | 仅检测顶层段落前导标记 + 光标位置；排除代码块/源码框/表格/列表/引用/链接/行内代码/对象；IME 提交路径同样检测；两段撤销保底；Harness 覆盖全角与误触发语料 |
| pending marks 与删除/粘贴/跨块选区/IME 交互 | 风险 | 清除时机集中在 `set_selection` / undo / redo / reload / 强事务 / 失焦；不继承 link/inline；Harness 覆盖 IME 组合、连续输入/删除、点击/方向键/Esc/撤销 |
| 全部替换 / 替换当前的命中重定位与 1 万上限 | 风险 | 模型 `replace_all` 单 `EditPlan`（逆序替换、`EditKind::ReplaceAll`）；UI 在文档修订号变化后重算并定位到替换文本之后；上限 10,000 + 截断标记；单测 + fuzz 验证往返与撤销 |
| 浮动工具栏 / 斜杠 / 公式浮层的定位、裁剪与焦点（点击不夺焦点、键盘路由与 IME） | 风险 | W3/W4 前核对 cpui `popover` / `floating_panel` / `overlay_for` / `menu_system` 与裁剪能力，优先官方机制；点击后 `refocus`；键盘拦截先于普通输入分支；Harness 覆盖点击后继续输入、Esc、边缘翻转；机制不成立先报所有者，不静默降级 |
| 表格 `<br>` 硬换行在导出往返与预览/编辑页的实际表现 | 待定（W3 探针） | 先做小探针（`table_cell` 对 `Break` 输出 `<br>`、导入 `<br>` 还原 `Break`、预览与编辑页换行/行高）；可行则实现，不可行则 `Shift+Enter` 单元格项降级为已知边界并在报告登记，不阻塞 A7 其余验收 |
| 宽表横滚的几何/命中/光标/选区/自动滚动与裁剪 | 风险 | 每表独立 `table_hscroll` 状态 + 表格视口矩形；几何单元测试锁住换算式；横向滚动只在表格视口内消费；正文列宽变化 clamp/重置 |
| 交互面扩大导致 200KB 性能回退 | 风险 | 查找只在 query 或文档修订号变化时重算；命中高亮只对可见块绘制；输入规则只查当前块文本；每批跑 `--perf` 对照 Phase-10 基线 |
| 复制改为 Markdown 使外部纯文本目标看到标记 | 风险（有意行为） | Q7-B 已确认；`粘贴为纯文本` 与粘贴回退通道可用；CHANGELOG 说明；单测覆盖行内 marks / 块前缀 / 表格 |
| 真实窗口交互（IME 候选窗、浮层定位、横向滚动手感、颜色对比）无法离屏完全验证 | 风险 | 每批 Harness 行为 + 布局数值断言；最终所有者实机验收；坏消息如实写入阶段报告 |
| 块转换快捷键 `mod-alt-0..6` 的 cpui 键位写法与 AltGr 冲突 | 待定（W1 核对） | W1 开工先核对 `shell/shortcuts.rs` 解析与 cpui 键位支持；不支持或冲突则菜单入口保留、默认键位改不冲突方案或留空并记入设计稿 §实施记录 |
