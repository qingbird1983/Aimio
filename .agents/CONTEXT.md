# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-161 P1 验收 + 源码编辑器光标修复 + P2 按钮与图标**；分支 `test/cpui-0.4-upgrade`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-159 已验收。
- **当前分支 `test/cpui-0.4-upgrade`（基于 main `2e98337`，未合 main、未推送，版本保持 0.1.0）**。
- 系统方案 `docs/design/plans/q-161-ui-core-and-self-built-controls.md` 已获所有者确认并按阶段实施：
  - **P1 已验收**（所有者 2026-12-18 反馈“其它通过，可以继续下一步”）：NavRow 统一 + 应用层 Segmented，
    快照补丁 9→8（+299/−26）。所有者同时报告：换 0.4.0 后源码编辑器光标失效/不能编辑。
  - **光标 bug 已修复并提交 `95393fc`**：根因是审计 20·8 给 `paint_caret` 加的 `state.focused` 读到每帧开头被
    重置的旧值（绘制早于 `handle_input`），且闪烁重绘也在 `handle_input` 前读旧 `focused`；结果光标与
    `Painter::ime_caret` 永不绘制/上报（IME 候选无定位）。修复：`paint_caret` 只以本帧 `p.ime()`（画布聚焦）
    为准；闪烁重绘移到 `handle_input` 之后；新增 `source_editor::focused_editor_draws_and_blinks_the_caret`
    像素回归（聚焦必绘、半周期熄灭）。已测：`cargo test -p aimio-app --test source_editor` 9/9 通过。
  - **P2（按钮与图标）已实现，待提交/待所有者验收**（见下）。
- 历史（已提交）：`9197271` cpui 0.4.0 快照升级；`9fe757f` W2 rfd 文件对话框 + W3 部分对齐；`4f7fb2d` 设置页左导航自研；
  `0d8fb5d` 系统设计稿；`55e9306` P1；`95393fc` 编辑器光标修复。W2 已实机验收并重建安装版（0.1.0）。
- **Q-161 模型配置/添加服务面板**：所有者裁决暂不重构（方案留档顺延）；W4/W5 不自动开工。

## 本轮（P2）完成了什么

- 新增 `crates/aimio-app/src/ui/icons.rs`：`icons::paint(p, name, rect, color, scale)` 用 `cpui_icons::IconName`
  的 `shapes()` + `placement()` 构造单条 Path，`Painter::stroke_path` 圆头圆角描边（物理像素对齐、≤20px 笔画封顶
  1.25、更大按比例）；`icons::icon(ui, name, size, color)` 占位画布替换应用全部 21 处 `ui.icon`（含 md_image 默认档
  `theme.font_size + 2` / `theme.foreground`）；`nav_row`、`segmented`、侧栏树行、首页行内自绘图标同步切换。
  W0 已对照补丁版官方图标（16px 下仅 4~7/40~80 像素抗锯齿/交点差）。官方控件内部图标保持官方默认（18px 线宽 1.5）。
- 新增 `crates/aimio-app/src/ui/buttons.rs`：自研 canvas 按钮族
  - `icon_button`（24×24，图标外框 `font_size_sm + 2`）、`toolbar_button`（32×32，图标外框 `nav_icon_slot`=字号+5）、
    `sidebar_toggle_button`（32×32，自绘框/竖线/三角）、More 三点在按钮内自绘（半径下限 1.1）。
  - 统一 `Role::Button`、tooltip 字符串同时作 `aria_label` 与 `ui.tooltip(&response, ...)`、Tab 聚焦、Enter/Space
    激活（返回 `ButtonResponse`：`Deref<Target=Response>` + `clicked()` 合成指针/键盘，供 `dropdown_menu`/
    `context_menu`/`menu_align` 以 `&trigger` 使用）、焦点环、圆形气泡（hover 前景 6% / pressed 10%）、图标
    `muted_foreground`→交互 `foreground`。
  - `pill_button(ui, icon, label, PillStyle)`：代码块标题栏胶囊自绘（底色/图标/文字、hover 底色、按 `PillStyle`
    尺寸测宽、Role::Button + aria_label + 键盘激活）；`preview/code.rs::pill_button` 只算颜色与 `PillStyle` 后调用；
    `language_pill` 仍 row/text 容器。
  - `ui/components.rs` 保留 `icon_button`/`toolbar_button`/`sidebar_toggle_button` 的 re-export（调用点路径不变），
    `icon_select` 等图标改 `icons::icon`。
- 恢复 `third_party/cpui/.../ui/button.rs`、`ui/icon.rs` 上游 0.4.0 原样：快照补丁 **8 → 6 文件（+200/−10）**：
  `rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs`、`ui/menu.rs`、`style.rs`、`ui/popup.rs`。
  常规 24 处文字按钮改回官方默认外观（接受官方 hover/文字色/图标默认；不再有 6 个覆写方法）。
- 测试：`ui::icons` 3 条单测（线宽封顶/全部图标墨迹/占位控件）；`ui::buttons` 1 条 Harness 测试（Role::Button
  名称、指针点击、Tab+Enter、Tab+Space 激活 pill）；`source_editor` 9/9；`aimio-app` lib 326 全过、
  集成测试全过（`cargo test -p aimio-app --tests --locked`）与 `cargo xtask selfcheck --shots` 9 图通过；
  另出 `tmp/shots/code-pill.png`、`code-pill-hover.png`（胶囊 hover 显示「横向滚动」「复制」）、`topbar-hover.png`
  （More 圆形气泡 + 图标加深）目测正常。旧图基线存 `%TEMP%\aimio-p1-shots`，9 图与基线仅每图 ~200~700 像素
  图标抗锯齿微差，无布局变化。
- 文档：`AIMIO-MD-SNAPSHOT.md`（6 文件 +200/−10、button/icon 移入已移除）、`q-161-ui-core-and-self-built-controls.md`
  （状态/§2.2/§3.3 落地记录/§4/§6）、`roadmap/00-roadmap.md` Q-161 行、`CHANGELOG.md`、`icon-system.md`
  （自研入口/菜单过渡期 1.5/契约）、`architecture/02-app-modules.md`（`buttons.rs`/`icons.rs`）、`CONTEXT.md`。

## 下一步（新会话从这里开工）

1. **先检查/提交 P2 改动**（当前工作树未提交：见 `git status`；提交前跑完整门禁，提交信息建议
   `refactor(ui): self-build buttons and icon painting (Q-161 P2)`）。提交后请所有者验收 P2。
2. **等待所有者 P2 目测/实机验收**：重点看代码块胶囊 hover/复制/折行与成功态、顶栏/侧栏图标按钮（悬停圆形
   气泡、键盘 Tab/Enter/Space、焦点环、tooltip）、设置行尾/大纲/侧栏树行 Plus/Trash 等 24 键按钮、常规文字
   按钮恢复官方默认。已知过渡差异：菜单项图标（cpui `menu_item`）恢复官方默认 18px 线宽 1.5，P3 自研菜单后
   回到 1.25。验收后按规则构建安装版（`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss`
   → `dist\aimio-md-0.1.0-setup.exe`，默认不升版本）。
3. 验收 P2 后进入 **P3（应用层菜单系统）**：`ui/menu_system.rs`（MenuModel/MenuRow/MenuPanel/MenuHost），
   迁移 17 处 `menu_item` / 5 处 `dropdown_menu` / 3 处 `context_menu` / 编辑器右键 / 更多菜单 / icon_select /
   provider_select；删 `ui/menu.rs`、`style.rs`、`ui/popup.rs`（`open_context_menu_at`）。先读官方文档/快照源码 +
   Winc/plinth 先例。
4. 后续 **P4** 自研 `preview/inline_text`（删 `rich.rs`/`ui/rich_text.rs`/`ui/rich_text/tests.rs`），
   **P5** 编辑器共享编辑命令 + 右键菜单补齐（剪切/复制/粘贴/全选/撤销/重做）。每阶段单独提交/验收。
5. 长期：Q-160/Q-161 分支待所有者决定合并 main；合并后按规则重建安装版（默认不升 0.1.0）。

## 未决问题 / 已知边界

- 真实系统文件对话框不能在离屏 Harness 中验证（mock 只覆盖请求登记与结果路由）。
- P2 自研图标按钮当前无禁用/加载调用点（契约实现仅 `clicked` 指针/键盘、焦点环、tooltip/aria；`disabled`/`loading`
  若新调用点需要再补；官方文字按钮的 `loading` 仍用官方 `Button`）。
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
- **P2 实现要点**：`icons::paint` 的 `scale` 取自 `ui.scale_factor()` 并在 paint 闭包外捕获；所有 shape 拼成
  单条 `Path` + `stroke_path`（`LineCap::Round`/`LineJoin::Round`）可避免半透明重叠加深；`ui.canvas(...)` 返回的
  `Canvas` 没有 `.tooltip`，要用 `ui.tooltip(&response, text)`；自研按钮返回 `ButtonResponse`（Deref 到 Response）
  让 `&trigger` 传给 `dropdown_menu`/`context_menu`/`menu_align` 可用；`pill_button` 宽度按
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
  精修暂不重构（备选留档）。
- **P-042**：0.4.0 缺本地 API；vendor 嵌套 workspace 需 `exclude`；光标闪烁用上游实现。
- **P-041**：深度上限处迭代丢弃剩余 mdast 子树；栈溢出不是 panic，`catch_unwind` 拦不住。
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
