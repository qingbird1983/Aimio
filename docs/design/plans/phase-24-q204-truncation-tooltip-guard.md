# 方案：Phase 24 Q-204-D 截断文本完整信息通道——全部截断文本挂全文 tooltip + 结构守卫

- 状态：已验收（2026-12-27 所有者实机验收通过）；实现完成、真实命中路由回归已修复、全量门禁已跑（唯一 1 条并行偶发失败、单跑通过）；安装版未重建（所有者要求暂不构建，0.1.0 未升）；自验见 §6
- 日期：2026-12-27
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3.1/§4 · [组件标准 §3/§10](../ui/component-standards.md) · [Q-204-C 方案](phase-24-q204-color-token-guard.md)
- 何时读：接手 Q-204-D（截断 tooltip 守卫）的实现、验收或后续 Q-204 余项时

## 1. 目标

把组件标准 §3「可截断文本保留完整信息通道」从纸面规则变成可执行门禁：界面里绑定 `.truncate()` 的文本一律挂上完整文本 tooltip（`hover` 见全文），并加结构守卫禁止后续新增截断却不给全文通道。

- 给谁用：Aimio-MD 全部用户（窄窗/长路径/长模型名/长标题不再只能看半截）与后续协作者（新增截断必须挂 tooltip）。
- 解决什么问题：界面 33 处 `.truncate()` 中只有少数挂了 tooltip；组件标准 §10 的「截断 tooltip 守卫」一直挂在待补清单，没有执行器。

## 2. 范围

### 做

- **截断文本补全文 tooltip**（15 个文件、33 处 `.truncate()`）：面包屑（根名/目录段/当前文件名）、宫格列表（文件名/时间）、富编辑链接面板 URL、标题栏/侧栏/大纲行文本、自研下拉触发框与选项（components.rs / provider_select.rs）、设置页各截断行（存储路径、代理状态/地址/结果、快捷键动作名、编辑模型名称与摘要、模型商标题/摘要/URL/状态行、目录行、高级设置提示、API Key 提示）。
- **既有 tooltip 保留**：`settings_proxy.rs` 测试结果行原本仅在 `tip` 非空时挂结果提示；改为默认挂全文，`tip` 非空时仍覆盖为结果提示（不放宽语义）。
- **交互覆盖层行**（透明画布 canvas 承接点击、兄弟文本只做展示的行：侧栏树/资料库、大纲、标题栏路径段、面包屑根名与返回段、宫格列表行、自研下拉选项）：全文 tooltip 挂真实命中响应 `ui.tooltip(&hit/&response, 全文)`，文本只保留 `.truncate()`。原因：cpui 会把带 tooltip 的纯文本注册为指针装饰（`press_through_decorations`），按压沿父链找到覆盖层之外的 owner，点文本区会失效。这类文件在守卫 `OVERLAY_OWNERS` 里显式豁免。
- **结构守卫**：`tests/structure_guard.rs::truncated_text_keeps_full_tooltip`——扫描 `src/**/*.rs`（跳过测试文件、注释行与 `OVERLAY_OWNERS` 豁免文件），按 `;` 切语句，含 `.truncate()` 的语句必须同时含 `.tooltip(`；报错带文件路径与语句片段。
- **文档同步**：组件标准 §3/§10、roadmap、CHANGELOG、CONTEXT。

### 不做（明确排除）

- 不改任何文本内容/截断位置/布局/观感；仅追加 tooltip 附加层。
- 不做 SideSheet、`glide` 高亮/光标、组件阶梯评估、`aria_label` 覆盖检查（留 backlog）。
- 不给守卫做 AST 解析（语句级字符串检查足够；已知边界见 §7）。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 全文通道统一 | 纯展示文本在每个 `.truncate()` 语句链式 `.tooltip(完整文本)`；交互覆盖层行改为 `ui.tooltip(&响应, 完整文本)` | 与组件标准 §3 一致；覆盖层行若把 tooltip 挂文本会截走点击路由 |
| 既有覆盖保留 | 代理测试结果行先挂全文，再在 `tip` 非空时 `element.tooltip(tip)` 覆盖 | 不丢原有「结果提示」语义 |
| 守卫语句级 | 按 `;` 切语句判是否同时含 `.truncate()` 与 `.tooltip(` | 零依赖、不误伤注释/测试；足以拦住新增违规 |
| 行为保持 | 只追加/迁移 tooltip，不改文本/颜色/布局 | 首轮文本 tooltip 回归 root cause 见 §7；修复后点击路由与改前一致 |

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Q-204-D | 33 处截断文本挂全文 tooltip + `truncated_text_keeps_full_tooltip` 守卫 | 结构守卫 + 编译/全量门禁 + 所有者实机目测 | [roadmap §1](../roadmap/00-roadmap.md) |

## 5. 验收方式

- [x] D1 窄窗/长文本下悬停任一被截断文本可见完整内容（面包屑、列表文件名、设置页长路径/长名称、下拉选项等）——2026-12-27 所有者实机验收通过。
- [x] D2 代理测试结果行：有 `tip` 时仍显示结果提示，无 `tip` 时显示全文——2026-12-27 所有者实机验收通过。
- [x] D3 结构守卫 `truncated_text_keeps_full_tooltip` 通过；新增截断不挂 tooltip 即失败。
- [x] D4 全量门禁（fmt、clippy、test、check-size、check-secrets）已跑：fmt、clippy、check-size、check-secrets 通过；全量首轮并行 1 条偶发失败、单跑通过（数字见 §6）。
- [ ] D5 重建安装版（0.1.0 未升）——所有者实机验收已通过；安装版按所有者要求暂不构建，留待后续统一重建。

## 6. 实现落点与自验

- 测试：`tests/structure_guard.rs` 14 条通过（含新增 `truncated_text_keeps_full_tooltip`）。
- 全量门禁（2026-12-27）：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 0 警告；`cargo test --workspace --locked --offline --no-fail-fast` 107 targets、首轮 **1247 通过 1 失败 1 ignored**（唯一失败 `workspace::links::tests::anchor_and_relative_markdown_links_navigate`「目标文档未打开」，单跑 0.03s 通过；另有首轮并行 6 target 失败全部为点击/转场/树展开未落地，经命中路由修复后相关 target 单跑通过）；`scripts/check-size` 通过（既有 briefs 82 / tmp 261 提醒）；`scripts/check-secrets` 通过（371 文件）。
- 回归定位：首轮 33 处全部给文本挂 `.tooltip()` 导致侧栏树/宫格列表/面包屑等交互覆盖层行点击被装饰抢走（app lib 7、display_filter 1、gallery_list_view 4、layout 10~11、phase17 1、sidebar_tree 1）；修复为覆盖层行的 tooltip 改挂真实命中响应 `ui.tooltip(&hit/&response, 全文)`，文本只保留 `.truncate()`（见 §2、§7）。
- 静帧 `shot` 不适用（仅追加 tooltip 附加层，末帧与改前一致）。

## 7. 风险与开放问题

| 项 | 类型 | 风险/应对 |
|---|---|---|
| 语句级守卫漏判 | 已知边界 | 多行表达式靠整段 join 后按 `;` 切分；同一语句内跨多句（如 `let element = ...; element.tooltip(tip)`）需链在第一句。test 文案/字符串里的 `.truncate()` 不会出现在 `src` 测试文件；若未来出现非测试字符串常量含 `.truncate()` 可能误报，届时改为跳过字符串字面量 |
| 覆盖层行豁免过宽 | 已知边界 | `OVERLAY_OWNERS` 里的文件整文件豁免同句规则，新增截断文本不会自动被守卫拦；这些文件的全文提示必须继续走响应 tooltip（人工约定），守卫注释与本节已写明 |
| 带 tooltip 的纯文本抢按压 | 已修复的真实回归 | 首轮 33 处全部给文本挂 `.tooltip()` 后，并行/单跑均出现侧栏树展开、宫格列表进入文件夹、首页/菜单点击失效（app lib 7、gallery_list_view 4、layout 11、phase17 1、sidebar_tree 1、display_filter 1）；定位为 cpui 把挂 tooltip 的纯文本登记为 decoration，按压沿父链落到覆盖层外的 owner。修复：覆盖层行的 tooltip 改挂 canvas 响应（sidebar_tree/display_filter 恢复；全量复跑见 §6） |
| 列表时间列全文通道未补 | 已知缺口（登记 backlog） | `gallery/list.rs` 已格式化时间列文本 `truncate()` 在 160px 窄列可截断，但其点击/悬停命中被整行覆盖层 canvas 承接（该 canvas 的 tooltip 是文件名全文）；时间列全文 tooltip 需把整行覆盖层按列拆分或另建独立响应，本轮不扩范围，已登记 roadmap §3.1 Q-204 余项 |
| 全量并行偶发失败 | 已知 | 见 roadmap §3.1 测试债务 |
