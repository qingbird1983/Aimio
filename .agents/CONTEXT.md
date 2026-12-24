# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Q-199~Q-204 已获所有者验收；细节修订（资料库面包屑字号 + 设置页下拉对齐原生/统一 160）待复验；安装版待复验后重建** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **所有者 2026-12-24 已验收通过 Q-199 / Q-200 / Q-202 / Q-203 / Q-204**；安装版尚未重建（本轮细节修订待复验后一起重建；其它视觉微调/组件选用问题所有者明确以后再单独调）。
- **本轮细节修订（提交待补，待复验）**：
  - 资料库顶栏进入目录后的面包屑字号 12→13，与根视图标题「资料库」一致（`gallery/breadcrumb.rs`）。
  - 设置页下拉改为同页统一宽 `uniform_select_width`（最小 160；按本页全部选项文本取最大需求，原生与自研同宽；通用页语言+启动时打开；翻译页免费源/模型商/模型按最长模型名一起加长，不截断/不挤对勾、切分支不跳宽）；自研公共外壳 `select_trigger` 对齐原生：`surface` 底、Medium 内边距 12/gap 8、悬停 `border_strong`、键盘焦点 1px accent 发丝环、展开态 1px accent 边框（`menu_system::dropdown` 打开补重绘）；三角 `select_chevron`（10×6/1.5 笔画 muted_foreground）与对勾 `select_check`（10×8/1.5 笔画 accent）按原生几何；自研菜单行 `menu_row` 勾选改 accent；选项行 px 8 / radius_sm。
  - 新增测试：`ui::components::tests::{uniform_select_width_grows_for_long_labels_and_keeps_the_floor, select_marks_use_muted_chevron_and_accent_check}`、`input_focus_style::self_built_dropdown_focus_and_open_border_match_native_select`、`gallery::roots_tests::gallery_breadcrumb_keeps_the_library_title_font_size`、`layout` 旧测试加同宽/同高/右缘断言 + `settings_translation_free_source_dropdown_matches_select_width` + `settings_translation_provider_and_model_selects_share_uniform_width`。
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

- 细节修订：`cargo fmt --all`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（95 target，0 失败，日志 `%TEMP%\aimio-select-polarity-test2.log`；首跑已知偶发 `list_page_snapshots_stay_list_for_workspace_and_roots` 并行失败，单跑通过后全量通过）、`cargo xtask selfcheck --shots`（全 PASS）、`bash scripts/check-size`、`bash scripts/check-secrets` 通过。
- Q-204：`cargo fmt --all`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（95 target，0 失败，日志 `%TEMP%\aimio-q204-test.log`）、`bash scripts/check-size`、`bash scripts/check-secrets` 通过；**未跑 `selfcheck --shots`**（本轮无布局改版，阴影/字号变化小，建议实机验收时补看）。
- Q-203：全仓测试、fmt/clippy、structure_guard/input_focus_style 通过；未单独跑 `selfcheck --shots`。
- Q-199/Q-200/Q-202：见前轮记录（全仓测试 + fmt/clippy + check-size/secrets + `selfcheck --shots`）。

## 下一步

1. 所有者复验本轮细节修订：资料库进入目录后面包屑字号与根视图「资料库」一致；设置 › 通用 界面语言（原生）与启动时打开（自研）同宽、焦点/展开蓝色发丝线、三角大小与蓝色对勾与原生一致；翻译 › 免费翻译源/模型商下拉同样对齐、模型下拉同宽。
2. 复验合格后重建安装版 `cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（0.1.0 不升），回填 CHANGELOG / roadmap / CONTEXT。安装版当前仍是旧包（未含 Q-199~Q-204 与本轮修订）。
3. 下一轮优先 **Q-201 统一浮层宿主**（遮罩/锚定/翻转/外点/Esc/回焦/亮暗/无障碍/几何测试，进出场直接用 `motion::panel`/`slot`），迁链接/行内图片/callout/代码语言/查找替换（富编辑+源码）；同时把 `menu_system`/`popup_list`/`selection_toolbar`/自绘模态/侧滑接入 `panel`（Q-204 迁移）。高亮/光标 `glide` 随后。再排 Q-205 动作注册表与 CLI 主命令。
4. 其它视觉微调与组件选用问题（所有者在 2026-12-24 明确「以后再单独调」）：按组件阶梯逐项评估设置页/编辑页控件（`component-standards.md` §1）；`settings-models.md` 仍为草案，只能取现行 512 单栏对话框决策，勿当绑定合同。

## 风险 / 待留意

- Q-204 改了 `nav_fill` 数值（亮暗导航行 hover/selected 与旧值不同）；如所有者认为暗色选中过重，改 `tokens::row_fills` 一处即可全局生效，但需同步改 `component-standards.md` §7 与 guards 期望。
- 平移/高亮/光标预设已提供但未接线（`slot`/`glide` 标 `#[allow(dead_code)]`）；迁移时删除标注。
- 动效守卫白名单里的 4 个文件仍手写 `Motion::new`/`animate_with`（大纲跟随、侧栏树折叠、正文跳转），迁移到 `ui/motion` 出口后收窄白名单。
- 新建草稿未保存前不落盘/不进最近是现行口径；输入框标准只覆盖文本输入，其它控件焦点环已由 Q-203 统一，但 `ui.button` 以外的自绘控件新增时须守 `manual_focus_rings_are_forbidden`。
- 本机 plinth GPL-3.0-or-later 只读思路禁复制；`bash` 用 Git Bash 路径（`C:\Program Files\Git\bin\bash.exe`）。
- check-size 的 briefs（82>30）/tmp 为既有限制提醒（briefs 由所有者自管）；全仓测试并行偶发 flake 见 roadmap 风险簿。
