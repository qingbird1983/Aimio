# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-161 P3 菜单系统 + P4 行内富文本完成，继续 P5**；分支 `test/cpui-0.4-upgrade`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-159 已验收。
- **当前分支 `test/cpui-0.4-upgrade`（基于 main `2e98337`，未合 main、未推送，版本保持 0.1.0）**。
- 系统方案 `docs/design/plans/q-161-ui-core-and-self-built-controls.md` 已获所有者确认并按阶段实施：
  - **P1 已验收**（NavRow 统一 + 应用层 Segmented，快照补丁 9→8）。
  - 源码编辑器光标 bug 已修（`95393fc`）。
  - **P2 已提交 `26d4d9f`，待验收**：`ui/icons.rs` + `ui/buttons.rs`，删 button/icon 补丁（8→6）。
  - **P3 已提交 `c52667c`，待验收**：`ui/menu_system.rs` + `ui/menu_row.rs` + tests；删 menu/style/popup 补丁（6→3）。
  - **P4 已完成并提交，待验收**：新增 `preview/inline_text/`（mod/layout/wrap/paint/state/tests），替换 5 文件
    9 处 `ui.rich_text`，删 rich/rich_text 3 补丁 → **快照补丁 3→0 源码文件（与上游 0.4.0 一致）**。
- 历史（已提交）：`9197271` cpui 0.4.0 快照升级；`9fe757f` W2 rfd + W3 部分对齐；`4f7fb2d` 设置页左导航；`0d8fb5d` 设计稿；
  `55e9306` P1；`95393fc` 光标修复；`26d4d9f` P2；`c52667c` P3；P4 见 `git log`。W2 已实机验收并重建安装版。
- **Q-161 模型配置/添加服务面板**：所有者裁决暂不重构（方案留档顺延）；W4/W5 不自动开工。

## 本轮（P3 + P4）完成了什么

- P3（c52667c）：自研菜单系统（overlay + 透明遮罩、键盘 Up/Down/Home/End/Enter/Space/Esc、外部点击关闭、焦点归还、
  禁用、Role::Menu/MenuItem）；全部菜单/下拉/右键菜单（顶栏更多含分段、卡片、侧栏、编辑器、服务商、icon/provider select）
  迁移；删 `workspace/sidebar_row.rs`；menu/style/popup 恢复上游。编辑器右键动作 P3 过渡为执行前临时
  `source_editor.focused = true`，P5 要移除并改共享命令层。
- P4（本轮）：`crates/aimio-app/src/preview/inline_text/`
  - `mod.rs`：`InlineUi`/`InlineRun`（与 cpui `TextRun` 同名同参：font_weight/font_bold/italic/mono/text_color/
    line_through/bg/font_scale/baseline_shift/bg_radius/pad_x/border；`text`/`code`/`link`）与 `InlineParagraph`
    （`w_fill`/`w`/`line_height`/`text_size`/`text_color`/`text_align`/`truncate`/`selectable`/`clicked_key`，Drop 自动放置）。
  - `layout.rs`：run 样式解析（主题默认色/背景/pad/radius）、片段 & 链接区域、`hit` 字节映射、双向行 clusters 重排、
    截断省略号；`wrap.rs`：测量（run 首尾 pad、tab stop、全角标点挤压）与折行（icu_segmenter UAX#14、中英混排、
    行首禁则、超宽按字素拆分、`\n` 硬换行）。
  - `paint.rs`：背景/圆角/边框（Path::rounded_rect + StrokeStyle）、选区高亮（FontSystem::selection_spans）、字形
    （按段落基线对齐各字体）、删除线、省略号、链接悬停下划线。`state.rs`：thread-local 全局单选区（按 canvas Id +
    文本 hash 校验）：拖选、双击选词、三击/Ctrl+A 全选、Ctrl+C/Key::Copy 复制；点击别处清除；`Role::Label` + aria value。
  - 链接：正文画布 `canvas` 自绘；每个链接行片段叠加绝对定位热点 canvas（首片段 keys Enter/Space + Role::Link +
    aria_label + 自动焦点环；其余片段只接鼠标悬停/点击）；`clicked_key()` 返回 `Option<String>`。
  - 迁移：`md_inline.rs`/`md_view.rs`/`table.rs`/`html/mod.rs`/`code.rs`/`footnote.rs`；`aimio-app` 直接依赖
    `icu_segmenter` 2（compiled_data）与 `unicode-segmentation` 1（与 cpui 同版本，lock 无新增包；standards/02 附录 A 已登记）。
  - 快照：`rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs` 恢复上游 0.4.0；补丁 3→0（AIMIO-MD-SNAPSHOT.md 已更新）。
  - 测试：`ui::inline_text` 9 条（折行/禁则/截断/上下标/命中/双向/链接点击+键盘/拖选复制/双击+全选+剪贴板）；
    全量测试、selfcheck --shots、check-size/secrets 通过。document/preview 图新版 kbd 边框圆角/上下标/胶囊正确
    （旧图对照是旧版渲染缺失）；gallery 缩略图变化因 `xtask samples` 重写样本目录顺序，非回归（新图正常）。
- 文档同步：`AIMIO-MD-SNAPSHOT.md`（0 补丁）、Q-161 方案（状态/§2.2/§3.4/§3.5 落地记录/§4/§6）、roadmap Q-161 行、
  `CHANGELOG.md`、`standards/02` 附录 A、`architecture/02-app-modules.md`、`architecture/overview.md`、`CONTEXT.md`。

## P4 已知边界

- 双向混合行用段落基础字体 `FontSystem::clusters` 重排/定位，跨 run 不同字体的宽度为近似；纯 LTR/CJK 走精确路径。
- 跨行链接仅首片段可 Tab 聚焦/进入无障碍树，其余行片段可鼠标点击/悬停；焦点环框住行片段整行高度（非 glyph 高度）。
- 选区展示按文本 hash 匹配（同文本同字号两段可能同时高亮），交互/复制以 canvas Id owner 为准；单选区同 cpui。
- 链接中键未启用（应用没有调用点）。
- `InlineParagraph` 宽度 Fill 时用 `ui.available_width()` 折行，但画布本身用 `Sizing::FILL` 交给布局（防止瞬时
  窗口宽撑开单元格测量——修过 translation_table 测试）；画布尺寸收敛前由 cpui relayout 重建。

## 下一步（新会话从这里开工）

1. **P5（编辑器共享编辑命令 + 右键菜单）**：
   - 新增 `editor/commands.rs`（或并入 `editor_commands.rs`）：统一 `cut/copy/paste/select_all/undo/redo/toggle_wrap/
     insert_link/translate_selection`，处理选区、只读、dirty、剪贴板（`ui.copy_text`/`clipboard_text()`/IME 粘贴），
     键盘路径（`editor/view/input.rs`）与右键菜单共用同一实现。
   - 右键菜单（`editor/view/mod.rs::context_menu`，已用 `ui/menu_system.rs`）补齐：撤销/重做/剪切/复制/粘贴/全选 +
     禁用态（按可用栈/有无选区/只读/剪贴板）+ 分隔 + 加粗/行内代码/链接 + 分隔 + 翻译选区；保留现有右键选区/光标规则。
   - 去掉 P3 过渡的 `app.source_editor.focused = true`（命令层不依赖 focused 标记；菜单关闭后焦点归还/编辑器可继续编辑）。
   - 新增 Harness 测试：右键菜单条目/禁用态、执行后编辑内容与剪贴板、只读禁用、快捷键同路径回归；跑全量门禁与 shots。
   - 提交建议 `refactor(editor): shared edit commands and context menu (Q-161 P5)`，再同步文档。
2. 每阶段单独提交，门禁全连后主动提交；不推送、不合 main、不升版本（保持 0.1.0）。全部验收后按规则构建安装版
   （`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`）。
3. 长期：Q-160/Q-161 分支待所有者决定合并 main。

## 未决问题 / 已知边界

- 真实系统文件对话框不能在离屏 Harness 中验证（mock 只覆盖请求登记与结果路由）。
- P3 菜单 `MenuBuilder::checked` 当前仅单测使用；P2 自研图标按钮无 disabled/loading 调用点。
- Winc 为 GPL-3.0 只读思路、禁止复制代码；plinth Apache-2.0 可参考并保留声明。
- 模型配置/添加模型商面板已精修暂不重构；不要因旧 512 记录再提议立即改。
- 既有 flake：`translation_refills_translated_text`（5s 超时偶发）、
  `thumbnail_image_area_still_clicks_open_the_document`；cpui 快照单测剪贴板环境限制（184/185）。
- 其他：Q-156 formats 为空空树提示；外部单文档不进资料库；安装器需 UAC；cpui `ui.image` 转场首帧、
  目录停靠需窗宽 ≥1660；审计 18 保留项（`==` O(N²)、API key 明文）。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **官方文档与同类先例先行（2026-12-18 所有者立规）**：每轮设计/实现前先精读相关官方文档与快照源码，
  并**主动查 Winc / plinth 同类实现**（`local/paths.md`；Winc GPL 只读思路禁抄代码，plinth Apache-2.0
  可参考保留声明）；不把单个 API 默认值当框架限制（P-043）。
- **P4 实现要点**：`Painter::text` 的 y 是文本框顶（内部按传入字体度量算基线）——跨字号 run 要按
  `段落基线 + shift - 自字体 own_baseline` 换算才能各字体对齐；`available_width()` 折行但画布用 `Sizing::FILL`
  （固定宽会撑坏表格单元格测量）；`FontSystem::clusters/selection_spans/index_at` 是公开的，`Painter` 没 fonts；
  `selection` 在 paint 前算好 bands；`Path::rounded_rect` + `StrokeStyle::new` 可画 kbd 圆角描边；Thread_local 单选区
  同 cpui `ctx.text_selection`；`Key::Copy`/`Key::SelectAll` 在 `ui.input().keys` 里（无需 Shortcut 匹配）。
- **P3 实现要点**：菜单面板经 `Ui::overlay(Place)` 并挂 `Role::Menu`；行用 `ui.canvas + .keys(KEYS)` 自绘，
  点击用 `row.clicked()`、键盘激活用 `ui.key_pressed_on(&row, Enter/Space)`；Esc 在打开时用 `ui.input().keys`
  原始键判断并 `take_key`；关闭时 `ui.clear_focus()` + `return_focus` + `request_repaint()`；`Response::id()`
  作菜单键；`menu_item` 名称来自 `aria_label`；`MenuBuilder::custom` 返回 `Some(value)` 即选中；
  `ui.column().absolute().left(x).top(y)` 可在父容器内叠加热点。
- **P2 实现要点**：`icons::paint` 的 `scale` 取自 `ui.scale_factor()` 并在 paint 闭包外捕获；所有 shape 拼成
  单条 `Path` + `stroke_path`（圆头圆角）避免半透明重叠加深；`ui.canvas(...)` 返回的 `Canvas` 没有 `.tooltip`，
  用 `ui.tooltip(&response, text)`；自研按钮返回 `ButtonResponse`（Deref 到 Response）。
- **P1 实现要点**：canvas paint 闭包在声明时立即记录命令，值变更后需 `ui.waker().wake()` 刷新高亮；Segmented
  单项用 `ui.add(Widget).tab_stop(selected)` 跳过未选中项。
- **编辑器光标**：`App::ui` 帧首仍清 `source_editor.focused`（审计 20·3 写命令门控需要），但 `paint_caret` 不得
  读它（绘制早于 `handle_input`），只能信 `p.ime()`；闪烁重绘在 `handle_input` 之后读更新后的 `focused`。
- **新增依赖**：先写 ADR（门槛 #3）→ `standards/02` 附录 A 登记 → `THIRD-PARTY-NOTICES.md` → `Cargo.lock`
  更新；Windows 专属依赖放 `[target.'cfg(windows)'.dependencies]`（ADR-0012/rfd 例）；沿用既有传递依赖只需附录 A 登记
  + lock 更新（P4 icu_segmenter/unicode-segmentation 例）。
- **P-044**：应用层替换 cpui 内置能力时，测试 mock 开关只能在离屏构造启用；删快照样式补丁要重跑
  `selfcheck --shots` 并目测官方默认差异。
- **P-043**：判“官方不支持”前查完官方全部入口 + 同类项目；512 是 Dialog 固定宽不是 cpui 上限；模型面板已
  精修暂不重构。**P-042**：0.4.0 缺本地 API；vendor 嵌套 workspace 需 `exclude`；光标闪烁用上游实现。
  **P-041**：深度上限处迭代丢弃剩余 mdast 子树；栈溢出不是 panic，`catch_unwind` 拦不住。
- 宫格：卡片缓存键 = `(目录, scan_epoch, locale)`；`ThumbStore` mtime 校验在后台线程；空卡片分支 `store_cards`
  要在提前 return 前调用；`xtask samples` 会重写 `tmp/samples` 导致目录顺序变化（gallery 截图非像素级稳定基线）。
- 侧栏/宫格前 `filter::ensure_visible(app)`；单实例空连接/坏消息只忽略继续监听；Q-158 缩小图缓存只属当前
  目录；模型目录懒加载；文本真源 `App.editor`；Tab 需 `ui.take_key(Key::Tab)`，Escape `ui.clear_focus()`。
- 门禁：`cargo fmt --all`、`clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、Git Bash 跑 `scripts/check-size` / `scripts/check-secrets`、
  `cargo xtask selfcheck [--perf] [--shots]`。Windows PowerShell 环境 `bash` 指向 WSL 占位符，
  用 `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls/经验 + check-size/check-secrets；提交在门禁全连后主动执行；
  推送/发布/改设置/合并 main 须所有者明确要求；安装版在验收后主动构建（默认不升版本）。桌面
  `Start-Aimio-Dev.bat`。
