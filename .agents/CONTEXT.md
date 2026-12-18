# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-161 P3 应用层菜单系统完成，继续 P4/P5**；分支 `test/cpui-0.4-upgrade`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-159 已验收。
- **当前分支 `test/cpui-0.4-upgrade`（基于 main `2e98337`，未合 main、未推送，版本保持 0.1.0）**。
- 系统方案 `docs/design/plans/q-161-ui-core-and-self-built-controls.md` 已获所有者确认并按阶段实施：
  - **P1 已验收**（NavRow 统一 + 应用层 Segmented，快照补丁 9→8）。
  - 源码编辑器光标 bug 已修（`95393fc`，`paint_caret` 以 `p.ime()` 为准、闪烁重绘移到 `handle_input` 后）。
  - **P2（按钮与图标）已提交 `26d4d9f`，待所有者验收**：`ui/icons.rs` 自绘图标 + `ui/buttons.rs` 自研按钮族，
    常规文字按钮恢复官方默认，删 `ui/button.rs`、`ui/icon.rs` 补丁（8→6 文件 +200/−10）。
  - **P3（应用层菜单系统）已完成并提交，待所有者验收**：新增 `ui/menu_system.rs` + `ui/menu_row.rs` +
    `ui/menu_system_tests.rs`；全部菜单/下拉/右键菜单迁移；删 `ui/menu.rs`、`style.rs`、`ui/popup.rs` 补丁，
    快照补丁 **6→3 文件（+141/−4）**（只剩 P4 待删的 rich 3 文件）。
- 历史（已提交）：`9197271` cpui 0.4.0 快照升级；`9fe757f` W2 rfd 文件对话框 + W3 部分对齐；`4f7fb2d` 设置页左导航自研；
  `0d8fb5d` 系统设计稿；`55e9306` P1；`95393fc` 编辑器光标修复；`26d4d9f` P2；P3 见 `git log`。W2 已实机验收并重建安装版。
- **Q-161 模型配置/添加服务面板**：所有者裁决暂不重构（方案留档顺延）；W4/W5 不自动开工。

## 本轮（P3）完成了什么

- 新增 `crates/aimio-app/src/ui/menu_system.rs`：`MenuSystem`（挂 `App::menu`，同一时刻单开；`begin_frame`/
  `end_frame` 在 `App::ui` 首尾清理未声明菜单）；`MenuBuilder`/`Item`（icon/shortcut/danger/disabled/icon_lit/checked、
  `custom` 自定义段）；`dropdown`/`context`/`MenuSystem::open_at`；面板用公开 `Ui::overlay(Place)+Style` 定位，
  外层全屏透明遮罩 canvas 接外部点击；Esc/外部点击关闭并归还焦点；首个启用项自动聚焦；`Role::Menu`。
- 新增 `ui/menu_row.rs`：自绘 `MenuRowWidget`（18px 图标盒、`icons::paint` 1.25 笔画、`nav_fill` 高亮、
  快捷键右对齐、勾选、危险/禁用、`Role::MenuItem` + focusable + Up/Down/Home/End/Enter/Space/Escape）。
- 测试 `ui/menu_system_tests.rs` 2 条 Harness 单测：指针选中/禁用不触发/键盘 Home/End/Enter/勾选项保持打开/焦点归还；
  右键菜单、Esc、外部点击不穿透和 `Role::Menu`。
- 迁移调用点：`shell/more_menu.rs`（`custom` 页宽分段 + `m.width(216.)`）、`shell/title_bar.rs`、
  `shell/menu.rs`（`fill_entries`/`shortcut_text`）、`workspace/sidebar/tree.rs`、`gallery/mod.rs` + `grid.rs` +
  `card/mod.rs` + `snapshot.rs`（`card_view`/`render_grid` 多一个 `menus` 参数，快照用临时 `MenuSystem`）、
  `editor/view/mod.rs`、`settings/settings_provider.rs`、`settings/mod.rs`、`settings/settings_translation.rs`、
  `ui/components.rs::icon_select`、`ui/provider_select.rs::select`。删除 `workspace/sidebar_row.rs`。
- 恢复 `third_party/cpui/.../ui/menu.rs`、`style.rs`、`ui/popup.rs` 上游 0.4.0 原样；快照补丁 6→3。
- 文档已同步：`AIMIO-MD-SNAPSHOT.md`、Q-161 方案（状态/§2.2/§3.4 落地记录/§4/§6）、roadmap Q-161 行、
  `CHANGELOG.md`、`icon-system.md`、`architecture/02-app-modules.md`（menu_system/menu_row，删 sidebar_row）、
  `architecture/overview.md`、`CONTEXT.md`。
- 验收：fmt/clippy --workspace/test --workspace（lib 328 + 集成全过）/selfcheck --shots（9 图）/check-size/
  check-secrets 通过；另出 `tmp/shots/more-menu.png` 目测正常。

## 下一步（新会话从这里开工）

1. **P4（自研行内富文本引擎，风险最高）**：新增 `preview/inline_text/`，输入样式化 run（weight/italic/mono/scale/
   baseline_shift/bg/bg_radius/pad_x/border/text_color/underline/strike/link key），输出折行布局与绘制；复用 cpui
   `FontSystem::measure/metrics`、`Painter::text/rounded/line`、`canvas` 焦点/aria/选区；替换 5 文件 9 处
   `ui.rich_text`（`preview/md_view.rs`、`table.rs`、`html/mod.rs`、`code.rs`、`footnote.rs`）；删 `rich.rs`、
   `ui/rich_text.rs`、`ui/rich_text/tests.rs` 三补丁（3→0）。先读现有调用点与 `rich.rs` 补丁，按批替换、对照
   测试与 `selfcheck --shots`。提交建议 `refactor(preview): self-build inline rich text (Q-161 P4)`。
2. **P5（编辑器共享编辑命令 + 右键菜单）**：新增共享命令层（cut/copy/paste/select_all/undo/redo/toggle_wrap/
   insert_link/translate_selection），键盘路径（`editor/view/input.rs`）与右键菜单（`editor/view/mod.rs`）共用；
   右键菜单补撤销/重做/剪切/复制/粘贴/全选 + 禁用态；去掉 P3 过渡的 `source_editor.focused = true` hack；
   补 Harness 测试（菜单条目/禁用/剪贴板/只读/快捷键回归）。
3. 每阶段单独提交，门禁全连后主动提交；不推送、不合 main、不升版本（保持 0.1.0）。全部验收后按规则构建安装版
   （`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`）。
4. 长期：Q-160/Q-161 分支待所有者决定合并 main。

## 未决问题 / 已知边界

- 真实系统文件对话框不能在离屏 Harness 中验证（mock 只覆盖请求登记与结果路由）。
- P3 编辑器右键菜单动作执行前临时置 `source_editor.focused = true`（菜单行聚焦使编辑器失焦）；P5 用共享命令层替换。
- `MenuBuilder::checked` 当前无调用点（`#[allow(dead_code)]`，已由单测覆盖）。
- P2 自研图标按钮当前无禁用/加载调用点；官方文字按钮的 `loading` 仍用官方 `Button`。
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
- **P3 实现要点**：菜单面板经 `Ui::overlay(Place)` 并挂 `Role::Menu`；行用 `ui.canvas + .keys(KEYS)` 自绘，
  点击用 `row.clicked()`、键盘激活用 `ui.key_pressed_on(&row, Enter/Space)`；Esc 在打开时用 `ui.input().keys`
  原始键判断并 `take_key`（行 keys 可能截获）；关闭时 `ui.clear_focus()` + `return_focus` + `request_repaint()`；
  `IconName::ALL` 图标绘制与 `ui.scale_factor()` 捕获同理 P2；`Response::id()` 作菜单键；`menu_item` 名称来自
  `aria_label`；`MenuBuilder::custom` 返回 `Some(value)` 即选中。
- **P2 实现要点**：`icons::paint` 的 `scale` 取自 `ui.scale_factor()` 并在 paint 闭包外捕获；所有 shape 拼成
  单条 `Path` + `stroke_path`（圆头圆角）避免半透明重叠加深；`ui.canvas(...)` 返回的 `Canvas` 没有 `.tooltip`，
  用 `ui.tooltip(&response, text)`；自研按钮返回 `ButtonResponse`（Deref 到 Response）；`pill_button` 宽度按
  `pad_x*2 + icon_size + spacing*0.75 + measure(label)` 计算。
- **P1 实现要点**：canvas paint 闭包在声明时立即记录命令，值变更后需 `ui.waker().wake()` 刷新高亮；Segmented
  单项用 `ui.add(Widget).tab_stop(selected)` 跳过未选中项；widget 返回内部 track 的 response，aria role 挂外层
  `ui.add(...)` Element。
- **编辑器光标**：`App::ui` 帧首仍清 `source_editor.focused`（审计 20·3 写命令门控需要），但 `paint_caret` 不得
  读它（绘制早于 `handle_input`），只能信 `p.ime()`；光标闪烁 `request_repaint_after` 必须在 `handle_input` 之后
  读更新后的 `focused`。`ime_caret` 不调用会导致中文输入法候选窗定位失效。
- **新增依赖**：先写 ADR（门槛 #3）→ `standards/02` 附录 A 登记 → `THIRD-PARTY-NOTICES.md` → `Cargo.lock`
  更新；Windows 专属依赖放 `[target.'cfg(windows)'.dependencies]`（ADR-0012/rfd 例）。
- **P-044**：应用层替换 cpui 内置能力时，测试 mock 开关只能在离屏构造启用；删快照样式补丁要重跑
  `selfcheck --shots` 并目测官方默认差异（P2 后菜单图标线宽变化即此）。
- **P-043**：判“官方不支持”前查完官方全部入口 + 同类项目；512 是 Dialog 固定宽不是 cpui 上限；模型面板已
  精修暂不重构（备选留档）。**P-042**：0.4.0 缺本地 API；vendor 嵌套 workspace 需 `exclude`；光标闪烁用上游实现。
  **P-041**：深度上限处迭代丢弃剩余 mdast 子树；栈溢出不是 panic，`catch_unwind` 拦不住。
- 宫格：卡片缓存键 = `(目录, scan_epoch, locale)`，不要每帧刷新构建时刻/加回定时后台重建；`ThumbStore`
  mtime 校验在后台线程；空卡片分支 `store_cards` 要在提前 return 前调用。
- 侧栏/宫格前 `filter::ensure_visible(app)`；单实例空连接/坏消息只忽略继续监听；Q-158 缩小图缓存只属当前
  目录；模型目录懒加载；文本真源 `App.editor`；Tab 需 `ui.take_key(Key::Tab)`，Escape `ui.clear_focus()`。
- 门禁：`cargo fmt --all`、`clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、Git Bash 跑 `scripts/check-size` / `scripts/check-secrets`、
  `cargo xtask selfcheck [--perf] [--shots]`。当前 Windows PowerShell 环境 `bash` 指向 WSL 占位符，
  用 `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls/经验 + check-size/check-secrets；提交在门禁全连后主动执行；
  推送/发布/改设置/合并 main 须所有者明确要求；安装版在验收后主动构建（默认不升版本）。桌面
  `Start-Aimio-Dev.bat`。
