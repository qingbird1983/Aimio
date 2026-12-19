# 会话交接接口

> 模板文件：每轮会话末尾**重写**，不追加式累加（不超过 150 行，规则见 `.agents/README.md`）。

- 更新：2026-12-19 · 会话主题：**Phase-11 W4 剪贴板与复杂块 UI** · 分支 `main`。

## 当前状态（以 roadmap 为准）

- 治理级别：T2（标准）· 模板版本：v2.1；Phase-1~10、Q-154~Q-164 已闭环；当前版本 0.1.0 未升版。
- **Phase-11 W0~W3 已完成**（`fff2029` 模型规则与事务、`69ad6c3` 结构编辑/转换/pending/链接面板、`3b5a8f6`
  编辑页查找/替换、`d65b17d` 浮动工具栏/斜杠命令/表格横滚与 `<br>` 探针）。
- **Phase-11 W4 已完成（2026-12-19，UI 层，AI 自测通过，本轮提交）**：
  - `richtext/clipboard.rs`：复制/剪切走模型 `selection_markdown`（`geometry.rs` 删手写
    `selected_markdown`/`object_markdown`）；粘贴统一入口 `paste_clipboard(app, raw, plain)`：
    `looks_structured_markdown` → `paste_markdown`，失败/非结构化回退 `editor.paste`，plain 强制纯文本，
    源码框（Math/Html/Image/Frontmatter）走 `source_insert`；IME pasted、右键 Paste/PastePlain 共用。
  - `richtext/inline_panels.rs`：`MathEdit` 改为锚定公式胶囊的 `Ui::overlay(Place::At)` + `Place::Fill`
    遮罩浮层（TeX 输入 autofocus + `MathCache` 实时预览 + 错误行 + 应用/取消），点击胶囊或对象选区 Enter
    打开，Esc/外点取消，`set_inline_math` 一步撤销；浮层改在 `input::handle_input` 前渲染（避免当帧 Enter
    被新输入框当提交）。`ImageEdit` 扩 `ImageKind::{Image, ImageRef}`：图片 url/alt/title；引用图
    identifier/label/alt（shorthand label==identifier 时预填空）；点击胶囊/对象选区 Enter/右键同一入口。
  - `richtext/callout_panel.rs`：`CalloutEdit` 顶部条（应用层分段控件 5 类 + 无、标题输入、应用/取消），
    点击 callout 头或右键「编辑提示块…」打开；提交/清除 `set_callout_head` 一步撤销；普通引用右键「转为
    提示块 ▸」经 `menu_groups::callout_choices` 设默认标题。
  - `richtext/chrome.rs`：代码卡 pill/复制按钮命中、callout 头命中、frontmatter 展开/折叠命中、行内对象
    胶囊 `object_rect_state` 与点击/选区命中。`layout.rs` `BlockLayout` 增 `chrome_pill/chrome_copy/
    chrome_fold`（相对卡片左上，`layout_code.rs` 算、`paint_code.rs` 画、`chrome.rs` 命中）。
  - 代码块：复制按钮常显 `Copy`/1.2s `Check`+成功底色（`copied_code: Option<(id,until_ms)>` 按
    `ui.elapsed` 过期重绘）；pill 点击打开语言面板预填；右键菜单加「复制代码」。
  - frontmatter：`SourceKind::Frontmatter`；`display::collect_display(doc, &expanded_frontmatter)` 展开为
    可编辑源码框（卡片右上折叠按钮收起）；`expanded_frontmatter` 仅 UI 态、`focus_reset` 清、`rebuild` 保留；
    模型 `set_source_block` 拒绝空 frontmatter raw；非法 YAML 原样保留不重解析。`display` 修订戳拆到
    `display_stamp.rs` 守 600 行（`display.rs` 639→约 580）。
  - i18n：zh-CN/en-US 增 `richtext-code-copy-action`、`richtext-image-title-placeholder`、
    `richtext-image-ref-placeholder`/`label-placeholder`/`alt-placeholder`、`richtext-inline-math-error`、
    `richtext-callout-{label,title-placeholder,none,note,tip,important,warning,caution,edit,convert}`。
  - 测试：Harness `tests_phase11_w4.rs`（4 题：复制、结构化粘贴/回退/纯文本/源码框、代码 chrome、公式
    浮层+图片/引用图面板、callout 面板/引用转换）+ `tests_phase11_w4_blocks.rs`（2 题：frontmatter 展开编辑/
    空 raw/非法 YAML/折叠、公式源码框粘贴）；`tests_w4` 图片面板断言改 3 输入。
  - 文档同步：`specs/phase-11/01-ui-interaction.md §9`、`architecture/02-app-modules.md`、
    `crates/aimio-app/AGENTS.md`、`CHANGELOG.md`、`roadmap §进行中`。
- 下一阶段：**W5 收尾与验收**（全量门禁 `fmt/clippy/test` + `cargo xtask selfcheck --perf --shots`；
  `wysiwyg_200k`/`wysiwyg_code`/`wysiwyg_1m` 性能复测并对照 Phase-10 基线；亮暗全页 shot 自查；无障碍复核；
  文档回填含 `crates/aimio-richtext/README.md`、`specs/phase-11/report.md`；A1~A10 逐条证据与所有者实机
  验收后按惯例构建安装版，沿用 0.1.0 不升版）。

## 本轮验证证据（2026-12-19，W4）

- 代码/测试（passed）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked
  -- -D warnings`（先把 `RUSTC_WRAPPER` 清空避免本机 sccache 拦截）、`cargo test --workspace --locked`
  全绿（含 W4 新增 6 题；`aimio-app` lib 420 passed）、Git Bash `scripts/check-size`（仅 briefs/tmp
  本地目录软提醒）、`scripts/check-secrets` 通过。
- 未运行（not run）：`cargo xtask selfcheck --perf --shots`（W5 全量门禁项；W4 亮暗 shot 未产出）；真机
  目测/安装版构建本轮不做。
- 本轮改动提交在 `main`（不推送；hash 以 `git log -1` 为准），工作区应干净。

## 已知边界与待核对项

- 代码块 pill/复制按钮与 frontmatter 折叠按钮为画布内自绘命中区（编辑器 canvas 统一 aria label，无独立
  无障碍按钮节点）；若 W5 无障碍复核要求可补 dialog/overlay 语义或快照补丁。
- 空 frontmatter raw 删除被模型静默拒绝（保持原值）；非法 YAML 仅原样 raw 保留，不显示校验错误。
- 公式浮层外点取消已实现遮罩但 Harness 仅覆盖 Esc 取消；实时预览在浮层内用 `MathCache` 渲染。
- 单元格 `<br>` 在锁定阅读预览渲染为空格（W3 边界，模型/编辑页正常）。
- 浮动工具栏会遮挡选区上方正文；表格横向滚动仅指针在可滚表视口内消费；块转换快捷键默认未绑定。
- Phase-11 范围外 backlog 见 roadmap；briefs 68 > 30、tmp 59 > 20 为本地目录软提醒，由所有者自管。

## 下一步会话（建议直接开始）

1. 先读 `.agents/CONTEXT.md`、`docs/design/plans/phase-11-wysiwyg-writing-flow.md` W5 行、
   `specs/phase-11/01-ui-interaction.md §6/§7 W5`、`specs/phase-11/00-wysiwyg-writing-flow.md` 验收与边界。
2. 跑全量门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
   `cargo test --workspace --locked`、`cargo xtask selfcheck --perf --shots`、Git Bash `scripts/check-size`
   / `scripts/check-secrets`；按 W5 计划写 `specs/phase-11/report.md` 与 A1~A10 证据（passed/failed/
   skipped/not run 分级），补 `crates/aimio-richtext/README.md` 若缺 W4 说明。
3. 所有改动过门禁后提交 `main`（不推送、不升版本）；实机验收与安装版由所有者确认后按惯例执行。
