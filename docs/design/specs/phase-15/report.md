# Phase 15 阶段进度报告：后端域下沉 P2~P4（ADR-0016 收口）

- 日期：2026-12-22
- 本阶段目标（一句话）：把编辑/翻译/宫格/平台剩余的纯逻辑收拢进零 UI 后端 crate 并只经公开入口调用，App 只留界面适配与编排，用户可见行为不变。
- 状态：已完成、所有者验收通过（2026-12-22）；默认不重建安装版、不升版本号。

## 完成了什么（3~5 条，无行话）

- P2 新建独立后端 crate `aimio-editor`：源码编辑器文本模型/行布局/高亮、查找替换状态与全部替换计划、选区包裹/链接命令计划、富文本源码框纯计算、富文本查找状态全部迁入；`aimio-app` 对应实现删除或收薄为适配（`preview/highlight` 收窄为只重导出 `Token`/`TokenKind`）。
- P3 扩展 `aimio-translate`：无头翻译会话线程调度/事件/缓存节流（`spawn_session` 注入唤醒端口）、窗口/目标选择、导出与缓存清理判定、提供商探测/models.dev 目录、文档解析成翻译单元迁入；App 只留 `EngineFingerprint`、探测事件循环/线程适配、错误文案映射与视图。
- P4 新建 `aimio-gallery`（卡片模型/目录装配/文件夹前纸/路径归一、缩略预算与任务规划、缩放规格）与 `aimio-platform`（单实例互斥/命名管道 IPC/路径转发、注入唤醒端口，零外部依赖）；App 保留渲染/转场/缩略缓存与预取会话、`MessageBoxW` 与路径落工作区适配。
- 结构守卫固化：三个新 crate 各 `tests/dependency_guard.rs`；新增 `crates/aimio-app/tests/phase15_structure_guard.rs` 禁止 app 回潮 P2~P4 实现符号与 OS IPC FFI，并要求经各后端公开入口调用。
- 文档同步：新增 Phase-15 方案/设计稿/报告与 `aimio-gallery`/`aimio-platform` README，更新 `aimio-editor`/`aimio-translate` README、架构 02、根 `AGENTS.md`、`crates/aimio-app/AGENTS.md`、`standards/01 §2`、03 清单、roadmap、CHANGELOG、CONTEXT。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1 门禁 | 通过 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（72 个运行二进制 + 12 个 doctest 全绿，0 失败）、`scripts/check-size`（仅既有 `briefs/`、`tmp/` 2 项软提醒）、`scripts/check-secrets`（273 文件通过）全绿 |
| A2 crate 边界 | 通过 | `cargo tree -p aimio-editor`/`aimio-gallery`/`aimio-platform`/`aimio-translate` 均无 `cpui`/`aimio-app`；三新 crate `tests/dependency_guard.rs` 各 2 条通过；app 经各后端公开入口调用（`phase15_structure_guard`） |
| A3 P2 等价 | 通过 | `aimio-editor` lib 42 条 + 依赖守卫 2 条；app lib 291 条 + 结构守卫 7 条 + 其余集成测试全绿；编辑/富文本 Harness 行为测试未删断言 |
| A4 P3 等价 | 通过 | `aimio-translate` lib 102 条 + 集成测试（highlight 1 / mapping 14 / view 7）+ doctest 1 全绿；app 翻译/设置行为测试全绿；缓存节流测试随迁到 `session` |
| A5 P4 等价 | 通过 | `aimio-gallery` lib 6 条 + 守卫 2 条；`aimio-platform` lib 2 条（互斥/管道坏客户端存活）+ 守卫 2 条；`cargo xtask selfcheck --perf --shots` 全 PASS：`wysiwyg_code` type p95 12.49ms、宫格 p95 1.5ms（预算 16.7ms）、1MB 编辑页 PASS、9 页离屏图正常 |
| A6 结构守卫 | 通过 | `crates/aimio-app/tests/phase15_structure_guard.rs` 1 条 + 既有 `structure_guard.rs` 6 条；app 禁回潮符号（编辑核心/翻译窗口·导出·探测·会话/宫格预算·装配/OS IPC FFI）且必须引用四个后端入口；守卫可复现失败 |
| A7 文档同步 | 通过 | Phase-15 方案/设计稿/报告、三新 crate README、`aimio-translate` README、`architecture/02-app-modules.md`、根 `AGENTS.md`、`crates/aimio-app/AGENTS.md`、`standards/01 §2`、03 清单、roadmap、CHANGELOG、CONTEXT 已同步；无新 ADR（沿用 ADR-0016） |
| A8 所有者验收 | 通过 | 2026-12-22 所有者验收通过（真实使用路径走查：编辑器输入/查找替换/源码框、翻译启动/流式/取消/导出、设置探测、宫格缩略/进入目录、单实例转发与迁移前一致） |

## UI 走查

不适用：本阶段无 UI 交付物，用户可见行为零变化；离屏截图 9 页正常。

## 架构接缝核对

- 依赖图单向无环：`aimio-app → aimio-editor → aimio-markdown`；`aimio-app → aimio-gallery → aimio-workspace, aimio-i18n`；`aimio-app → aimio-platform`（仅 std + Win32 `kernel32` FFI）；`aimio-app → aimio-translate → aimio-markdown, aimio-md, aimio-config, aimio-update, ureq`。
- `aimio-editor` 只提供模型/几何/查找/命令计划/源码框纯计算；App 保留 `EditorCommand` 门控/执行、输入/IME/绘制/剪贴板与事务应用。
- `aimio-translate` 新增 `window`/`export`/`session`/`probe`/`parse`；App 保留 `EngineFingerprint`、`ProbeEvent`/线程+mpsc 适配、错误文案映射与设置页/翻译视图。
- `aimio-gallery` 只提供卡片模型/目录装配/预算与规划/缩放规格；`ThumbStore`/`PrefetchState`（持 `RichDoc`/`LayoutCache` 渲染会话与 `ui.waker()` 调度）、卡片绘制与转场留 App，已登记边界与 backlog。
- `aimio-platform` 只提供互斥/IPC/转发/唤醒端口；`MessageBoxW`、路径落工作区与入口编排留 App。

## 体量核对（standards/04 §7）

- 活文档：新增 3 篇（Phase-15 方案/设计稿/报告）→ 总数 103（软上限 150）；超限篇目：无
- 账本：ADR 新增 0（沿用 ADR-0016，INDEX 无需更新）；research 新增 0
- `.agents/`：工作文件 2/10；CONTEXT ≤150 行
- 代码：`aimio-editor` 9 文件约 1,974 行（含测试，最大 `model.rs` 599）；`aimio-translate` 新增 5 文件约 581 行（最大既有 `view.rs` 556）；`aimio-gallery` 4 文件约 399 行（最大 `index.rs` 275）；`aimio-platform` 1 文件 404 行；app src 合计 50,597 行；新增 >600 行源码文件：无
- 依赖：新增外部依赖 0（`aimio-translate` 新增内部直接依赖 `aimio-markdown`；两新 crate 无外部依赖）
- `tmp/`：150 个文件（既有本地产物，提醒清理，非本轮产生）
- 豁免登记：无

## 规范复查（standards/09 四问）

- 有漏洞吗：无发现；`phase15_structure_guard` 按实现符号与 FFI 符号检查，配合依赖守卫覆盖回潮。
- 过严吗：无发现。
- 过松吗：无发现；P4 渲染会话/预取线程留 App 的边界已写入设计稿/README 与 backlog，避免被误认为已下沉。
- 冗余或矛盾吗：无发现；`standards/01 §2`、根 `AGENTS.md` 仓库地图、`architecture/02-app-modules.md` 与各 crate README 的依赖/职责描述一致。

## 已知问题与风险

- P4 `aimio-gallery` 只下沉了可独立的数据装配/预算/任务规划/缩放规格；`ThumbStore`/`PrefetchState` 与 `RichDoc`/`LayoutCache` 渲染会话及 `ui.waker()` 深绑，仍留 App（backlog §3.2 已登记）。
- `aimio-platform` 非 Windows 为同签名桩，真实现仅 Windows；IPC/互斥自动化测试覆盖互斥判定与管道转发/坏客户端存活，真实多实例启动走查留给 A8。
- 既有 `same_path` 对双方都不存在的路径按 `canonicalize` 双 `Err` 判等属旧语义，本轮保持等价未改；`aimio-gallery` 测试使用真实临时目录。
- 本轮默认未重建安装版、未升级版本号；未推送、未打 tag。
- 提交按 P2/P3/P4+收尾拆分（见 git log 最新提交）；未建分支。

## 对下阶段的影响

- ADR-0016 后端域下沉 P0~P4 已全部落地；后续新功能默认先判后端归属并落对应 crate 公开入口，App 不再新增纯逻辑分支。
- `aimio-translate` 现有会话/探测/解析入口可直接复用于后续翻译功能；`aimio-platform` 可承接更多 OS 无头能力。
- 剩余 backlog：宫格缩略缓存状态机/预取线程去 App 字段、Phase-8 剩余、roundtrip 长尾、1MB 编辑性能、i18n CI 消费检查等。

## 文档更新清单

- 新增：`docs/design/plans/phase-15-backend-remaining.md`、`docs/design/specs/phase-15/00-backend-remaining.md`、`docs/design/specs/phase-15/report.md`、`crates/aimio-gallery/README.md`、`crates/aimio-platform/README.md`、`crates/aimio-app/tests/phase15_structure_guard.rs`
- 修订：根 `AGENTS.md`、`Cargo.toml`、`Cargo.lock`、`crates/aimio-app/Cargo.toml`、`crates/aimio-translate/Cargo.toml`、`crates/aimio-app/AGENTS.md`、`crates/aimio-translate/README.md`、`docs/architecture/02-app-modules.md`、`docs/design/standards/01-repo-structure.md`、`docs/design/specs/phase-12/03-app-backend-extraction-inventory.md`、`docs/design/roadmap/00-roadmap.md`、`CHANGELOG.md`、`.agents/CONTEXT.md`
