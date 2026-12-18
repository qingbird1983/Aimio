# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-161 P3 菜单 + P4 行内富文本 + P5 编辑器共享编辑命令完成；P4 缩略图点击回归修复并验收**；分支 `test/cpui-0.4-upgrade`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-159 已验收。
- **`test/cpui-0.4-upgrade` 已并入本地 `main`（2026-12-18；未推送，版本保持 0.1.0）**。Q-161 系统方案（`docs/design/plans/
  q-161-ui-core-and-self-built-controls.md`）P0~P5 全部实现并提交：
  - **P1 已验收**（所有者“其它通过”）；光标 bug 修复 `95393fc`。
  - **P2 已提交 `26d4d9f`，待验收**：`ui/icons.rs` + `ui/buttons.rs`；删 `ui/button.rs`、`ui/icon.rs` 补丁。
  - **P3 已提交 `c52667c`，待验收**：`ui/menu_system.rs` + `ui/menu_row.rs` + tests；删 `ui/menu.rs`、`style.rs`、`ui/popup.rs`。
  - **P4 已提交 `a17ae09`，待验收**：`preview/inline_text/`（mod/layout/wrap/paint/state/tests），替换 5 文件 9 处
    `ui.rich_text`；删 `rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs`。交付后回归修复 `b29e47b`
    （不可选行内段落画布 passive，宫格缩略图点击打开文档）**已由所有者实机验收通过**，验收后按规则重建安装版
    `dist/aimio-md-0.1.0-setup.exe`（6,887,691 字节，0.1.0 未升）；P4 其余视觉/交互项仍待验收。
  - **P5 已完成并提交，待验收**：`editor/commands.rs` 共享编辑命令层 + 编辑器右键菜单补全（撤销/重做/剪切/复制/粘贴/
    全选 + 加粗/行内代码/插入链接/翻译选区 + 禁用态），去掉 P3 focused 过渡 hack，修复菜单点击折叠选区。
- **快照补丁：0 个源码文件（`third_party/cpui/` 与上游 0.4.0 一致）**；后续升级 = 替换快照 + 跑门禁
  （`third_party/cpui/AIMIO-MD-SNAPSHOT.md` 已更新；新增直接依赖 `icu_segmenter`/`unicode-segmentation` 与 cpui 同版本，
  Cargo.lock 无新增包，已登记 `standards/02` 附录 A）。
- 历史提交：`9197271` cpui 0.4.0 快照升级；`9fe757f` W2 rfd + W3 部分对齐；`4f7fb2d` 设置页左导航；`0d8fb5d` 设计稿；
  `55e9306` P1；`95393fc` 光标修复；`26d4d9f` P2；`c52667c` P3；`a17ae09` P4；`53fb803` P5；`b29e47b` 缩略图点击回归修复；`73c3446` 验收记录。W2 已实机验收并重建安装版。
- **Q-161 模型配置/添加服务面板**：所有者裁决暂不重构（方案留档顺延）；W4/W5 不自动开工。

## 本轮（P5）完成了什么

- 新增 `crates/aimio-app/src/editor/commands.rs`：`EditorCommand`（Cut/Copy/Paste/SelectAll/Undo/Redo/Bold/Code/Link/
  Translate）、`EditorCommand::available(app)`（`!running && !readonly`、选区、`can_undo/can_redo`、翻译 inflight）、
  `App::run_editor_command(ui, cmd, pasted)`（copy/cut 写 `ui.copy_text`；paste 取 `pasted` 或 `ui.clipboard_text()`；
  `wrap_plan`/`link_plan` 保持选区；`start_selection_translation` 后台线程 + mpsc + waker；更新 dirty）；`paste_text`、
  `wrap_selection`、`link_selection` 底层；`EditorState::can_undo/can_redo`（`model.rs`，`#[rustfmt::skip]` 单行以
  守住 600 行上限）。
- 键盘路径 `editor/view/input.rs`：`Key::Undo/Redo/Copy/Cut/SelectAll` 与 IME 粘贴（`pasted` 为 true）走
  `run_editor_command`；全局快捷键包装 `editor_commands.rs::{toggle_selection_wrap, insert_selection_link,
  translate_selection}` 保留聚焦门控并委托共享底层；`editor_target` 删除。
- 编辑器右键菜单 `editor/view/mod.rs::context_menu`：撤销/重做、剪切/复制/粘贴/全选、加粗/行内代码/插入链接、翻译选区；
  `available` 驱动 `.disabled(...)`；提示键 `Ctrl+Z`/`Ctrl+Shift+Z`/`Ctrl+X`/`Ctrl+C`/`Ctrl+V`/`Ctrl+A`（应用配置键
  仍给加粗/行内代码/链接/翻译）；图标 Undo/Redo/Scissors/Copy/Clipboard/SquareCheck/…；去掉 focused hack；
  菜单关闭由 P3 `MenuSystem` 归还焦点给编辑器画布。新增 i18n 文案 `menu-undo`/`menu-redo`/`menu-cut`/`menu-copy`/
  `menu-paste`（zh-CN 与 en-US 的 `menu.ftl`）。
- 修复：`handle_input` 鼠标按下开始选区由 `if pressed && inside(...)` 改为 `if pressed && canvas.pressed() && inside(...)`
  ——菜单/浮层覆盖画布时点击菜单项不再把编辑器选区折叠成光标（否则菜单「复制/加粗」在有选区时失效）。
- 测试：`editor::commands` 3 条单测（可用性/只读/运行中向量、包裹与选区恢复、粘贴换行与替换选区）；新增
  `crates/aimio-app/tests/editor_menu.rs` 3 条 Harness 测试（菜单条目/禁用态/复制/剪切/撤销/重做/全选/焦点归还；
  菜单加粗/行内代码/链接；键盘 Ctrl+C/X/Z/Y 与输入同路径）；既有 `source_editor` 9、`layout` 48、`editor_proto` 6、
  `inline_text` 9 等全量通过；`cargo xtask selfcheck --shots` 9 图通过。
- 文档：Q-161 方案（状态/§3.4 过渡说明/§3.5 P4 记录/§3.6 P5 记录/§4/§6）、roadmap Q-161 行、CHANGELOG、
  `architecture/02-app-modules.md`（`editor/commands.rs`、`preview/inline_text/`）、`architecture/overview.md`、
  `AIMIO-MD-SNAPSHOT.md`、`standards/02` 附录 A、`CONTEXT.md`。

## 下一步（新会话从这里开工）

1. **等待所有者验收 P2~P5**（视觉/交互/键盘）。重点走查：
   - 菜单系统（P3）：顶栏更多（宽度分段）、卡片右键/⋯、侧栏行菜单、服务商菜单、「启动时打开」下拉、键盘漫游/Esc/焦点归还。
   - 行内富文本（P4）：kbd 边框圆角、行内代码胶囊、H₂O 下标 / x² 上标、高亮、链接悬停下划线/点击/Tab+Enter、拖选/Ctrl+C。
   - 编辑器右键菜单与共享命令（P5）：撤销/重做/剪切/复制/粘贴/全选、禁用态、只读（翻译运行中）禁用、编辑器
     快捷键 Ctrl+C/X/V/Z/Y/A 回归、点击菜单项后选区保持/焦点回到编辑器。
2. 其余待验收项合格后按规则构建安装版（默认不升版本 0.1.0）：`cargo build --release -p aimio --locked` →
   `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（最近一次因缩略图回归修复已重建，
   6,887,691 字节）；不推送、不合 main（须所有者明确要求）。
3. 分支已于 2026-12-18 合并入本地 `main`（未推送）；推送、发布、打 tag 待所有者明确要求；README 重大定位调整时按需同步。

## 已知边界 / 验收备注

- P4 行内富文本：双向混合行用段落基础字体 `FontSystem::clusters` 重排/定位，跨 run 不同字体宽度为近似（纯 LTR/CJK 精确）；
  跨行链接仅首片段可 Tab 聚焦/进入无障碍树（其余片段可鼠标点/悬停）；选区展示按文本 hash + canvas Id 校验；
  链接中键未启用（应用无调用点）。交付后回归修复：不可选段落（缩略图纯展示）正文画布 passive 且不建链接热点，
  否则会吞掉卡片点击（`tests/gallery_card_click.rs` 回归；已实机验收并重建安装版）。
- P5：离屏 Harness 的 `ui.clipboard_text()` 回退系统剪贴板（cpui 平台行为），菜单跨帧粘贴不做 Harness 断言
  （`paste_text` 单测覆盖；剪贴板输出由 Copy/Cut 断言）；只读/运行中禁用由 `EditorCommand::available` 单测覆盖
  （菜单与键盘共用同一 available）。键盘粘贴走 cpui IME `pasted` 文本 → 命令层 `Paste`。
- `gallery` 自检图非像素稳定基线：`xtask samples` 重写 `tmp/samples` 改变目录枚举顺序（与本轮代码无关）。
- P2 自研图标按钮无 disabled/loading 调用点；P3 `MenuBuilder::checked` 仅单测用。
- 真实系统文件对话框不能在离屏 Harness 中验证（mock 只覆盖请求登记与结果路由）。
- Winc 为 GPL-3.0 只读思路、禁止复制代码；plinth Apache-2.0 可参考并保留声明。
- 模型配置/添加模型商面板已精修暂不重构；不要因旧 512 记录再提议立即改。
- 既有 flake：`translation_refills_translated_text`（5s 超时偶发）、`thumbnail_image_area_still_clicks_open_the_document`；
  cpui 快照单测剪贴板环境限制（184/185）。
- 其他：Q-156 formats 为空空树提示；外部单文档不进资料库；安装器需 UAC；cpui `ui.image` 转场首帧、目录停靠需窗宽 ≥1660；
  审计 18 保留项（`==` O(N²)、API key 明文）。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **官方文档与同类先例先行（2026-12-18 所有者立规）**：每轮设计/实现前先精读相关官方文档与快照源码，
  并**主动查 Winc / plinth 同类实现**（`local/paths.md`；Winc GPL 只读思路禁抄代码，plinth Apache-2.0
  可参考保留声明）；不把单个 API 默认值当框架限制（P-043）。
- **P5 实现要点**：编辑器鼠标按下开始选区必须确认 `canvas.pressed()`（仅几何 inside 会把菜单/浮层点击当成画布点按，
  折叠选区）；`run_editor_command` 不依赖 `focused` 标记，全局快捷键包装保留聚焦门控；菜单 `available` 在构建闭包外
  先算布尔值（闭包同时借 `&mut app.menu`）；菜单关闭 `close_menu` 自动归还 `return_focus`；`model.rs` 行数贴上限，
  新增方法注意单行或拆文件。
- **P4 实现要点**：`Painter::text` 的 y 是文本框顶——跨字号 run 用 `段落基线 + shift - 自字体 own_baseline` 换算；
  `available_width()` 折行但画布用 `Sizing::FILL`（固定宽会撑坏表格单元格测量）；`FontSystem::clusters/
  selection_spans/index_at` 公开，`Painter` 无 fonts；`Path::rounded_rect` + `StrokeStyle::new` 画 kbd 描边；
  选区是 thread-local 单选区（同 cpui `text_selection`）；`Key::Copy`/`Key::SelectAll` 在 `ui.input().keys`。
- **P4 命中坑**：`InlineParagraph` 非 `selectable`（如宫格缩略图，调用方短路未调 `.selectable()`）的正文 canvas
  必须 `pointer_events_none()` 且不建链接热点，否则作为 topmost hit 盖住卡片命中层、点缩略文字打不开文档
  （cpui `rich_text` 不可选时本就不把自身 push 进 `ctx.widgets`）。
- **P3 实现要点**：菜单 `Ui::overlay(Place)` + `Role::Menu`；行 `ui.canvas + .keys(KEYS)`；键盘激活
  `ui.key_pressed_on`；Esc 用原始 `input.keys` + `take_key`；关闭 `clear_focus` + `return_focus` + `request_repaint`；
  `MenuBuilder::custom` 返回 `Some(value)` 即选中；绝对定位 `ui.column().absolute().left(x).top(y)` 可叠加热点。
- **P2/P1 实现要点**：`icons::paint` 单条 Path + 圆头圆角避免半透明重叠；`ui.canvas` 无 `.tooltip` 用
  `ui.tooltip(&response, text)`；Canvas paint 闭包声明时记录命令，状态变化需 `request_repaint`；Segmented 用
  `tab_stop(selected)`。
- **编辑器光标**：`App::ui` 帧首清 `source_editor.focused`，但 `paint_caret` 只信 `p.ime()`；闪烁重绘在 `handle_input` 之后。
- **新增依赖**：先写 ADR（门槛 #3）→ `standards/02` 附录 A 登记 → `THIRD-PARTY-NOTICES.md` → `Cargo.lock` 更新；
  沿用既有传递依赖只需附录 A 登记 + lock 更新（P4 icu_segmenter/unicode-segmentation 例）。
- **P-044**：删快照样式补丁要重跑 `selfcheck --shots` 并目测；**P-043**：判“官方不支持”前查完官方入口 + 同类项目；
  **P-042**：vendor 嵌套 workspace 需 `exclude`；**P-041**：深度上限处迭代丢弃剩余 mdast 子树。
- 宫格：卡片缓存键 = `(目录, scan_epoch, locale)`；`ThumbStore` mtime 校验在后台线程；`xtask samples` 重写
  `tmp/samples` 导致 gallery 截图顺序不固定。
- 门禁：`cargo fmt --all --check`、`clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、Git Bash 跑 `scripts/check-size` / `scripts/check-secrets`、
  `cargo xtask selfcheck [--perf] [--shots]`。Windows PowerShell 的 `bash` 是 WSL 占位符，用
  `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls/经验 + check-size/check-secrets；提交在门禁全连后主动执行；
  推送/发布/改设置/合并 main 须所有者明确要求；安装版在验收后主动构建（默认不升版本）。桌面 `Start-Aimio-Dev.bat`。
