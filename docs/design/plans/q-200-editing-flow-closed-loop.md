# Q-200 方案：基础编辑与编辑会话闭环

- 状态：已实施（待所有者实机验收）
- 日期：2026-12-24
- 关联：[本仓 AGENTS.md](../../../AGENTS.md) · [phase-20 设计稿](../specs/phase-20/00-editor-strengthening.md) ·
  [standards/11](../standards/11-backend-first.md) · 参考实现 `F:\Warehouse\Github\ArcMD\AGENTS.md`
  「编辑器」小节与 `internal/editor/{autopair,livecompile,liveinline,input}.go`（只参考编辑流程逻辑，不搬 UI/页面文案）
- 何时读：改编辑页输入辅助、光标/选区几何、编辑↔阅读切换、新建文档载入前

## 1. 背景与结论

所有者反馈编辑器「没有一个链路是完整闭环」：键入空格后光标不随空格移动、新建空白文档落在阅读模式、
编辑后立即切回阅读看不到刚输入的字，并指出参考实现 ArcMD 已把编辑流程的完整要求写清。归纳为
**基础编辑闭环**（输入→排版→光标/命中→撤销/回退）与 **编辑会话闭环**（新建→编辑↔阅读→保存/退出）两条链路；
UI 布局与产品页可不同，但流程逻辑按参考实现对齐。

## 2. 现状根因（2026-12-24 核对）

1. **行尾空格**：L1 归一 `paragraph_blocks` 去掉段落首尾空白节点、L3 `wrap_styled`/`inline`/`layout_code_line`
   对行尾空白 `trim_end`，导致行尾空格不进行宽：光标 `caret_rect` 被钳在去空白后的行尾不动，
   直到敲下一个非空格字符才一起跳；行内公式后的尾随空格整段被 L1 丢弃（`caret_rect` 直接缺失）。
2. **编辑↔阅读**：编辑事务只写 `App.editor` 并由 200ms 防抖启动后台解析；阅读页消费 `source_rich`，
   立即锁回阅读时仍是旧解析。后台解析线程没有 `ui.waker()`，静止阅读页也不收割结果。
3. **新建文档**：`create_document` 直接写空文件并 `open_document`，`switch_to` 固定锁回阅读；
   与注释「创建后打开并聚焦编辑器」不一致；空文件在放弃草稿时残留且提前进入最近列表。
4. **编辑辅助退出/回退**（对照参考）：缺 Tab 跳出配对、空配对一次退格删除、转换后紧接退格还原字面原文。

## 3. 方案与改动边界

- **后端口径（核心）**：
  - `semantic::normalize_group(..., editing)`：编辑态保留段落首尾空白节点（阅读态维持裁剪）；L3 行内排版
    `inline::layout` / `layout_built` / `layout_code_line` 与 `wrap_styled` 增加 `keep_trailing`，编辑态保留
    行尾空白计入行宽，阅读态原样修边。调用方传 `editing`/`env.editing`。覆盖普通段落、标题、列表/引用/
    callout/脚注、表格单元格、代码块、公式/HTML/frontmatter/Definition 源码框与行内公式混排。
  - 输入辅助回退：`apply_input_assist` 命中定界符/智能标点时记录 `SmartRollback`（替换区间/字面/样式），
    `RichEditor` 在修订号与光标一致时优先处理退格还原字面原文；空配对退格一次删整对；
    `RichEditor::tab_out_pair` + `inline_rules::enclosing_pair_end` 让 Tab 跳出活动配对（代码块除外）。
  - 富编辑到阅读：`App::flush_rich_to_reading`（锁定阅读/切源码/分栏前调用）立即同步 `editor→source` 并
    以当前富文档更新 `source_rich`、重置阅读排版，后台解析随后补齐大纲/脚注/译文；`reparse_units` 捕获
    `ui.waker()`，解析/补跑完成唤醒下一帧。
- **新建文档与保存**：`create_document` 只规划路径并作为内存草稿载入（不提前创建文件、不记最近）；
  `switch_to` 对草稿载入空白模型并进入编辑态（`Layout::Preview` 解锁 + 聚焦画布，`enter_new_document_editing`）；
  草稿首次 `save`/`save_as` 才写盘、进侧栏与最近；未保存切换/关窗仍走三选确认，取消清草稿载入标记。
- **app 接线**：`richtext/input.rs` Tab 先尝试 `tab_out_pair` 再走表格/普通 Tab；Backspace 走
  `editor.backspace()` 已含回退/空配对；`app.rs/app_init.rs` 增 `ui_waker`/`edit_on_load`/`draft_new`。

## 4. 验收与自验

- 核心 `tests/editing_trailing_space.rs`（4）：编辑态段落/代码块/表格/公式与 Definition 源码框/行内公式尾随空格
  光标逐个前进、软折行逐空格推进、阅读态不把行尾空白计入行宽。
- 核心 `tests/phase20_input_assist.rs`（9）：Q-199 退出格式/闭字符跳过 + Q-200 智能输入退格还原字面、
  空配对整对删除、Tab 跳出配对。
- 编辑页 Harness：`tests_trailing_space.rs`（真实键入空格光标几何）、`tests_editing_session.rs`
  （新建文档自动编辑且直接可键入、草稿不落盘/保存才创建文件；编辑→立即回阅读可见、后台解析不回退旧内容、
  往返保留内存内容、保存才写盘）、`tests_phase20_m1.rs`（真实按键 Tab 跳出与退格回退）。
- 所有者实机复验五项：① 打字段落→连续空格，光标逐个前进，再打字顺序正确；② 新建空白文档直接落编辑态、
  不提前产生磁盘文件、可直接打字；③ 编辑后立即点锁回阅读，改动可见、切回编辑仍在；④ 退出/切换有未保存提示，
  保存才写盘；⑤ 输入辅助：转换后自动退出格式、闭字符跳过、Tab 跳出配对、空配对退格删一对、转换后紧接退格还原字面。
- 文档同步：phase-20 设计稿 §3.1/§3.4、`crates/aimio-markdown/README.md`、CHANGELOG、roadmap Q-199/Q-200。

## 5. 边界（不纳入本轮）

- 不改 ArcMD 式产品行为：不引入自动保存/按标题重命名/默认 H1 页面标题（本项目所有者口径是退出提示保存、点保存写盘）。
- 不做参考实现的完整富编辑能力（分栏、折叠块、书签、数据库、手绘标注等）与 UI 胶囊/徽章样式；
  括号表仍保持本仓 M1 口径 `(` `[` `"` `'`（未扩 `{}`/中文括号/`$`）。
