# 方案：Phase 25 动作注册表统一与快捷动作收口（Q-205-A）

- 状态：所有者验收通过（Q-205-A/B 与 Q-206 均于 2026-12-27 验收；方案经两轮 grilling 所有者确认）
- 日期：2026-12-27
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3.1/§4 · [动作标准](../ui/action-standards.md) · [组件标准](../ui/component-standards.md) · [standards/11 后端优先](../standards/11-backend-first.md) · [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) · [Phase-18 设计 02](../specs/phase-18/02-core-cli-and-agent-groundwork.md)
- 何时读：接手 Q-205-A（动作注册表统一）、Q-205-B（CLI `edit`/`export`/`batch`）或 Q-206（T2 域命令与 GUI-bridge）的实现、验收，或查真源与口径时

## 1. 目标

本轮结束时，应用内所有主要用户动作有唯一真源 `aimio-actions::ACTIONS`（id / 标签 / 分组 / 默认键位 / CLI 分类 / 上下文门控），菜单、快捷键页、键位查询与 CLI 自描述共享同一 id 与标签；导出与块操作补进可录制快捷键项；每条动作登记 CLI 分类（T1 目标命令或 T3 GUI-only 带理由），为下一轮 Q-205-B 备好真源。

- 给谁用：Aimio 使用者（快捷键可录制、名称一致）、协作者与 Agent（动作 id / CLI 入口可机读）。
- 解决什么问题：现在动作 id 有两套（配置下划线 / cpui 连字符）、菜单标签与键位查询各自硬编码字符串，导出译文/导出到/删除块/复制 Markdown 没有可录制项，`aimio-core` 也没有动作级自描述；新增动作容易只做界面入口、漏登记。

## 2. 范围

### 做

- **新 crate `aimio-actions`**（零依赖、零 UI、零 IO）：静态数据表 `ACTIONS: &[ActionSpec]`（`id` 小写连字符、`label` i18n key、`group`、`default` 默认键位、`cli` 分类、`gate` 上下文门控）+ 查询函数（按 id / 按分组 / CLI 分类）。
- **app 侧同源**：`shell/shortcuts_defs.rs` 的 `DEFS` 改为从 `ACTIONS` 派生；保留 `cpui::actions!` 生成的 `Action` 枚举作 keymap 类型句柄，用测试锁定枚举变体 `name()` 与注册表 id 一一对应；`Config.shortcuts` 旧下划线键（如 `save_as`）读取时归一为连字符、写回只写新键、升级不丢录制。
- **补齐可录制动作**：导出译文、导出到…、删除块、复制 Markdown 进 `DEFS`（快捷键页 Document 组，默认空、可录制）；补上各自执行入口。
- **菜单 / 提示 / 快捷键页同源收口**：更多菜单、块菜单、顶栏/侧栏/宫格菜单中对应注册表动作的静态标签与键位查询统一从注册表取 label key 与默认键位，清理硬编码动作 id 字符串；状态动态标签（如编辑/预览锁）保留单独文案并注明例外。
- **CLI 分类登记**：`aimio-actions` 每条动作填写 `cli`：T1 目标命令（`edit` / `export`，本轮不实现命令）或 T3 `GuiOnly(reason)`；T3 GUI-only 清单（窗口控制/焦点/可见面板状态/设置界面打开等）写入注册表并在 `action-standards.md` §5 矩阵与登记表同步。
- **守卫测试**：注册表 id 唯一且小写连字符；`Action` 枚举与注册表一致；部分静态菜单/快捷键查询 id 都在注册表内；clippy / 全量测试 / check-size / check-secrets 通过。
- **文档同步**：`action-standards.md`（§1/§2/§5/§7）、`crates/aimio-actions/README.md`（若建 crate）、`crates/aimio-cli/README.md`（不改命令则不涉及）、roadmap、CHANGELOG、CONTEXT。

### 不做（明确排除）

- 不实现 `edit` / `export` / `batch` CLI 命令（Q-205-B 下一轮按本轮注册表 `cli` 字段落地）。
- 不做 `query` 命令（`scene --query` 已覆盖）。
- 不做 T3 GUI-bridge / IPC 命令（Q-206）。
- 文件右键菜单动作（`MenuAction`：重命名/复制/移动到/删除/复制路径/在侧栏中显示/刷新/新建文件夹等）不纳入本轮注册表，保持现状；后续有快捷键或 CLI 需求时再加。
- 不改变现有动作的默认键位与行为（本轮新增四项默认全空）；不改 `Config.shortcuts` 存储结构（仍为 `BTreeMap<String, String>`）。
- 不顺手做长函数清理、测试并行恢复等其他 backlog 项。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 真源放独立零依赖 crate `aimio-actions` | 纯静态表 + 查询函数，被 `aimio-app` 与 `aimio-cli` 同时依赖；表无业务逻辑与 UI 依赖 | CLI 不能依赖 app，而同源要求在两边共享；符合 ADR-0016 与后端优先，不增加业务复杂度 |
| 唯一 id 用下划线还是连字符 | 统一小写连字符（`save-as` / `block-move-up`），与 `Action::name()` 一致；读取旧 `Config.shortcuts` 时把下划线键归一为连字符，写回只用新键 | 动作标准要求「小写连字符、跨入口不改名」；兼容读取保住 v0.1.0 已发布用户的录制 |
| `Action` 枚举保留 | `cpui::actions!` 继续生成枚举作 keymap 类型句柄；`DEFS` 由注册表按 `action_for(id)` 派生；测试锁定变体 `name()` 与注册表 id 一一对应 | cpui keymap 必须绑定具体 Action 类型；枚举无法由静态表动态生成，用测试保证不漏不多 |
| 补入动作默认键位全空 | 导出译文 / 导出到… / 删除块 / 复制 Markdown 默认留空，由用户在快捷键页录制；覆盖矩阵写明理由（导出涉及文件对话框；删除块避免误触） | 符合动作标准「可空 = 未绑定，但须写明理由」；不凭感觉占键位、不给危险动作绑默认键 |
| `cli` 字段现在填分类 | 每条动作填 T1 目标命令（`edit` / `export`）或 T3 `GuiOnly(reason)`；`action-standards.md` §5 矩阵同步；下一轮 Q-205-B 按表实现并加守卫 | 注册表是本轮真源，空字段下轮还得回头改表；Q-206 守卫可机械检查「每条动作有 CLI 或 GUI-only 理由」 |
| 菜单静态标签同源 | 对应注册表动作的菜单项显示注册表 `label` key；键位查询走同一函数（`shortcuts::hint` / `shortcut_text`）；状态动态标签保留单独文案并登记例外 | 消除菜单/快捷键页名称与键位漂移；不强行改动有状态语义的标签 |

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Q-205-A | `aimio-actions` 注册表与 `aimio-app` 同源收口（含旧配置兼容、补齐四个可录制动作、菜单/快捷键同源、T3 GUI-only 登记表与文档同步） | `govern.py verify` + `cargo fmt --all -- --check` + `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` + `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1` + `bash scripts/check-size` + `bash scripts/check-secrets`；实机快捷键页与菜单目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-205-B（下一轮） | `aimio-core` 的 `edit` / `export` / `batch` CLI 命令按注册表 `cli` 字段落地，运行时读写边界与 schema 同步 | `cargo test -p aimio-cli` + 新增命令行为/错误码/原子写测试 + 全门禁 | [roadmap §3.1](../roadmap/00-roadmap.md) |

## 5. 验收方式

> 逐条可执行；验收结果如实记录（passed / failed / skipped / not run，不混用）。

- [ ] A1 注册表自检：`cargo test -p aimio-actions` — 所有 id 唯一且匹配小写连字符；`group` 取值合法；`cli` 分类非空（T1 目标或 T3 带理由）。
- [ ] A2 枚举与表一致：`aimio-app` 测试断言 `Action::all()` 的每个 `name()` 都在 `ACTIONS`，每个可录制动作在 `Action` 有对应变体；无漏无多。
- [ ] A3 旧配置兼容：构造 `Config.shortcuts` 含下划线旧键（如 `save_as = "mod-shift-x"`）→ 解析后 `save-as` 生效该键位；保存后配置写回连字符键，其他项不丢。
- [ ] A4 补齐可录制动作：快捷键页 Document 组可见「导出译文」「导出到…」「删除块」「复制 Markdown」，默认显示未绑定，可录制与清除并触发对应动作；既有录制/冲突/恢复默认测试仍过。
- [ ] A5 同源守卫：新增测试扫描菜单与快捷键页的键位查询/标签引用，硬编码动作 id 必须能在注册表找到或属于登记例外（白名单带原因）。
- [ ] A6 文档同步：`action-standards.md` §5 覆盖矩阵每条动作有快捷键现状与 CLI 分类；T3 GUI-only 登记表在案；roadmap §1/§3.1/§4、CHANGELOG、CONTEXT 同步；`govern.py verify` 通过（残留 0 / 占位符 0 / 断链 0）。
- [ ] A7 门禁与目测：fmt / clippy / 全量测试（串行）/ check-size / check-secrets 全绿；实机打开快捷键页与更多菜单/块菜单，确认新项可录制、菜单标签与快捷键提示一致；按 [standards/10](../standards/10-ui-delivery.md) 交所有者目测。
- [ ] A8 回归保护：现有 29 个动作的默认键位、菜单标签文本、行为与改动前一致（快捷键测试与布局/设置页相关测试通过）。

## 6. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| 旧配置下划线键归一遗漏导致 v0.1.0 用户录制丢失 | 风险 | 归一函数单测 + A3 正例测试；写回只写新键且保留未知键（若有） |
| 菜单标签改引注册表 label key 与现有 FTL key 不一致引起文案错位 | 风险 | 逐项对照现有 FTL key；A8 回归测试与目测；发现缺 key 直接复用现有 key，不新增同义文案 |
| 状态动态标签（编辑/预览锁、页宽分段等）不适合同源 | 风险 | 仅收口静态名称菜单项；动态标签保留独立文案并在方案/守卫例外中注明 |
| 下一轮 Q-205-B 落地时 `cli` 字段目标名变化 | 待定 | 注册表单一真源，改名只改表一处并同步守卫；变化记决策日志 |
| 拆分两轮导致中间态 `cli` 字段指向未实现命令 | 风险 | 字段语义为「目标入口/分类」而非「已实现」；A6 文档写明 T1 命令下一轮落地 |

## 7. Q-205-B 追加方案：CLI 主功能命令化（`edit` / `export` / `batch`）

- 状态：所有者验收通过（2026-12-27；按 Phase-25 §4 Q-205-B 拆分与 [动作标准](../ui/action-standards.md) §3/§5 落地；本方案并入 phase-25 文档，不另立方案文件）。

### 7.1 目标与范围

在 `aimio-core` 落地三个 T1 主功能命令，复用 `aimio-markdown` 公开文档事务与导出入口，CLI 只做参数解析、序列化与错误映射：

- `edit --input <md|-> --ops <json|-> [--in-place]`：按顺序应用 JSON ops；输出新文档（JSON `data.markdown`，`--format text` 输出纯 Markdown）；`--in-place` 原子写回输入文件（stdin/`--output` 互斥，保留原文件末尾换行写法）；写盘仅显式 `--in-place` 或全局 `--output`。
- `export --input <md|-> --to <markdown|text|html>`：规范化 Markdown / 可读纯文本 / 语义化 HTML 片段；后端新增 `aimio-markdown::document::{export_plain_text, export_html}`（`document/export_text.rs`，纯逻辑归后端）；默认 stdout，`--output` 原子写派生文件且禁止指向原输入文件。
- `batch --input <jsonl|->`：每行 `{"id","command","args"}`，每行响应一个 envelope（`id` 插在最前）；`command` 除 `batch` 外任意已注册命令；`args` 布尔 `true` 转 flag、`false`/`null` 省略、对象/数组序列化为 JSON 字符串；坏行/失败命令逐行隔离；默认/唯一输出 JSONL。
- 自描述与文档：`COMMAND_DOCS`（15 命令）、schema input/output、`capabilities.features`（`edit-ops` / `export-markdown-text-html` / `batch-jsonl`）、`security.writes`、`HELP_TEXT`、`crates/aimio-cli/README.md` 同步。
- 不做：diff 输出（输出新文档）；译文派生文件（归 Q-206 `translate`）；HTML 主题样式（只输出语义化片段）；Q-206 的 `workspace`/`translate`/`settings` 与 GUI-bridge；`edit` 撤销历史/事务列表。

### 7.2 `edit` ops 协议

- `position = {block, offset, children?, cell?}`（`block` 顶层块 id；`children` 嵌套子块下标链；`cell` 表格单元格下标；`offset` 文本字节偏移）；`selection = {anchor, caret}`；块级 op 直接取 `block` id。
- 支持 ops：`replace_all`（query/replacement）、`toggle_format`（mark/selection：`bold|italic|delete|highlight|code`，接受 `strikethrough`/`inline-code` 别名）、`set_link`、`apply_link`、`insert_text`、`delete_selection`、`paste`、`set_block_kind`（target + `ordered_start`/`task_checked`/`code_lang`）、`move_block`（direction up/down）、`delete_block`、`block_markdown`（只读，`results[].outputs.markdown`）、`edit_source_block`、`set_code_language`、`set_callout_head`、`table_edit`（insert/delete row/col、set-align）。
- 失败原子性：每条 op 独立规划并顺序应用，任何一条失败立即返回 `INVALID_INPUT`（位置/选区/文本）或 `UNSUPPORTED`（后端不支持该状态）并带 `details{op_index,op,applied_before,reason}`，不写盘；`ops` 从 stdin（`--ops -`）读取时 `--input` 不能同为 `-`。

### 7.3 验收

- [x] B1 `edit` 正常：`replace_all` / `toggle_format` / `set_link` / `apply_link` / `insert_text` / `delete_selection` / `paste` / `set_block_kind` / `move_block` / `delete_block` / `block_markdown` / `edit_source_block` / `set_code_language` / `set_callout_head` / `table_edit` 均按预期生效；`--format text` 输出纯 Markdown，JSON 含逐 op `results`（`edit_export_batch.rs` 通过）。
- [x] B2 `edit` 写入与错误：`--in-place` 原子写回并保留末尾换行；`--format text --output` 写派生文件；`--in-place` 与 stdin/`--output` 互斥；失败 op 不改原文件；非法 JSON/未知 op/未知块/空选区映射稳定错误码与 `op_index`/`op`（`edit_export_batch.rs` 通过）。
- [x] B3 `export`：`markdown`/`text`/`html` 输出稳定且 `--format text --output` 原子写；`--output` 指原文件被拒绝；缺/坏 `--to` 报 `INVALID_ARGUMENT`（`edit_export_batch.rs` + `export_text` 单测通过）。
- [x] B4 `batch`：多行请求逐行响应含 `id`；坏行/未知命令/失败命令不阻断后续行；`edit`/`export` 可批内调用；`--format text` 拒绝；`--output` 写入正常（`edit_export_batch.rs` 通过）。
- [x] B5 自描述与门禁：`capabilities` 15 命令与三新 features、`schema --command` 覆盖 `edit`/`export`/`batch`、`help` 含新选项；`cargo test -p aimio-markdown -p aimio-cli`、全量 fmt/clippy/test（串行）/check-size/check-secrets/`govern.py verify` 通过。

### 7.4 风险

| 项 | 类型 | 应对 |
|---|---|---|
| 导出 HTML/纯文本是新的派生格式契约 | 风险 | 核心 `export_text` 单测锁基本块/行内/转义；语义化片段，样式扩展属兼容新增 |
| 块级 op 用块内首个可编辑叶构造选区 | 风险 | 用 `RichDoc::editable_leaves()` 取首叶；集成测试覆盖段落/标题/引用/代码/表格/公式 |
| `batch` 内请求若带 `output`/`in-place` 会写盘 | 风险 | 与单命令等价、显式参数才写盘；错误逐行隔离 |
| 引用引用链接（`LinkTarget::Ref`）HTML 导出 | 待定 | 输出 `#ref-<identifier>` 锚点；完整引用定义解析留待后续需要时扩展 |

## 8. Q-206 追加方案：T2 域命令（`workspace` / `translate` / `settings`）与 T3 GUI-bridge

- 状态：所有者验收通过（2026-12-27；按 Phase-25 §4 后续拆分与 [动作标准](../ui/action-standards.md) §3/§5 落地；并入本方案文档）。

### 8.1 目标与范围

把动作标准 §3 的 T2 域命令落到 `aimio-core`，把 `translate` 动作分类挂到已实现的 `translate` 命令，补 T3 GUI-only 的最小 IPC GUI-bridge 与机械守卫：

- `workspace --input <dir|spec|-> [--action scan|rows|path|link|save-as|validate-name|next-path|targets]`：复用 `aimio-workspace` 公开扫描/侧栏行/路径/链接/文件计划入口；全部只读（不创建/改名/移动/删除文件）。
- `translate --input <md|-> [--action plan|render|export] [--cache <path>] [--view both|translation|source]`：复用 `aimio-translate` 公开切块/计划/渲染/导出入口；`export` 产出译文派生内容/文件（显式 `--output` 原子写且禁止指向原文件）；**不联网、不调用 provider、不读环境凭据**。
- `settings [--input <config.json>] [--action show|validate|path]`：复用 `aimio-config` 公开路径与 `Config::load` 校验/迁移口径；`show` 输出脱敏配置（`providers[].api_key` 非空替换为 `<redacted>` 并标 `api_key_set: true`），`validate` 不输出配置值，`path` 输出默认配置路径；**不改配置、不写敏感值**。`--input -` 不支持（避免绕过后端版本迁移）。
- **T3 GUI-bridge（最小单向转发）**：`aimio-actions::GUI_BRIDGE_ACTIONS` 白名单（`toggle-sidebar` / `settings` / `quick-open` / `layout-source` / `layout-split` / `layout-preview`）；`aimio-platform` IPC 增加 bridge 消息分类（`\u{1}bridge:<action-id>`）、`Incoming.bridge` 与 `send_bridge_to_running`；`aimio.exe --bridge <action-id>` 在已有实例运行时经管道转发（无实例时启动并排入待执行）；app 每帧消费待执行 bridge 动作。`save` / `save-as` / `open-file` / `add-folder` / `new-document` 涉及系统对话框、写盘或文档会话，保持纯 GUI-only 不桥接。
- **自动检查守卫**：`aimio-cli` 测试断言注册表每个 `CliSurface::Core(cmd)` 命令都在 `schema::COMMAND_DOCS`（含 `aimio-core capabilities` 实测）；`aimio-actions` 测试解析 [动作标准](../ui/action-standards.md) §5.1/§5.2 矩阵并断言动作 id 集合与 CLI 分类列和注册表一致；`aimio-app` 测试断言 bridge 白名单 ⊆ `GuiOnly` 且 app 分派覆盖白名单；`aimio-platform` bridge 消息分类/管道测试。
- 自描述与文档：`COMMAND_DOCS` 18 命令、三命令 input/output schema、`capabilities.features`（`workspace-scan-rows-path` / `translate-units-cache-export` / `settings-config-validate`）、`security.writes`、`HELP_TEXT`、`crates/aimio-cli/README.md`、动作标准 §5/§6/§7、roadmap、CHANGELOG 同步。
- 不做：联网翻译/provider 调用/连通性与模型目录探测（T3 GUI /provider 配置显式命令另行设计）；配置写入与敏感值修改；文件写动作（新建/复制/重命名/移动/删除，归 app 或后续显式命令）；GUI-bridge 双向响应/ACK（单向转发，失败仅命令行侧提示）；`convert`/`assemble`（按需未立项）。

### 8.2 CLI 契约

**`workspace`**（选项：`--action`、`--root`、`--compare`、`--link`、`--name`、`--base`、`--ext`）

| action | input | 行为 / 输出要点 |
|---|---|---|
| `scan`（默认） | 工作区目录 | `aimio_workspace::scan`；输出 `root/label/truncated/counts{entries,files,directories}/entries` 树；目录不存在 `NOT_FOUND`，非目录 `INVALID_INPUT` |
| `rows` | 目录（单工作区）或 JSON 规格文件/`-` | 规格 `{workspaces[], expanded[], library_expanded=true, library_share=1.0, formats?}`；`formats` 缺省不过滤、`[]` 触发 `LibraryFormatEmpty`、含 `md` 时用 `filter_outcome` 剪枝；输出 `rows[{depth,scale,guides,key,kind}]` 与每工作区 `truncated/entry_count` |
| `path` | 字面路径（不要求存在） | 输出 `native/absolute/plain/exists`；`--root <dir>` 加 `root/relative`；`--compare <path>` 加 `same/same_resolved` |
| `link` | 当前文档路径 | `--link <raw>` 必填；输出 `resolve`（`anchor/document/unsupported`）与 `open`（`url/anchor/document/local-file/ignored`） |
| `save-as` | 目标路径 | `plan_save_as` 检查；输出 `{valid, target|null, conflict:"target-exists"|null}`（冲突是检查结果，退出 0） |
| `validate-name` | （不需要） | `--name <name>` 必填；输出 `{name, valid}`（`valid_component` 结果，退出 0） |
| `next-path` | 目录（必须存在） | `--base <base>` 必填、`--ext <ext>` 可选；输出 `path`（`next_path` 结果，不写盘） |
| `targets` | 工作区目录 | 输出 `markdown_targets` 与 `move_targets`（`markdown_targets` / `move_targets` 只读计划） |

**`translate`**（选项：`--action`、`--cache`、`--view`）

- 读 Markdown 后 `Document::parse`（`map_parse_error`）+ `split_units`；`--cache <path>` 用 `TranslationCache::load`（文件缺失=空缓存；坏 JSON/版本不符 `INVALID_INPUT`）。
- `plan`（默认）：`units[{index,kind,translatable,key,start,end,source}]` + `plan{hits,missing}`。
- `render`：`--view both|translation|source`（默认 `both`），`render_view` 输出 `content`。
- `export`：`export_translation` 输出 `content` 与 `derived_path`（`export_path`，输入为 `-` 时 null）；`--output` 禁止指向输入原文件（`same_path` 校验），写派生文件需显式 `--output`（配合 `--format text` 得到纯译文文件；默认 JSON envelope）。`--format text` 输出渲染/导出内容。

**`settings`**（选项：`--action`）

- `--input <config.json>`：显式不存在报 `NOT_FOUND`；缺省用 `aimio_config::default_path()`，默认路径不存在时 `exists:false` 并以 `Config::default()` 校验；`--input -` 报 `INVALID_ARGUMENT`。
- `path`：输出 `{path}`（`default_path` 或给定 input），不读文件。
- `validate`：`Config::load`；输出 `{valid:true, source, exists, version, providers, workspaces, shortcuts}`；坏文件/版本不符 `INVALID_INPUT`（错误细节不含配置值）；不输出配置内容。
- `show`：输出 `{source, exists, valid:true, config}`，`config.providers[].api_key` 非空时替换为 `"<redacted>"` 并补 `api_key_set:true`。
- `--output` 禁止指向输入配置文件（同源保护）。

**GUI-bridge**：

- `aimio-platform`：`Incoming.bridge: Vec<String>`；消息前缀 `\u{1}bridge:`；`send_bridge_to_running(action)`；非 Windows 桩同签名。
- `aimio-actions`：`pub const GUI_BRIDGE_ACTIONS: &[&str]`、`pub fn is_gui_bridge(id) -> bool`。
- `aimio-app`：`boot.rs` 识别 `--bridge <action-id>`（无效 id 打印错误并退出 2，不启动窗口）；`AlreadyRunning` 时发送，成功退出；`First` 时启动后把有效动作排入 `App.pending_bridge`；`single_instance::poll_incoming` 把 bridge 动作投递到落点会话（主窗口或存活子窗口），`apply_pending_bridge(app, ui)` 在 `ui_inner` 中每帧消费并分派（`toggle-sidebar` 翻转侧栏、`settings` 走设置页转场切换、`quick-open` 开/关快速打开、`layout-*` 调 `set_layout`）。

### 8.3 验收

- [x] C1 `workspace`：`scan`（含嵌套/过滤非 md、目录校验）、`rows`（单目录与 JSON 规格/展开/过滤）、`path`（root/compare）、`link`（锚点/文档/URL/本地文件）、`save-as`（补 `.md` 与冲突）、`validate-name`、`next-path`、`targets` 输出稳定；未知 action/缺 option 报 `INVALID_ARGUMENT`（`domains.rs` 通过）。
- [x] C2 `translate`：`plan`（无缓存全 missing；配缓存命中 hits）、`render` 三视图、`export` 派生内容与 `derived_path`；`--output` 原子写派生文件且拒绝原文件；坏缓存 `INVALID_INPUT`（`domains.rs` 通过）。
- [x] C3 `settings`：`show` 脱敏（stdout 不含 api_key 明文、含 `<redacted>`/`api_key_set`）；`validate` 不输出配置值；坏配置 `INVALID_INPUT`、显式缺失 `NOT_FOUND`、`--input -` 拒绝；`path` 不读文件；`--output` 拒绝指向输入配置（`domains.rs` + `load_read_only.rs` 通过）。
- [x] C4 GUI-bridge：白名单 6 动作在注册表且为 `GuiOnly`（`aimio-actions` 测试）；platform 分类/发送测试；app `bridge_kind` 覆盖白名单与路由测试；`--bridge` 参数说明含在 `--help`。
- [x] C5 守卫与自描述：`aimio-cli` 测试「注册表 Core 命令 ⊆ `COMMAND_DOCS`」通过；`aimio-actions` 文档矩阵守卫通过；`capabilities` 18 命令与 3 新 features、`schema --command` 覆盖三命令、`help` 含新选项。
- [x] C6 门禁：`cargo test -p aimio-cli -p aimio-actions -p aimio-platform`、全量 fmt/clippy/test（串行）/check-size/check-secrets/`govern.py verify` 通过。

### 8.4 风险

| 项 | 类型 | 应对 |
|---|---|---|
| `settings show` 误输出密钥 | 安全 | 只改序列化 JSON 的 `providers[].api_key`，不调用 `effective_api_key()`/不读环境；测试断言明文不出现在 stdout |
| `translate` 误触网络/凭据 | 安全 | 只调用切块/缓存/渲染/导出纯入口，不引入 provider 调用；`capabilities.security.network` 保持 false |
| GUI-bridge 被用于破坏性动作 | 安全 | 白名单只含窗口瞬态动作，写盘/对话框/文档会话动作不桥接；`--bridge` 非白名单直接拒绝；守卫锁白名单 ⊆ GuiOnly |
| 文档矩阵与注册表漂移 | 风险 | `aimio-actions` 测试解析 `action-standards.md` §5.1/§5.2 比对 id 与 CLI 列；新增动作改表即成测试失败 |
| `workspace rows` 规格较灵活 | 风险 | 字段全部可选且有默认；测试覆盖目录与 JSON 两种输入；schema 明确结构 |
