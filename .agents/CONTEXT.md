# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Q-203 焦点环/组件阶梯 + Q-204 UI 统一标准体系与动效库补齐（标准已落，接线/CLI 列 backlog）；Q-199/Q-200/Q-202/Q-203/Q-204 待所有者实机验收** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-199 / Q-200 基础编辑与编辑会话闭环：已提交（`5eb5e91`、`0e26d4e`、`1ccd597`），待实机验收**：
  - 编辑态保留行尾空白（光标逐格前进，阅读态仍 trim）；定界符转换后退出新格式、闭字符跳过、转换后 Backspace 还原字面、空配对退格整对删、Tab 跳出配对（代码块除外）。
  - 编辑→阅读立即同源刷新；新建文档为内存草稿（直接编辑态聚焦、不写盘/不进最近），首次保存才写盘并登记。
- **Q-202 输入框统一：已提交（`94fc8f1`），待实机验收**：`ui/input.rs::TextField` + `frame`（聚焦 1px accent 发丝线）；全仓 `ui.text_input` 清零；守卫 `raw_text_inputs_go_through_design_system` + `tests/input_focus_style.rs` 像素断言。
- **Q-203 焦点环/组件阶梯：已提交（`e90e131`），待实机验收**：AD-0022 + `component-standards.md`；cpui 快照 `focus_ring_width` 默认 3→应用 1、`ring=accent`（6 文件补丁登记 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`）；`manual_focus_rings_are_forbidden` 守卫；原生按钮/自定义导航行 1px accent 环像素断言。
- **Q-204 UI 统一标准体系与动效库补齐：本轮提交（标准 + 硬编码归一 + 预设/守卫）；待所有者验收**：
  - 标准体系唯一入口 `docs/design/ui/component-standards.md` §0 地图：组件/状态/**面板五型**/颜色/**悬停**/引用/守卫；新增 `motion-standards.md`（时长档唯一真源：quick 0.12 / fold·panel ≈0.20 / scroll 0.32 / enter 0.36 / exit 0.34 / switch 0.28；效果→预设表）、`action-standards.md`（一个动作一套注册、CLI T0~T3 分层、快捷键口径、现状覆盖矩阵）；`typography.md` 字号四档 {11,13,17,20} + 界面字重仅 400；`layout-standards.md` §6 间距/行距/对齐；`icon-system.md` 对齐。
  - 动效库：`ui/motion` 新增 `panel` / `slot` / `glide` / `panel_seconds` / `SCROLL_SECONDS`；`quick_open` 入场接 `panel`；`scroll_motion::JUMP_DURATION` 引用 `SCROLL_SECONDS`。
  - 归一：`tokens::nav_fill` 改为 `row_fills` 同源（**亮暗悬停/选中值有变化，需实机目视确认**）；设置页 3 处 `font_medium` 移除、标题用 `font_size_heading`；侧栏「设置」标题 15→17；文件列表行名 13；选区工具栏阴影统一 16,4。
  - 守卫：`ui_font_weights_are_uniform`（除品牌 logo 外禁 `font_medium/bold/semibold`）、`manual_motion_timings_are_forbidden`（白名单 `ui/motion`、`workspace/outline.rs`、`workspace/sidebar/tree.rs`、`workspace/reading_base/shell.rs`）。
- **Q-204 未闭环（已入 roadmap/backlog，不得只做标准不落地）**：面板进入退出接 `panel`（`menu_system`/`popup_list`/`selection_toolbar`/自绘模态/侧滑）；高亮/光标接 `glide`；统一浮层宿主（Q-201，G-01）；**Q-205** 动作注册表统一 id + CLI `edit`/`batch`/`export` + 导出/块删除复制等快捷键可录制；**Q-206** `workspace`/`translate`/`settings` 命令与 T3 GUI-bridge 登记 + 自动检查。
- **编辑功能闭环总表 `docs/design/ui/editing-flow-checklist.md`**：Q-201（隐藏面板统一浮层：链接/行内图片/callout 头部/代码语言/查找替换）仍为 backlog 首项；裸态审计见 `research/34`。

## 证据 / 门禁

- Q-204：`cargo fmt --all`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（95 target，0 失败，日志 `%TEMP%\aimio-q204-test.log`）、`bash scripts/check-size`、`bash scripts/check-secrets` 通过；**未跑 `selfcheck --shots`**（本轮无布局改版，阴影/字号变化小，建议实机验收时补看）。
- Q-203：全仓测试、fmt/clippy、structure_guard/input_focus_style 通过；未单独跑 `selfcheck --shots`。
- Q-199/Q-200/Q-202：见前轮记录（全仓测试 + fmt/clippy + check-size/secrets + `selfcheck --shots`）。

## 下一步

1. 所有者实机复验（未验收前不重建安装版）：Q-199/Q-200（新建自动编辑不落盘、保存才写盘、编辑↔阅读同步、行尾空格、输入辅助退出/回退/Tab/空配对退格）；Q-202（设置/链接等输入框聚焦仅 1px 蓝色发丝线）；Q-203（Tab 到按钮/导航行/自绘控件均为 1px 蓝色发丝环）；Q-204（设置页侧栏标题 17、对话框标题无加粗、列表行名 13、侧栏/菜单/列表悬停与选中底色亮暗观感、选区工具栏/菜单阴影一致）。
2. 验收合格后重建安装版 `cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（0.1.0 不升），回填 CHANGELOG / roadmap / CONTEXT。
3. 下一轮优先 **Q-201 统一浮层宿主**（遮罩/锚定/翻转/外点/Esc/回焦/亮暗/无障碍/几何测试，进出场直接用 `motion::panel`/`slot`），迁链接/行内图片/callout/代码语言/查找替换（富编辑+源码）；同时把 `menu_system`/`popup_list`/`selection_toolbar`/自绘模态/侧滑接入 `panel`（Q-204 迁移）。高亮/光标 `glide` 随后。再排 Q-205 动作注册表与 CLI 主命令。
4. `settings-models.md` 仍为草案（含历史 960/两栏过期描述），只能取现行 512 单栏对话框决策进入 `component-standards` §5；勿当绑定合同。

## 风险 / 待留意

- Q-204 改了 `nav_fill` 数值（亮暗导航行 hover/selected 与旧值不同）；如所有者认为暗色选中过重，改 `tokens::row_fills` 一处即可全局生效，但需同步改 `component-standards.md` §7 与 guards 期望。
- 平移/高亮/光标预设已提供但未接线（`slot`/`glide` 标 `#[allow(dead_code)]`）；迁移时删除标注。
- 动效守卫白名单里的 4 个文件仍手写 `Motion::new`/`animate_with`（大纲跟随、侧栏树折叠、正文跳转），迁移到 `ui/motion` 出口后收窄白名单。
- 新建草稿未保存前不落盘/不进最近是现行口径；输入框标准只覆盖文本输入，其它控件焦点环已由 Q-203 统一，但 `ui.button` 以外的自绘控件新增时须守 `manual_focus_rings_are_forbidden`。
- 本机 plinth GPL-3.0-or-later 只读思路禁复制；`bash` 用 Git Bash 路径（`C:\Program Files\Git\bin\bash.exe`）。
- check-size 的 briefs（82>30）/tmp 为既有限制提醒（briefs 由所有者自管）；全仓测试并行偶发 flake 见 roadmap 风险簿。
