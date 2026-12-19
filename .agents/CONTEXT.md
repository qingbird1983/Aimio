# 会话交接接口

> 模板文件：每轮会话末尾**重写**，不追加式累加（不超过 150 行，规则见 `.agents/README.md`）。

- 更新：2026-12-19 · 会话主题：**Phase-11 W5 收尾与验收** · 分支 `main`。

## 当前状态（以 roadmap 为准）

- 治理级别：T2（标准）· 模板版本：v2.1；Phase-1~10、Q-154~Q-164 已闭环；当前版本 0.1.0 未升版。
- **Phase-11 W0~W5 全部实施完成，AI 自检通过**：
  - W0 `fff2029`（模型规则/事务）、W1 `69ad6c3`（结构编辑/转换/pending/链接面板/右键分组）、
    W2 `3b5a8f6`（编辑页查找/替换/共享查找条）、W3 `d65b17d`（浮条/斜杠/宽表横滚/同列方向键/`<br>` 探针）、
    W4 `de1ccad`（剪贴板/公式浮层/图片·引用图面板/代码 chrome/callout/frontmatter 展开编辑）。
  - W5（本轮，待提交）：全量门禁 + `cargo xtask selfcheck --perf --shots` 通过；亮暗截图生成并自查；
    无障碍与自绘控件语义复核并补 `richtext/chrome_ui.rs`（透明非聚焦 `Role::Button` overlay + aria label +
    tooltip：代码卡语言 pill、复制代码/已复制代码、callout 头、frontmatter 展开/折叠、行内公式/图片/引用图
    胶囊；按视口 `ys.partition_point` 只收集可见块；动作与画布路径一致；`input.rs` 移除重复命中分支）；
    `inline_panels.rs` 公式浮层预览 canvas 增 `Role::Image` + `richtext-inline-math-preview`；i18n 增
    `richtext-code-copied`、`richtext-frontmatter-expand/fold`、`richtext-inline-math-preview`。
    新增 Harness `tests_phase11_w5.rs` 1 题（chrome 按钮角色/名称/点击、frontmatter 展开折叠、callout 面板、
    语言面板、复制标签切换/回退、公式/图片胶囊名称与面板、浮条/下拉、公式预览 Image、斜杠 MenuItem）；
    `tests/code_block.rs` 4 题改 `common::wait_until` 修复后台解析竞态 flake；阶段报告
    `docs/design/specs/phase-11/report.md` 完成，文档/CHANGELOG/roadmap/§9/architecture/AGENTS/README 同步。
- 下一阶段：**所有者实机验收 Phase-11 W5**（见报告 §6 清单）；验收合格后按惯例构建安装版
  `cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
  `dist\aimio-md-0.1.0-setup.exe`（沿用 0.1.0 不升版），然后可将 Phase-11 移至已完成/已验收并提交收尾文档。

## 本轮验证证据（2026-12-19，W5）

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`
  （先清 `RUSTC_WRAPPER`）、`cargo test --workspace --locked`（`aimio-app` lib **421 passed**）全过。
- `cargo xtask selfcheck --perf --shots` 全 PASS（五连门禁 + 性能 + 9 页标准自检图）。
- 性能（release，1300×820 亮色）：200KB `wysiwyg_200k` open 150.8ms / steady p95 1.56ms / scroll p95 3.90ms
  (max 4.00) / type p95 9.98ms (max 14.45) —— p95 ≤16.7ms PASS；独立复跑区间 1.56~2.33 / 3.53~4.55 /
  9.98~12.26ms，略高于 Phase-10 基线 1.41/2.55/9.23（+0.15/+1.35/+0.75ms）但预算内（报告 §3 如实登记
  偏差）；`wysiwyg_code` 25.9/0.47/2.38/9.19ms PASS；1MB heavy open 2260.1ms（≤4s）、scroll p95 21.23ms
  （≤50ms）PASS、type p95 53.56ms（heavy 边界）；`gallery` p95 1.9ms。
- 亮暗截图：`tmp/shots/selfcheck/`（9 页亮色）；`tmp/shots/w5/light|dark/`（9 页暗色 +
  `wysiwyg.png` / `wysiwyg-w5.png` 用 `tmp/shots/w5/w5-mini.md` 综合样张）逐张自查通过。
- `scripts/check-size`（仅 briefs/tmp 本地软提醒）、`scripts/check-secrets`（230 文件）通过。
- **not run**：所有者实机验收、安装版构建（按流程待验收合格后执行）。

## 已知边界与待核对项

- 无障碍：编辑区为单 canvas `MultilineTextInput`（label + value；>256KB 截断 64KB 前缀）；chrome 透明按钮
  为非聚焦 canvas（有 Role::Button/aria label/tooltip，但不等同 Tab 焦点控件）；表格横向滚动条无独立
  ScrollBar 节点（键盘方向键/Tab 自动滚入可见列）；完整读屏逐块编辑语义不作硬验收。
- 性能：200KB steady/scroll/type p95 高于 Phase-10 记录但仍 ≤16.7ms 预算；1MB 输入 p95 ~65ms、打开 2.36s
  为 heavy 口径已知边界（未做块级增量 rebuild/后台导入）。
- 交互边界：单元格 `<br>` 在锁定阅读预览渲染为空格（模型/编辑页正常）；浮动工具栏遮挡选区上方正文
  （Esc 收起）；空 frontmatter raw 删除静默保持原值；非法 YAML 仅原样 raw 保留；转换下拉无键盘循环、
  极矮窗口 12 项无内部滚动；斜杠仅顶层文本块触发；公式浮层外点取消仅遮罩实现（Harness 覆盖 Esc）。
- Phase-11 范围外 backlog 见 roadmap；briefs 68 > 30、tmp 59 > 20 为本地目录软提醒，由所有者自管。

## 下一步会话（建议直接开始）

1. 先读 `.agents/CONTEXT.md`、`docs/design/specs/phase-11/report.md` §6 验收清单与 §5 边界。
2. 等所有者实机验收结论：若发现问题按清单定位修复并重跑 `cargo test --workspace --locked` 与
   `cargo xtask selfcheck --perf --shots`；若通过则按惯例构建安装版（不升版本号、不推送除非要求），
   更新 roadmap（Phase-11 → 已完成/已验收）、CHANGELOG 补实机验收与安装版记录，再提交。
3. 闭环节奏：每批改完跑 fmt/clippy/test/check-size/check-secrets；大改才重跑完整 selfcheck。
