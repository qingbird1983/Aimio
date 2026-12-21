# Phase-13 阶段进度报告：统一基座上的编辑页体验回归

- 日期：2026-12-21 ~ 2026-12-22
- 本阶段目标（一句话）：在统一 Markdown 排版基座（`typeset`/`scene`/`query`）上恢复编辑页日常写作闭环，并重设计属性块编辑；不新增第二套排版/几何/绘制层。
- 状态：所有者验收通过（2026-12-22）；逐批验收通过（Q-172、Q-173/M1a、Q-174/M1b、Q-175/M1c、Q-176/M2a、Q-177/M2b、Q-179/M3）；图片类编辑按所有者裁决暂缓另开版；安装版已按所有者要求重建（2026-12-22，`dist/aimio-md-0.1.0-setup.exe`，0.1.0 未升，对应 `c50a10e`）。
- 关联：[方案](../../plans/phase-13-editor-experience-restore.md) · [设计稿 00](00-editor-experience.md) · [设计稿 01（属性块）](01-attribute-block-editing.md) · [ADR-0017](../../adr/ADR-0017-editor-display-uses-base.md) · [roadmap](../../roadmap/00-roadmap.md) · [CHANGELOG](../../../../CHANGELOG.md)

> 证据分级遵循根 `AGENTS.md`（`passed` / `failed` / `skipped` / `blocked` / `not run` 不混用）。
> 自动化证据 = 单测 / Harness / 脚本 / 离屏自检；真实窗口交互 = 所有者实机验收（逐批通过）。

## 完成了什么（3~5 条）

- 编辑页又能顺畅写：打开文档即可进入继续编辑，输入法预编辑不再重叠后文，锁定阅读与编辑来回切换不再跳回文首；查找替换、格式工具栏、右键菜单、斜杠命令、链接面板都回到了编辑页，且仍与预览同一套排版。
- 属性块重新可编辑且外观不变：代码块、表格、提示块（callout）、YAML 前置信息（frontmatter 展开为源码框）、HTML/Raw 源码框与脚注正文都可在原位编辑；所有外观/命中/几何仍由统一基座渲染，没有编辑器专用的第二套排版。
- 图片类编辑暂缓：按所有者要求，本地/网络图片、Markdown 独占图片与 HTML 图片在编辑页一律保持原图片渲染，不退化源码框；图片类编辑另开版按单独要求实现。
- 编辑体验与性能收口：补齐块输入规则、跨叶格式、剪贴板回归；修复新建空段落光标被拉回文首；优化大代码块编辑重排（85KB 代码块输入 p95 30.48→12.89ms，回到 16.7ms 预算内）。
- 治理收口：结构守卫补 app 零自造规则/高亮/剪贴板解析；路线图总览重整理并加入「严禁记流水账」强制限制。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1 显示 Markdown 标记开关 | passed | Q-173/M1a 所有者验收通过：开关可开/关并持久化，阅读/译文/缩略图固定隐藏 |
| A2 编辑页查找/替换 | passed | Q-173/M1a：与模型搜索同口径，当前/全部高亮与跳转，替换当前/全部一步撤销 |
| A3 链接面板与行内公式/图片浮层 | passed | Q-174/M1b：新建/回显/修改/移除/引用转内联；点击或对象选区 Enter 就地编辑 |
| A4 选区工具栏/右键菜单/斜杠 | passed | Q-175/M1c：三套入口共用命令层与一步撤销；激活态/翻转/不夺焦 |
| A5 属性块编辑与保真往返 | passed（图片类暂缓） | Q-176/M2a 代码块+表格（含宽表横滚/空单元格/右键行列·对齐）；Q-177/M2b callout/源块（含图 HTML 保持预览、不开放编辑）；图片类编辑按所有者裁决另开版，原 Q-178 暂缓 |
| A6 基座命中与结构守卫 | passed | 编辑页显示/命中/查询经 `typeset`/`scene`/`query` 与 `md_base::{paint_ops,paint_media}`；结构守卫禁回潮自造排版并禁止 app 自造规则/高亮/剪贴板解析 |
| A7 亮暗对照、性能与门禁 | passed | 亮/暗 `shot` 编辑页与预览页对照；200KB/1MB/宫格 perf 全 PASS；全门禁通过；所有者验收后重建安装版（2026-12-22） |

## 证据与提交

- 测试（M3 收尾基线）：`cargo test --workspace --locked --offline` 全绿（`aimio-app` lib **358** passed）。本阶段新增核心集成测试：`m1a_show_markup` 2、`m1b_inline_hits` 3、`m1c_menu_state` 2、`m2_code_table` 3、`m2_containers` 3、`m3_editing_flow` 2；核心单测 `render::highlight::incremental` 1；app Harness：`tests_m1a` 4、`tests_m1b` 3、`tests_m1c` 3、`tests_m2a` 3、`tests_m2b` 3、`tests_m3` 3、设置 1；结构守卫 5 条（含 M2a/M2b/M3-M4 断言）。
- 提交（本地，未推送）：Q-172 `011ce4b`；Q-173 `9b49d94`；Q-174 `0d8e1c3`；Q-175 `0188a95`；Q-176 `8d4dc93`；Q-177 `37f7bf6` + 图片保持预览修复 `abacd8d`；Q-179 `fd99185`；M4 收尾并入本报告提交。
- 门禁（M4 收尾）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`、`bash scripts/check-size`（2 项既有软提醒：briefs/tmp）、`bash scripts/check-secrets`（260 文件）、`cargo xtask selfcheck --perf --shots`（五连 + 性能 + 9 页自检图全 PASS）。
- 安装版构建（2026-12-22，所有者验收后）：`cargo build --release -p aimio --locked`（1m57s）→ `ISCC.exe installer\aimio-md.iss`（3.81s）→ `dist/aimio-md-0.1.0-setup.exe` **7,146,972 B**；`target/release/aimio-md.exe` 版本资源 ProductVersion/FileVersion = 0.1.0（未升版），对应提交 `c50a10e`。

## 性能实测（M3，release，`examples/perf`，1300×820，亮色）

| 基准 | open | steady p95 | scroll p95 (max) | type p95 (max) | 判定 |
|---|---|---|---|---|---|
| `document`（200KB） | 14.7 ms | 2.1 ms | — | — | PASS |
| `preview`（200KB） | 14.3 ms | 4.9 ms | — | — | PASS |
| `wysiwyg_200k` | 143.1 ms | 2.10 ms | 4.88 ms (9.08) | 7.19 ms (10.69) | PASS（p95 ≤16.7ms） |
| `wysiwyg_code`（约 85KB/1200 行） | 26.7 ms | 0.41 ms | 2.51 ms (2.73) | **13.41 ms** (14.35) | PASS（优化前 30.48 FAIL） |
| `wysiwyg_1m`（1MB heavy 降级） | 2229.4 ms | 13.60 ms | 27.44 ms (51.42) | 40.37 ms (58.93) | PASS（打开 ≤4s、滚动 p95 ≤50ms） |
| `gallery`（1400×900） | — | 1.9 ms | — | — | PASS |

- 独立复跑 `examples/perf`：`wysiwyg_code` type p95 12.89ms；`wysiwyg_200k` scroll 5.29ms / type 8.51ms（机器噪声范围内）。
- 1MB heavy 输入仍 ~40ms 属已知边界（heavy 口径不要求 16.7ms；常编辑大文档优化留 backlog）。
- 亮暗截图：`cargo xtask selfcheck --shots` 生成 `tmp/shots/selfcheck/*.png`（9 页亮色）；M3 另生成 `tmp/shots/m3/{editor,preview}-{light,dark}.png`（编辑页/预览页亮暗对照）。

## 架构接缝核对

- ADR-0017 编辑显示统一基座：编辑页显示层走 `LayoutCache(editing=true)` → `scene::build` → `md_base::{paint_ops,paint_media}`；属性块可编辑状态只由 `DisplayOptions.editing` + `UiState` 与 `Scene.hits`/核心 `query` 表达；结构守卫禁止 `richtext/` 回潮旧 layout/paint/geometry 模块与自造函数。
- ADR-0016 app 零纯逻辑：块输入规则、转换可用性、链接上下文、选区活动态、表格编辑/上下文、行内对象命中、高亮增量与代码块快路径均归核心 `aimio-markdown`；app 仅消费核心查询/场景命中并转发模型事务；守卫禁止 app 自造规则/高亮/Markdown·TSV 剪贴板解析。
- ADR-0013 富文档模型与保真：所有编辑走 `RichDoc`/`RichEditor` 事务（一步撤销、原字节未动块保留）；图片类编辑不改 Markdown 语法。
- 未改 `third_party/cpui`、无新增依赖、未升版本号。

## 体量核对（standards/04 §7）

- 活文档：新增 4 篇（Phase-13 方案、设计稿 00、设计稿 01、本报告）；总数 97 篇（软上限 150）。
- 账本：ADR 新增 0（沿用 ADR-0013/0015/0016/0017）；research 新增 0。
- .agents/：工作文件 2（上限 10：CONTEXT + README）；CONTEXT 81 行（上限 150）；pitfalls 新增 P-055/P-056/P-057（46/42/35 行，≤80）。
- 代码：新增 >600 行文件：无（`layout.rs` 584、`code.rs` 457、`structure_guard.rs` 509、`incremental.rs` 162 等均 ≤600）。
- 依赖：新增 0。
- tmp/：约 150 文件（>20 软提醒；本地临时产物，见 §已知问题）。
- 豁免登记：无。

## 规范复查（standards/09 四问）

- 有漏洞吗：路线图防流水账规则缺少硬限制，已补「强制限制」并同步 standards/06 §4。
- 过严吗：无发现；单文件 600 行上限推动本轮把 `layout.rs`/`structure_guard.rs` 拆清。
- 过松吗：编辑页新交互依赖基座命中与核心事务，结构守卫已固化禁止自造规则/高亮/剪贴板解析。
- 冗余或矛盾吗：发现属性块编辑设计稿 §3.4（图片）与所有者「图片类暂缓另开版」口径不一致，已改写为暂缓草案标注。

## UI 走查（standards/10）

| 页面/视图 | 目标等级 | 达成等级 | 走查清单 | 所有者目测 |
|---|---|---|---|---|
| 编辑页属性块（代码块/表格/callout/源块） | L2 | L2 | 与预览同基座渲染、亮暗对照、操作按钮可访问名 | 通过（逐批验收） |
| 编辑页图片 | L2 | L2（只读预览） | 本地/网络/HTML 图片保持原图渲染，不退化源码 | 通过（口径调整后） |

## 已知问题与风险（坏消息优先）

- **图片类编辑尚未实现**：独占/HTML 图片编辑、编辑页 lightbox 交互按所有者要求另开版（原 Q-178 草案仅参考）。
- **1MB heavy 输入 ~40ms**：属已知边界（可打开/可滚动达标）；常编辑大文档需做块级增量 rebuild/后台导入（backlog）。
- **`wysiwyg_code` type p95 13.4ms 接近 16.7ms 预算**：本轮靠增量高亮+单行快路径达标，更大代码块或更慢机器可能逼近上限；块内窗口化留待需要时再评估。
- **安装版**：Q-177/Q-179 验收当时按所有者要求暂未重建；Phase-13 整体验收通过后于 2026-12-22 一次性重建 `dist/aimio-md-0.1.0-setup.exe`（7,146,972 B，0.1.0 未升，对应 `c50a10e`）。
- 表格增强（合并单元格/列宽拖拽写回/底色/区域粘贴）、`Definition` 编辑、系统富 HTML 剪贴板、1MB 性能等仍按 backlog 顺延。
- tmp/ 临时产物 >20 软提醒（本地，由所有者管理；本轮新增截图与日志在 tmp 下，不入库）。

## 对下阶段的影响

- 编辑页在统一基座上已恢复日常写作闭环；后续新编辑能力继续遵循「核心查询/事务 + 基座 Scene 命中 + app 覆盖层消费」的接缝。
- 图片类编辑另开版时需按所有者单独要求重新设计（原 Q-178 草案不直接开工）。
- P1 `aimio-workspace`、P2 `aimio-editor` 等 ADR-0016 后端下沉债务在 Phase-13 之后另排期。

## 文档更新清单

- 新增：`docs/design/plans/phase-13-editor-experience-restore.md`、`docs/design/specs/phase-13/00-editor-experience.md`、`docs/design/specs/phase-13/01-attribute-block-editing.md`、`docs/design/specs/phase-13/report.md`（本报告）。
- 修订：`docs/design/roadmap/00-roadmap.md`（重整理 + 强制限制）、`CHANGELOG.md`、`docs/design/standards/06-documentation.md` §4（强制限制同步）、`docs/architecture/02-app-modules.md`、`crates/aimio-app/AGENTS.md`、`crates/aimio-markdown/README.md`、`.agents/CONTEXT.md`、`.agents/pitfalls/P-055~P-057`。
