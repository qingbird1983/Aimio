# 方案：Phase 25 动作注册表统一与快捷动作收口（Q-205-A）

- 状态：实现完成、待所有者验收（2026-12-27；方案经两轮 grilling 所有者确认）
- 日期：2026-12-27
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3.1/§4 · [动作标准](../ui/action-standards.md) · [组件标准](../ui/component-standards.md) · [standards/11 后端优先](../standards/11-backend-first.md) · [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) · [Phase-18 设计 02](../specs/phase-18/02-core-cli-and-agent-groundwork.md)
- 何时读：接手 Q-205-A（动作注册表统一）的实现、验收，或下一轮 Q-205-B（CLI `edit`/`export`/`batch`）落地前查真源与口径时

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
