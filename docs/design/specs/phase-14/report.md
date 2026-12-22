# Phase 14 阶段进度报告：后端域下沉 P1 `aimio-workspace`

- 日期：2026-12-22
- 本阶段目标（一句话）：把工作区/文件/文档域的纯逻辑收拢进新的零 UI 后端 crate 并只经公开入口调用，App 只留界面适配与编排，用户可见行为不变。
- 状态：已完成、所有者验收通过（2026-12-22）；按默认不重建安装版。

## 完成了什么（3~5 条，无行话）

- 新建独立后端模块 `aimio-workspace`，承接工作区扫描、路径处理、侧栏行模型、文档面包屑、显示格式过滤、文档加载与译文缓存规则、文件动作（新建/副本/重命名/移动/删除/缓存迁移）、保存写盘与另存规则、链接解析与大纲标题提取。
- `aimio-app` 中对应实现全部删除或收薄为适配：只收集界面状态、调用后端公开入口、显示提示/对话框与刷新界面，不再自己实现扫描/过滤/写盘/链接/大纲/文件动作逻辑。
- 结构守卫扩展：依赖方向与「App 不得再定义这些逻辑」固化进测试，违规会直接变红。
- 文档同步：新增 crate 说明、架构模块图、仓库地图、规范 crate 表、后端清单入口说明、看板与变更日志。
- 用户可见行为零变化：全量测试、离屏截图与性能基准全部通过，数值在既有基线附近。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1 门禁 | 通过 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（75 个测试二进制全绿，0 失败）、`scripts/check-size`、`scripts/check-secrets` 全绿 |
| A2 crate 边界 | 通过 | `cargo tree -p aimio-workspace` 无 `cpui`/`aimio-app`；`tests/dependency_guard.rs` 2 条通过；app 经 `aimio_workspace::` 公开入口调用；`trash` 依赖已从 app 移入 workspace |
| A3 零 UI 骨架等价 | 通过 | 扫描/路径/面包屑/侧栏行模型/文件辅助测试随迁或重建（workspace lib 39 条 + 依赖守卫 2 条），行为与迁移前一致 |
| A4 混合文件下沉等价 | 通过 | 过滤/链接/大纲/文档/保存/文件动作各有等价单测；app 侧行为测试（链接跳转、保存/外部修改、侧栏过滤、文件动作状态迁移等）全部通过 |
| A5 行为零回归 | 通过 | 全量测试 75 个二进制全绿；`cargo xtask selfcheck --perf --shots` 全 PASS：`wysiwyg_200k` open 144.3ms / steady p95 2.03ms / scroll p95 5.38ms / type p95 8.45ms；`wysiwyg_code` type p95 12.69ms；1MB heavy open 2.31s / scroll p95 26.97ms；宫格 p95 1.3ms；9 页离屏图正常 |
| A6 结构守卫 | 通过 | `crates/aimio-app/tests/structure_guard.rs` 6 条（新增 `workspace_domain_logic_lives_in_aimio_workspace`：app 禁再定义扫描/过滤/写盘/链接/大纲/文件动作实现与 `trash::`，必须经 workspace 入口，依赖不含 trash） |
| A7 文档同步 | 通过 | `crates/aimio-workspace/README.md`、`docs/architecture/02-app-modules.md`、根 `AGENTS.md`、`standards/01 §2`、03 清单、roadmap、CHANGELOG、本报告同步；无新 ADR（沿用 ADR-0016） |
| A8 所有者验收 | 通过 | 2026-12-22 所有者验收通过（真实使用路径走查：打开工作区、侧栏展开/过滤、文档切换/保存、文件新建/重命名/移动/删除、链接与大纲跳转与迁移前一致） |

## UI 走查

不适用：本阶段无 UI 交付物，用户可见行为零变化；离屏截图 9 页正常。

## 架构接缝核对

- `aimio-app → aimio-workspace → aimio-config / aimio-markdown / aimio-translate / trash` 单向无环；后端零 `cpui`/`aimio-app`。
- `SectionId` 纯枚举归 workspace，UI 文案/图标映射留 app `workspace/section.rs`（自由函数）。
- App 的文档切换/清空字段重置、确认框/toast、侧栏/宫格刷新、配置写回保留为编排；文档切换编排与滚动/编辑/翻译瞬态状态未被搬进后端。
- `crates/aimio-app/AGENTS.md`、`docs/architecture/02-app-modules.md` 已按新边界修订。

## 体量核对（standards/04 §7）

- 活文档：新增 3 篇（方案/设计稿/报告）→ 总数 100（软上限 150）；超限篇目：无
- 账本：ADR 新增 0（沿用 ADR-0016，INDEX 无需更新）；research 新增 0
- `.agents/`：工作文件 2/10；CONTEXT 64 行（上限 150）
- 代码：`crates/aimio-workspace/src` 11 个模块约 2,200 行（含测试），最大 `files.rs` 486 行；新增 >600 行文件：无
- 依赖：新增外部依赖 0（`trash` 由 app 移入 workspace；workspace 直接依赖均为既有逻辑 crate）
- `tmp/`：150 个文件（既有本地产物，提醒清理，非本轮产生）
- 豁免登记：无

## 规范复查（standards/09 四问）

- 有漏洞吗：无发现；`standards/11` 归属判定表在本次设计稿中可直接落地执行。
- 过严吗：无发现。
- 过松吗：无发现；app 守卫按「实现符号」而非文件路径检查，配合依赖守卫可覆盖回潮。
- 冗余或矛盾吗：无发现。

## 已知问题与风险

- `aimio-workspace` 经既有 `aimio-translate` 传递依赖 `aimio-update`/`ureq`；workspace 自身不使用网络，依赖图已登记在设计稿（如所有者希望切断，可把缓存路径/载入规则上移到 `aimio-config`）。
- 真实回收站删除未在自动化测试中执行（用可注入删除函数测映射；`trash::delete` 封装为单行）；真实删除由所有者验收走查覆盖。
- 本轮默认未重建安装版（用户可见行为不变）；如所有者要求可在验收后按惯例重建。
- 提交按 M1 / filter / links / outline / document / save / files / M3 拆分；未推送。

## 对下阶段的影响

- ADR-0016 后续批次 P2 `aimio-editor`、P3 translate/config/update、P4 gallery/platform 可复用本轮的拆缝与守卫模式。
- 工作区/文件/文档域新增能力默认落 `aimio-workspace` 公开入口，App 不再新增纯逻辑分支。
- 迁移期门面 `aimio-md`/`aimio-richtext` 仍按所有者口径保留。

## 文档更新清单

- 新增：`docs/design/plans/phase-14-workspace-backend.md`、`docs/design/specs/phase-14/00-workspace-backend.md`、`docs/design/specs/phase-14/report.md`、`crates/aimio-workspace/README.md`
- 修订：根 `AGENTS.md`、`Cargo.toml`、`Cargo.lock`、`crates/aimio-app/Cargo.toml`、`crates/aimio-app/AGENTS.md`、`docs/architecture/02-app-modules.md`、`docs/design/standards/01-repo-structure.md`、`docs/design/specs/phase-12/03-app-backend-extraction-inventory.md`、`docs/design/roadmap/00-roadmap.md`、`CHANGELOG.md`、`.agents/CONTEXT.md`
