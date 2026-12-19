# 会话交接接口

> 模板文件：每轮会话末尾**重写**，不追加式累加（不超过 150 行，规则见 `.agents/README.md`）。

- 更新：2026-12-19 · 会话主题：**Phase-11 W1 结构编辑/块转换/pending/链接面板接入 `aimio-app`** · 分支 `main`。

## 当前状态（以 roadmap 为准）

- 治理级别：T2（标准）· 模板版本：v2.1；Phase-1~10、Q-154~Q-164 已闭环；当前版本 0.1.0 未升版。
- **Phase-11 W0 已完成（2026-12-19，模型层，已提交 `fff2029`，AI 自测通过）**：
  - `aimio-richtext` 新增 `flow`/`convert`/`rules`/`search`/`clipboard`/`callout` 并扩展编辑/历史/导入导出；
    详见 `docs/design/specs/phase-11/01-ui-interaction.md §9`。
- **Phase-11 W1 已完成（2026-12-19，UI 层，AI 自测通过）**：
  - `richtext/input.rs`：Enter/Shift+Enter/Tab/Shift+Tab/Backspace 接线 `flow`；输入成功按
    `rules::detect_block_rule`/`apply_block_rule` 执行 Type/Enter 规则（半角/全角、两段撤销）；IME 提交
    走同一规则检测；拖选/方向键/Home/End/点击/失焦/Esc/锁/切布局/离开编辑页清 pending；每帧输入单次同步。
  - `richtext/command.rs` + `link_panel.rs`：格式（空选区 pending、非空跨叶格式、失败 toast
    `richtext-edit-unsupported`）、块转换、插入、移除链接；三字段链接面板（非空选区预填文字 + URL/title、
    空选区新建、光标在链接内回显/编辑/移除、Ref 填 URL 转 Inline；空文字/新建缺 URL 提示
    `richtext-link-text-required` 且保持面板）。
  - `richtext/menu.rs` + `menu_groups.rs`：右键菜单补「粘贴为纯文本」、「转换为/插入」可展开分组
    （按 4.2 可用性禁用、显示录制快捷键提示）、链接内「编辑链接…/移除链接」条件项。
  - `richtext/input_source.rs` 从 `input.rs` 拆出源码框输入；`ui/menu_system.rs` 增 `custom_item`
    供菜单内展开分组复用行绘制/ARIA；i18n 补 zh-CN/en-US 菜单/面板/快捷键键。
  - 快捷键核对：cpui `mod-alt-0..6` 在非 Apple 平台 = Windows `Ctrl+Alt+0..6`，与 AltGr 输入字符冲突；
    7 个块转换动作加入 `shell/shortcuts_defs.rs` DEFS（从 `shortcuts.rs` 拆出）但**默认留空**，设置页可
    录制；`keymap()` 改为按 DEFS id → cpui 动作名映射覆盖（同时修复既有下划线 id 如 `save_as` 覆盖失效）；
    快捷键仅在 `is_editing_page() && focused` 生效，源码/分栏/隐藏视图不改模型。
  - 菜单机制：`ui/menu_system.rs` 无原生二级菜单，用 `MenuBuilder::custom` + `menu_system::custom_item`
    在面板内渲染可展开分组（状态 `RichEditorState.menu_expand`，同一 `RichCommand` 分发）；自定义分组行
    未并入 `state.rows` 上下键循环（鼠标/聚焦激活），标准菜单项键盘导航不变（已记 §9 边界）。
  - 文档已同步：`specs/phase-11/01-ui-interaction.md §9` W1 实施记录、`architecture/02-app-modules.md`、
    `crates/aimio-app/AGENTS.md`、`CHANGELOG.md`、`roadmap §1.1`。
- 下一阶段：**W2 编辑页查找/替换**（`richtext/find.rs`、底部查找条、`Ctrl+F`/`Ctrl+H` 门控、命中
  高亮/跳转、上限提示；复用源码查找条外壳与模型 `search`）。
- 上一阶段：Phase-10 W0~W7 全部验收（Q-164 修复 25 项并重建安装版）。

## 本轮验证证据（2026-12-19，W1）

- 代码/测试（passed）：`cargo test -p aimio-app --locked` 中新增 Harness `tests_phase11.rs`（3 题：结构
  路由、输入规则、pending/跨叶格式）与 `tests_phase11_ui.rs`（3 题：链接面板、右键菜单、快捷键门控），
  以及 `shortcuts_tests.rs` 单测（未绑定默认/录制覆盖/keymap 映射）；`cargo test --workspace --locked`
  全绿（app 402 lib + 其余集成/其他 crate 全过）；`cargo clippy --workspace --all-targets --locked
  -- -D warnings` 与 `cargo fmt --all -- --check` 通过（本机 sccache 包装 clippy 失败时用
  `Remove-Item Env:RUSTC_WRAPPER` 后运行）。
- 文档/仓库门禁（passed）：Git Bash `scripts/check-size` 通过（仅 briefs/tmp 本地目录提醒）、
  `scripts/check-secrets` 通过（229 文件）。
- 未运行（not run）：`cargo xtask selfcheck --perf --shots`（W5 全量门禁项；W1 仅跑构建/行为/布局断言）。
- 本轮改动提交在 `main`（不推送；hash 以 `git log -1` 为准），工作区应干净。

## 已知边界与待核对项

- W1 快捷键：块转换默认未绑定（AltGr 冲突），需用户在设置 › 快捷键自行录制；尚未提供其他默认键位。
- 右键「转换为/插入」自定义展开行仅鼠标/聚焦激活，不进上下键循环；如需全键盘子菜单，W2/W3 可扩充
  `menu_system` 的 `state.rows`/焦点接管（先与所有者确认）。
- 链接面板：`LinkEdit` 仅暴露 `text/url/title/mode/ref_target/focus`；引用链接的 label 不单独编辑，
  URL 空提交按规格移除链接；面板样式为顶部 `ui.flow()` 自动换行（W4 可改锚定浮层）。
- 粘贴为纯文本目前仅接 `editor.paste`（普通纯文本）；结构化粘贴与源码框粘贴在 W4。
- W3 前仍待核对：cpui 浮层/裁剪/滚轮 API（`popover`/`floating_panel`/`overlay_for`/painter 裁剪）；
  表格 `<br>` 编辑页折行/行高探针（W0 模型已 `<br>` 往返，W1 已加单元格 Shift+Enter Harness 导出断言）。
- Phase-11 范围外 backlog 见 roadmap；briefs 68 > 30、tmp 59 > 20 为本地目录软提醒，由所有者自管。

## 下一步会话（建议直接开始）

1. 先读 `.agents/CONTEXT.md`、`docs/design/plans/phase-11-wysiwyg-writing-flow.md` W2 行、
   `specs/phase-11/00-wysiwyg-writing-flow.md §4.5`、`01-ui-interaction.md §5.5/§5.6`。
2. 从 W2 查找/替换开工：新增 `richtext/find.rs`（`FindEdit` 状态、按 `(query, revision)` 重算缓存）、
   抽共享查找条外壳、编辑页底部条与 `Editor::Find/Replace` 门控、`paint.rs` 高亮、跳转滚动、上限提示。
3. 每批跑 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
   `cargo test --workspace --locked`、Git Bash `scripts/check-size` / `scripts/check-secrets`；W5 才跑
   `cargo xtask selfcheck --perf --shots`，不升 0.1.0。
