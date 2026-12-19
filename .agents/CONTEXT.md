# 会话交接接口

> 模板文件：每轮会话末尾**重写**，不追加式累加（不超过 150 行，规则见 `.agents/README.md`）。

- 更新：2026-12-19 · 会话主题：**Phase-11 W0 模型规则与事务（aimio-richtext 实现 + 单测/fuzz）** · 分支 `main`。

## 当前状态（以 roadmap 为准）

- 治理级别：T2（标准）· 模板版本：v2.1；Phase-1~10、Q-154~Q-164 已闭环；当前版本 0.1.0 未升版。
- **Phase-11 W0 已完成（2026-12-19，模型层，AI 自测通过）**：
  - 新增 `aimio-richtext` 模块：`flow`（Enter/Tab/Backspace 列表/引用/代码块/任务结构规则）、
    `convert`（顶层转换矩阵/cleanup/插入块）、`rules`（半角+全角块级输入规则、两步撤销）、
    `search`（find/replace/replace_all、10,000 上限）、`clipboard`（选区 Markdown 切片与表格
    TSV/GFM）、`callout`；扩展 `paste`/`source`/`edit`/`mutation`/`history`/`import`/`inline`；
    `history` 增 `pending_marks`、`revision` 与 Phase-11 façade。
  - 大文件按目录拆分（`flow/`、`convert/`、`edit/`、`history/`；语义哈希拆到 `hash.rs`）以过
    `check-size` 600 行源文件上限。
  - 往返修正：`Break` 在段落首尾/相邻/表格单元格输出 `<br>`；独立 `<br>` 块导入为仅含 Break 的
    Paragraph；行内对象 run 不参与同 marks 合并（相邻同类型对象保持独立 run）；`import` 归一空任务项
    与空容器子段落、递归刷新 `origin_hash`。
  - 新增测试：`tests/phase11_structure.rs`（20）、`phase11_search.rs`（6）、`phase11_paste.rs`（5）、
    `phase11_clipboard.rs`（5）；`tests/fuzz.rs` 扩到 21 类操作（结构/转换/插入/结构化粘贴/替换）。
  - 文档：`crates/aimio-richtext/README.md`、`docs/design/specs/phase-11/01-ui-interaction.md §9`
    （W0 实施记录）、`CHANGELOG.md`、`roadmap §1.1` 已同步；W0 尚未接线 `aimio-app`（W1 起）。
- 下一阶段：**W1 结构编辑/块转换/pending/链接**（UI 路由与快捷键接线）。
- 上一阶段：Phase-10 W0~W7 已全部验收（Q-164 修复 25 项已提交 `9494e52` 并重建安装版）。

## 本轮验证证据（2026-12-19）

- 代码/测试（passed）：`cargo test -p aimio-richtext --locked`（全部包内测试绿，含 4 个 phase11 文件
  与 fuzz）；`cargo test --workspace --locked` 全绿；`cargo clippy --workspace --all-targets --locked
  -- -D warnings` 通过；`cargo fmt --all -- --check` 通过。
- 文档/仓库门禁（passed）：Git Bash `scripts/check-size` 全通过（仅 briefs/tmp/CONTEXT 提醒）、
  `scripts/check-secrets` 通过（229 文件）。
- 未运行（not run）：`cargo xtask selfcheck --perf --shots`（W5 全量门禁项，本轮 W0 不涉及 UI）。
- 本轮工作区改动尚未提交（如已提交见下一条 git log）；下一轮开工先 `git status` / `git log -3` 确认。

## 认知边界与待核对项

- W1 开工前：核对块转换快捷键 `mod-alt-0..6` 在 cpui 的键位写法与 AltGr 冲突（冲突则保留菜单入口、
  改默认键位或留空并记实施记录）。
- W3 开工前：核对 cpui 浮层/裁剪/滚轮 API（`popover`/`floating_panel`/`overlay_for`/painter 裁剪）；
  做表格单元格 `<br>` 在预览/编辑页换行与行高的小探针（模型层已实现 `<br>` 往返）。
- Phase-11 范围外 backlog（记录于 roadmap）：自动转义/自动编号/智能缩进、拖拽/跨选/多表/拖入图片、
  颜色/字号/下划线、系统级 HTML 剪贴板、HTML 内联样式/远程图片/注释、Definition/Raw 可视化编辑等。
- 治理提醒：briefs 68 > 30、tmp 59 > 20 为本地目录软提醒，由所有者自管。

## 下一步会话（建议直接开始）

1. 先读 `.agents/CONTEXT.md`、`docs/design/specs/phase-11/00-wysiwyg-writing-flow.md` §4 与
   `01-ui-interaction.md` §5，确认 W1 任务单元与交付形态。
2. 从 W1 结构编辑/块转换/pending/链接开工：先做 cpui 快捷键/AltGr 核对，再在 `aimio-app` 接线
   `flow`/`convert`/`rules`/`history` façade 并补 Harness 行为/布局测试。
3. 每批改动后跑 `cargo fmt/clippy/test -p aimio-richtext`（及涉及 app 的测试），W5 再跑全量
   `--perf --shots`、文档回填、阶段报告与安装版构建（默认不升 0.1.0）。
