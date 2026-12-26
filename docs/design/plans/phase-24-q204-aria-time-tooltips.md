# 方案：Phase 24 Q-204-F 列表时间列截断全文 + 自绘控件 aria 标签守卫

- 状态：实现完成、待所有者实机验收（2026-12-27）；门禁见 §6
- 日期：2026-12-27
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3.1/§4 · [组件标准 §2/§3/§10](../ui/component-standards.md) · [Q-204-D 方案](phase-24-q204-truncation-tooltip-guard.md)
- 何时读：接手 Q-204 余项（列表时间列全文、aria 标签守卫）的实现、验收或后续 `glide`/SideSheet/组件阶梯评估时

## 1. 目标

关闭 Q-204-D 留下的两个缺口：

1. 宫格列表时间列（修改/创建/访问）160px 窄列可截断，但整行覆盖层的 tooltip 一直是文件名——指针在时间列上也只看到文件名。本轮让整行唯一响应 `ui.tooltip(&hit, …)` 的全文按列切换。
2. 组件标准 §3 要求「图标按钮/自绘控件提供 `aria_label` + tooltip」，但 §10 一直没有 `aria_label` 覆盖检查。本轮盘点全部 `.focusable()` 自绘控件并加结构守卫。

## 2. 范围

### 做

- **时间列全文按列切换**（`gallery/list.rs`）：
  - 显示文本与全文共用 `time_label(secs, current_year, locale)`（`format_time(local_time(secs), …)`）。
  - `time_texts(row, cols, current_year, locale)` 按可见列顺序（修改 → 创建 → 访问）收集完整时间；`Columns` 的 `show_created` / `show_accessed` 决定列是否存在。
  - `time_tip(cols, rel_x, times)`：行内相对 x 落在哪一列就返回该列全文；标题列、`⋯` 列与空隙返回 `None`。
  - `row_view`：`ui.pointer()` 在 `hit.rect()` 内时用 `px - r.x` 查 `time_tip`，命中时间列则 tooltip 为该列全文，否则回退行名；整行仍只挂一个 `ui.tooltip(&hit, tip)`（覆盖层兄弟文本不挂 tooltip，遵守 Q-204-D 的命中路由结论）。转场快照（`list_snapshot`）不挂 tooltip。
- **aria 标签守卫**（`tests/structure_guard.rs::focusable_controls_have_aria_labels`）：扫描 `src/**/*.rs`（跳过测试文件与注释行），按 `;` 切语句，含 `.focusable()` 的语句必须同句含 `.aria_label(`。三处白名单写明原因：`ui/buttons.rs`（canvas 先设 aria_role/aria_label，再以赋值语句启用 focusable）、`richtext/selection_toolbar.rs`（标签在下一个 `canvas.aria_role/aria_label` 绑定语句）、`ui/menu_row.rs`（`MenuRowWidget` 的标签由 `ui.add(...)` 调用方补）。
- **盘点结论**：26 处 `.focusable()` 中 23 处同语句已带 `.aria_label(`；三处白名单均已人工确认标签存在（`buttons.rs:240-246`、`selection_toolbar.rs:105-116`、`menu_system.rs:264-271`）。

### 不做（明确排除）

- 不拆整行覆盖层 / 不新增第二个响应（保持 Q-204-D 的单响应结论）。
- 不换 `glide`、不做 SideSheet、不做菜单高亮游走、不做组件阶梯评估（留 Q-204 后续余项）。
- 守卫不做 AST 解析（与本仓既有守卫同风格：语句级字符串检查 + 逐条白名单）。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 时间列全文 | 整行响应 tooltip 按 `ui.pointer()` 位置查 `time_tip`，命中时间列用该列全文 | 不新增响应、不改覆盖层点击路由；与显示共用 `time_label` 保证文本一致 |
| 宽/窄窗 | `time_tip` 的列起点 = `CONTENT_LEFT + title_w + index * TIME_COL`，列序由 `time_texts` 按 `Columns` 同序生成 | 窄窗只显示修改列时，创建/访问列不误命中；宽窗三列各自独立 |
| aria 守卫 | 语句级检查 `.focusable()` → 必须 `.aria_label(`；三处白名单带原因 | 与 `manual_motion_timings_are_forbidden` / `truncated_text_keeps_full_tooltip` 同风格，零依赖 |
| 行为保持 | 视觉、布局、尺寸不变；仅 tooltip 文案随指针列变化 | 风险低、可静态断言（`time_tip` 单测） |

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Q-204-F | 时间列按列全文 tooltip + `focusable_controls_have_aria_labels` 守卫 | `gallery::list_tests` 单测 + 结构守卫 + 全量门禁 + 所有者实机目测 | [roadmap §1](../roadmap/00-roadmap.md) |

## 5. 验收方式

- [ ] F1 宫格列表悬停时间列（修改/创建/访问）显示该列完整时间；窄窗只显示修改列时不误显示其它列；标题列/`⋯` 列仍显示行名。
- [ ] F2 结构守卫 `focusable_controls_have_aria_labels` 通过；新增自绘 `.focusable()` 不挂 `.aria_label(` 即失败。
- [ ] F3 全量门禁（fmt、clippy、test、check-size、check-secrets）已跑（数字见 §6）。
- [ ] F4 重建安装版（0.1.0 未升）——待所有者实机验收后统一决定。

## 6. 实现落点与自验

- 代码：`crates/aimio-app/src/gallery/list.rs`（`time_label` / `time_texts` / `time_tip`；`row_view` 指针在 `hit.rect()` 内时按列取 tooltip）、`crates/aimio-app/src/gallery/list_tests.rs`（`hovering_a_time_column_picks_that_columns_full_time`：宽窗三列、标题列、`⋯` 列与窄窗只显示修改列）、`crates/aimio-app/tests/structure_guard.rs`（`focusable_controls_have_aria_labels`）。
- 已跑（2026-12-27）：`cargo fmt --all`；`cargo test -p aimio-app --lib gallery::list_tests --locked --offline` 9 通过；`cargo test -p aimio-app --test structure_guard --locked --offline` 15 通过。
- 全量门禁（2026-12-27）：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 0 警告；`cargo test --workspace --locked --offline --no-fail-fast` 107 targets、**1250 通过 0 失败 1 ignored**（连续两次全量均 0 失败）；`scripts/check-size` 通过（既有 briefs 82 / tmp 264 提醒）；`scripts/check-secrets` 通过（372 文件）。

## 7. 风险与开放问题

| 项 | 类型 | 风险/应对 |
|---|---|---|
| 指针列判定依赖 `ui.pointer()` 与 `hit.rect()` 同一坐标系 | 实现边界 | `time_tip` 单测覆盖边界；真实悬停由所有者实机目测（F1）；`hit` 响应仍是唯一 tooltip 宿主，不回归点击 |
| aria 守卫整文件白名单 | 已知边界 | 三个白名单文件内新增 `.focusable()` 不会被拦；文件内注释与本节已写明补标签位置，后续迁移（如 `buttons.rs` 绑定链收成一句）时可移除白名单 |
| 语句级切分 | 已知边界 | 与 Q-204-D 守卫相同；标签跨语句绑定（如 `canvas = canvas.focusable()` 后再 `.aria_label`）需白名单，不误伤其它文件 |
| 全量并行偶发失败 | 已知 | 见 roadmap §3.1 测试债务 |
