# 会话交接接口

> 模板文件：每轮会话末尾**重写**，不追加式累加（不超过 150 行，规则见 `.agents/README.md`）。

- 更新：2026-12-19 · 会话主题：**Phase-11 W3 浮动工具栏、斜杠命令与表格修复** · 分支 `main`。

## 当前状态（以 roadmap 为准）

- 治理级别：T2（标准）· 模板版本：v2.1；Phase-1~10、Q-154~Q-164 已闭环；当前版本 0.1.0 未升版。
- **Phase-11 W0 已完成（`fff2029`，模型层，AI 自测通过）**：
  - `aimio-richtext` 新增 `flow`/`convert`/`rules`/`search`/`clipboard`/`callout` 并扩展编辑/历史/导入导出；
    详见 `docs/design/specs/phase-11/01-ui-interaction.md §9`。
- **Phase-11 W1 已完成（`69ad6c3`，UI 层，AI 自测通过）**：结构编辑/输入规则/块转换/pending/跨叶格式/
  链接面板/右键菜单分组/快捷键门控；块转换快捷键因 Windows AltGr 冲突默认留空可录制。
- **Phase-11 W2 已完成（`3b5a8f6`，UI 层，AI 自测通过）**：`find.rs`、底部查找条共享外壳、命中高亮、
  跳转/替换当前/全部、快捷键与 Esc 门控、源码查找改调 `aimio_richtext::search::find_ranges`。
- **Phase-11 W3 已完成（2026-12-19，UI 层，AI 自测通过，本轮提交）**：
  - 新增 `richtext/toolbar.rs`：`ToolbarState { dismissed, convert_open, first, seen }`；非空选区/聚焦/
    非拖选/非源码框时显示选区浮动工具栏（Bold/Italic/Strikethrough/Highlight/InlineCode/Link + Convert ▾）。
    自绘非聚焦 canvas 按钮（`Role::Button` + tooltip + aria label，按下时 `ui.focus(canvas)` 防丢焦点）；
    `Ui::overlay(Place::At)` 窗口坐标，选区首行居中并 clamp 正文列/窗口，上方空间不足翻到下方；激活态按
    选区内全部可见文本（链接全在 link run）；Convert 下拉复用 `menu_groups::convert_choices` +
    `run_block_target`；Esc 仅收起浮条保留选区/焦点直到选区变化。
  - 新增 `richtext/slash.rs`：顶层 Paragraph/Heading 行首或空白后输入 `/` 触发；17 候选（正文/标题 1~6/
    无序/有序/任务/引用/提示块/代码块/公式块/表格/分隔线/图片），按 id/中文/英文/拼音别名子串过滤；
    `↑↓` 循环、Enter/Tab 确认（`cleanup=[trigger, caret)` 一步 Structure 撤销）、Esc 关闭、点击确认、
    无匹配行；锚定 `/` 光标行翻转/clamp，最大高度视口 60% 内部滚动保持选中可见；列表/引用/表格/代码块/
    源码框内不触发。`validate` 读取 `editor.doc` live 文本（同帧 display 尚未重建）；`callout` 用
    `insert_block(Callout, cleanup)`。
  - 新增 `richtext/popup.rs`（共用 32px 行自绘弹层：`Role::MenuItem`、外部点击遮罩、非聚焦、滚动索引）
    与 `table_scroll.rs`（宽表每表偏移、滚动条几何/绘制/拖动、横向 delta/Shift+滚轮、`ensure_cell_visible`）。
  - 表格：`TableMetrics`/`TableBox` 增 `content_w/viewport_w/scrollable/offset_x`，
    `RichEditorState.table_hscroll/table_drag`（`focus_reset` 清）；`paint_table.rs` 按视口裁剪网格/表头/
    边线并画表底滚动条；`paint.rs` 拆出 `paint_inline.rs`（596→约 490 行），表格单元格文本/选区/高亮/
    对象/光标按字形手动裁剪；`geometry.rs` 命中/光标应用偏移；`navigate.rs` 单元格内 `↑↓` 同列移动
    （Shift 保留 anchor 跨格选区；表头/末行越界到相邻可编辑叶）；`input.rs` 接入表格拖动/滚轮与斜杠键
    盘拦截；`scroll_caret_into_view` 调 `ensure_cell_visible`。
  - i18n：zh-CN/en-US `editor.ftl` 增 `richtext-slash-empty`。
  - `<br>` 探针：导出/重导入往返一致，编辑页单元格折 2 行且行高增长；**锁定阅读预览把单元格 `<br>`
    渲染为空格（"x z"）而非换行**（登记已知边界，预览管线本轮不改，编辑页 Shift+Enter 保留）。
  - 测试：新增 Harness `tests_phase11_w3.rs`（4 题）+ `tests_phase11_w3_table.rs`（4 题）；`tests_w4`
    在 Shift+Tab 选区后点表头前补 Esc 收起浮条。文档同步：`specs/phase-11/01-ui-interaction.md §9`、
    `architecture/02-app-modules.md`、`crates/aimio-app/AGENTS.md`、`CHANGELOG.md`、`roadmap §进行中`。
- 下一阶段：**W4 剪贴板与复杂块 UI**（Markdown/TSV 粘贴/复制序列化矩阵、粘贴为纯文本/源码框粘贴、
  行内公式浮层实时预览、图片/引用图面板、代码块语言 pill/复制按钮点击、callout 类型/标题面板与右键转
  提示块、frontmatter 展开/编辑/折叠；`tests_phase11_w4*` + 既有 `tests_w4` 更新）。
- 上一阶段：Phase-10 W0~W7 全部验收（Q-164 修复 25 项并重建安装版）。

## 本轮验证证据（2026-12-19，W3）

- 代码/测试（passed）：`cargo test --workspace --locked` 全绿（`aimio-app` lib 414 passed，含 W3 新增 8 题；
  `source_editor` 10 与各 crate 全过）；`cargo fmt --all -- --check`、`cargo clippy --workspace
  --all-targets --locked -- -D warnings`（本机 sccache 包装 clippy 失败时先 `Remove-Item Env:RUSTC_WRAPPER`）、
  Git Bash `scripts/check-size`（仅 briefs/tmp 本地目录软提醒）、`scripts/check-secrets`（229 文件）通过。
- 未运行（not run）：`cargo xtask selfcheck --perf --shots`（W5 全量门禁项；W3 亮暗 shot 未单独产出）；
  真机目测/安装版构建本轮不做。
- 本轮改动提交在 `main`（不推送；hash 以 `git log -1` 为准），工作区应干净。

## 已知边界与待核对项

- 单元格 `<br>`：预览阅读页显示为空格，非硬换行（模型往返/编辑页折行与行高成立）；W5 报告如实登记。
- 浮动工具栏会遮挡选区上方正文（标准悬浮行为）；Esc 收起或点击别处。源码框内不显示。
- 表格横向滚动：仅指针位于可滚表视口内消费（横向 delta 或 Shift+纵向滚轮，抵消页面滚动）；表内普通
  纵向滚轮仍滚页面。转换下拉 12 项在极矮窗口下无内部滚动（斜杠菜单有滚动）。
- W1 快捷键：块转换默认未绑定（AltGr 冲突），需设置页录制；右键自定义分组行未进上下键循环。
- W4 前仍待核对：cpui 行内公式浮层/裁剪/焦点与 `menu_system` 关系（W3 已确认自绘非聚焦 canvas +
  `Ui::overlay` 可行）；W4 公式浮层可沿用该模式或 `menu_system::custom`。
- Phase-11 范围外 backlog 见 roadmap；briefs 68 > 30、tmp 59 > 20 为本地目录软提醒，由所有者自管。

## 下一步会话（建议直接开始）

1. 先读 `.agents/CONTEXT.md`、`docs/design/plans/phase-11-wysiwyg-writing-flow.md` W4 行、
   `specs/phase-11/00-wysiwyg-writing-flow.md §4.5~4.7/§4.9`、`01-ui-interaction.md §5.2/§5.6/§7 W4`。
2. 开工前核对 cpui 浮层与剪贴板能力（沿用 W3 的 `Ui::overlay` + 非聚焦自绘模式；`aimio-richtext` W0 已备
   `paste_markdown`/`selection_markdown`/`set_inline_math`/`set_callout_head`/`set_code_language` 等 façade）。
3. 每批跑 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
   `cargo test --workspace --locked`、Git Bash `scripts/check-size` / `scripts/check-secrets`；W5 才跑
   `cargo xtask selfcheck --perf --shots`，不升 0.1.0。
