# 会话交接接口

> 模板文件：每轮会话末尾**重写**，不追加式累加（不超过 150 行，规则见 `.agents/README.md`）。

- 更新：2026-12-19 · 会话主题：**Phase-11 W2 编辑页查找/替换接入 `aimio-app`** · 分支 `main`。

## 当前状态（以 roadmap 为准）

- 治理级别：T2（标准）· 模板版本：v2.1；Phase-1~10、Q-154~Q-164 已闭环；当前版本 0.1.0 未升版。
- **Phase-11 W0 已完成（2026-12-19，模型层，已提交 `fff2029`，AI 自测通过）**：
  - `aimio-richtext` 新增 `flow`/`convert`/`rules`/`search`/`clipboard`/`callout` 并扩展编辑/历史/导入导出；
    详见 `docs/design/specs/phase-11/01-ui-interaction.md §9`。
- **Phase-11 W1 已完成（2026-12-19，UI 层，已提交 `69ad6c3`，AI 自测通过）**：
  - 结构编辑/输入规则/块转换/pending/跨叶格式/链接面板/右键菜单分组/快捷键门控；块转换快捷键因
    Windows AltGr 冲突默认留空可录制；详见 §9。
- **Phase-11 W2 已完成（2026-12-19，UI 层，AI 自测通过，本轮提交）**：
  - 新增 `richtext/find.rs`：`FindEdit`（`open/replace_open/query/replacement/results/current/
    searched_query/searched_revision/focus_query/bar_focused/scroll_pending` + 按叶 `marks` 索引）；
    仅 query 或 `editor.rev()` 变化时调 `aimio_richtext::search::find` 重算，查询变化 current 归零、
    其余 clamp；`RichEditorState.find` 在 `focus_reset` 清理。
  - 高亮：`paint.rs` 主文本绘制传 `find::Highlights`，`find::paint_line_highlights` 按可见叶 range 叠加
    背景（其它 `HIGHLIGHT_CURRENT.alpha(0.22)`、当前实色 `0xfab818`；不改 layout 缓存；源码框/对象无命中）。
  - 跳转/替换：`find::scroll_to_match` 按命中起点 `DocPos` 几何（估算布局走块 y）调一次滚动不改选区；
    `replace_current` 用模型 `replace_match`（独立步）后按 caret 定位替换点之后下一个命中；`replace_all`
    用模型 `replace_all`（一步撤销）；失败 toast `richtext-edit-unsupported`；上限 10,000 时计数旁 `+`
    与 `editor-search-truncated` tooltip。
  - 查找条：`editor/find_replace.rs` 抽共享 `render_find_bar`/`FindBarState`/`FindBarAction`（查询/计数/
    上一下一/展开替换/替换当前/全部/关闭）；条件聚焦查询框；源码查找改用 `aimio_richtext::search::
    find_ranges` 单一算法真源，旧单测保留并改调；编辑页条在滚动区底部 `px(24).pb(12)`（与源码同布局）。
  - 快捷键/焦点：`shell/shortcuts.rs` 的 Find/Replace 门控：`is_editing_page()` → `rich_toggle_find/
    replace`，否则 `editor_visible` 走原 `toggle_find/replace`；两套状态互不污染。Esc 仅在查找条输入框
    聚焦（`bar_focused`）时由查找条消费并回焦编辑区；编辑区聚焦且条开时 `input.rs` Esc 关条并 `refocus`。
    共享外壳新增（additive）：查询框 Shift+Enter=上一个、替换输入 Enter=替换当前；源码旧行为回归通过。
  - i18n：zh-CN/en-US `editor.ftl` 增 `editor-replace-current`/`editor-replace-toggle`/
    `editor-search-close`/`editor-search-truncated`。
  - 文档同步：`specs/phase-11/01-ui-interaction.md §9` W2 实施记录、`architecture/02-app-modules.md`、
    `crates/aimio-app/AGENTS.md`、`CHANGELOG.md`、`roadmap §进行中`。
- 下一阶段：**W3 浮动工具栏、斜杠菜单与表格修复**（`richtext/toolbar.rs`、`slash.rs`；宽表横滚/裁剪/
  滚动条拖动、方向键同列、单元格 `Shift+Enter` 探针；`tests_phase11` Harness + 布局断言 + 亮暗 shot）。
- 上一阶段：Phase-10 W0~W7 全部验收（Q-164 修复 25 项并重建安装版）。

## 本轮验证证据（2026-12-19，W2）

- 代码/测试（passed）：新增 `richtext/tests_phase11_find.rs` 4 题（Ctrl+F/H 门控/布局互不污染/Esc 回焦；
  可见叶匹配/跳过行内对象与公式源码框/代码块与表格单元格/10,000 上限 `+`；当前实色与其它淡色像素断言/
  Enter 与 Shift+Enter 跳转滚动/不改选区；替换当前/全部一步撤销与中文替换/无命中 toast）；`cargo test
  --workspace --locked` 全绿（`aimio-app` lib 406 passed，含 4 新题；`source_editor` 10 passed；各 crate 全过）。
- 门禁（passed）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D
  warnings`（本机 sccache 包装 clippy 失败时先 `Remove-Item Env:RUSTC_WRAPPER`）、Git Bash
  `scripts/check-size`（仅 briefs/tmp 本地目录软提醒）、`scripts/check-secrets`（229 文件）。
- 未运行（not run）：`cargo xtask selfcheck --perf --shots`（W5 全量门禁项）；真机目测/安装版构建本轮不做。
- 本轮改动提交在 `main`（不推送；hash 以 `git log -1` 为准），工作区应干净。

## 已知边界与待核对项

- 查找条为底部行式外壳（非浮层）；命中上限 10,000 时只替换已收集命中并在计数旁 `+` 提示。
- 源码查找条新增 Shift+Enter 上一个/替换输入 Enter 替换当前/Esc 关条（additive，原 Enter/按钮/全部替换
  行为不变）。
- W1 快捷键：块转换默认未绑定（AltGr 冲突），需设置页录制；右键自定义分组行未进上下键循环。
- W3 前仍待核对：cpui 浮层/裁剪/滚轮 API（`popover`/`floating_panel`/`overlay_for`/painter 裁剪）；
  表格 `<br>` 编辑页折行/行高探针（W0 模型已 `<br>` 往返，W1 已加单元格 Shift+Enter Harness）。
- Phase-11 范围外 backlog 见 roadmap；briefs 68 > 30、tmp 59 > 20 为本地目录软提醒，由所有者自管。

## 下一步会话（建议直接开始）

1. 先读 `.agents/CONTEXT.md`、`docs/design/plans/phase-11-wysiwyg-writing-flow.md` W3 行、
   `specs/phase-11/00-wysiwyg-writing-flow.md §4.1/§4.8`、`01-ui-interaction.md §5.4/§5.5/§6`。
2. 开工前按官方优先核对 cpui `popover`/`floating_panel`/`overlay_for`/滚轮/裁剪与 Winc/plinth 先例；
   再实现 `toolbar.rs`/`slash.rs` 与表格横滚/方向键同列/单元格 `<br>` 探针，并补 Harness 布局/像素断言。
3. 每批跑 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
   `cargo test --workspace --locked`、Git Bash `scripts/check-size` / `scripts/check-secrets`；W5 才跑
   `cargo xtask selfcheck --perf --shots`，不升 0.1.0。
