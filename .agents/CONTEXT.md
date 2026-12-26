# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-204-D 截断文本完整信息通道（已验收封存；安装版未重建，所有者要求暂不构建）** · 分支 `main`
- 下一轮首项：按 roadmap §3.1 backlog 顺序取（Q-204 余项：aria 标签守卫 / 列表时间列截断全文 / glide / 组件阶梯评估，SideSheet 无页面场景可跳过；Q-205 动作注册表与 CLI 主功能命令化；Q-206 workspace·translate·settings CLI 与 GUI-bridge；长函数清理；测试债务等）——开工前先清点债务与未决项

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；Q-204-D 实现与验收记录已提交（见 `git log`）。
- **Q-204-D 已验收封存（2026-12-27 所有者实机验收通过；安装版未重建——所有者要求暂不构建）**：
  - 落点摘要：15 个文件、33 处 `.truncate()` 文本挂完整文本 tooltip（面包屑、宫格列表文件名、富编辑链接面板 URL、标题栏/侧栏/大纲行、自研下拉触发框与选项、设置页各截断行、代理结果行等）。
  - 交互覆盖层行（侧栏树/资料库、大纲、标题栏路径段、面包屑根名与返回段、宫格列表行、自研下拉触发框/选项）全文 tooltip 改挂真实命中响应 `ui.tooltip(&hit/&response, 全文)`，文本只保留 `.truncate()`——首轮直接给文本挂 `.tooltip()` 时 cpui 把纯文本登记为指针装饰（`press_through_decorations`），按压落到覆盖层外 owner 导致点击失效（app lib 7、display_filter 1、gallery_list_view 4、layout 10~11、phase17 1、sidebar_tree 1 失败），修复后回归单跑通过。
  - 守卫：`tests/structure_guard.rs::truncated_text_keeps_full_tooltip`——`src/**/*.rs` 中含 `.truncate()` 的语句必须同句含 `.tooltip(`；`OVERLAY_OWNERS` 显式豁免 7 个覆盖层 owner 文件（`gallery/breadcrumb.rs`、`gallery/list.rs`、`shell/title_bar.rs`、`ui/components.rs`、`ui/provider_select.rs`、`workspace/outline.rs`、`workspace/sidebar/paint.rs`）；守卫 14 条通过。
  - 已知缺口：`gallery/list.rs` 时间列 160px 窄列截断后悬停显示整行覆盖层的文件名 tooltip（需按列拆响应），已登记 roadmap §3.1 Q-204 余项。
  - 方案：[phase-24-q204-truncation-tooltip-guard.md](../docs/design/plans/phase-24-q204-truncation-tooltip-guard.md)。
  - 安装版：**未重建**（所有者要求暂不构建）；`dist\aimio-md-0.1.0-setup.exe` 仍为 Q-204-B 验收版 8,360,736 B。
- **已验收封存（历史）**：Q-204-C（安装版未重建，8,360,736 B）、Q-204-B、Q-204-A、Q-201-B、Q-201-A、Phase-23、Phase-22、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。

## 本轮门禁（2026-12-27，Q-204-D）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 0 警告。
- `cargo test --workspace --locked --offline --no-fail-fast`：107 targets，首轮全量 **1247 通过 1 失败 1 ignored**；唯一失败 `workspace::links::tests::anchor_and_relative_markdown_links_navigate`（「目标文档未打开」）单跑 0.03s 通过（既有并行偶发模式，已记 roadmap §3.1 测试债务）。
- 目标回归单跑：`tests/structure_guard.rs` 14 条、display_filter 2、sidebar_tree 2、gallery_list_view 5、phase17_home_quick_open 11、layout 单跑 55（全量内 54/55 一条偶发后单跑通过）、lib 子集 16 通过。
- `scripts/check-size` 通过（既有 briefs 82 / tmp 261 提醒）；`scripts/check-secrets` 通过（371 文件）。
- 静帧 `shot` 不适用（仅追加 tooltip 附加层，末帧与改前一致）；所有者 2026-12-27 实机目测验收通过。

## 下一步（下一轮）

1. 按 roadmap §3.1 顺序取余项（Q-204 余项：aria 标签守卫 / 列表时间列截断全文 / glide / 组件阶梯评估；Q-205、Q-206；长函数清理；测试债务；cpui 官方语法对齐等）；开工前先清点债务与未决项。
2. 新任务先建 Q 行/认领 Phase 工作单元，先读官方文档 + Winc/plinth 先例 + 后端归属判定。
3. 安装版重建待所有者后续统一通知（本轮明确暂不构建）。

## 风险 / 待留意

- **cpui tooltip 与透明覆盖层行**：交互相应层行（canvas 覆盖层接点击）的文本不得直接挂 `.tooltip()`，否则文本成装饰抢按压；全文 tooltip 必须挂真实命中响应（`ui.tooltip(&响应, 全文)`）。
- **守卫整文件豁免**：`OVERLAY_OWNERS` 7 文件在 `truncated_text_keeps_full_tooltip` 中整体豁免，这些文件新增截断文本需人工走响应级 tooltip；后续可细化。
- **全量并行偶发失败**：本轮 1 条 links 测试单跑通过；已记 roadmap §3.1。
- `check-size` 既有 `briefs/`（82 文件）与 `tmp/`（>20 文件）提醒仍有效。
