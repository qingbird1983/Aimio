# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-161 P1——NavRow 统一 + 应用层 Segmented**；分支 `test/cpui-0.4-upgrade`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-159 已验收。
- **当前分支 `test/cpui-0.4-upgrade`（基于 main `2e98337`，未合 main、未推送，版本保持 0.1.0）**。
- 系统方案 `docs/design/plans/q-161-ui-core-and-self-built-controls.md` 已获所有者确认并开工（保留 `4f7fb2d` 作 P1 起点）。
- **P1 已完成（本轮，未合 main、未升版本；等待所有者 UI 目测验收）**：
  - `ui/components.rs::nav_row`：统一 `settings_nav_row` 与 `nav_action_row`，覆盖设置页左导航 8 项、设置页返回
    `settings/mod.rs::back_entry` 与文档侧栏底部设置入口 `workspace/sidebar/mod.rs::render_footer`；canvas + Painter、
    28px 高亮 + `nav_fill/nav_icon_slot/NAV_GAP`、`Role::Link` + aria_label + Enter/Space/点击 + 焦点环。
  - 新增 `crates/aimio-app/src/ui/segmented.rs`（应用层 `segmented()`）：track + items、`SEGMENT_INSET` 等 token；
    点击、左右/Home/End 移动（跳过 disabled）、Tab 只停在选中项、Enter/Space 选中、`RadioGroup`/`RadioButton` +
    aria_label、icon-only/tooltip、`w_fill` 等分；替换全部 10 处 `ui.segmented`（顶栏布局、设置主题/侧栏布局/
    默认布局/正文宽度/代理模式/默认译文视图/并发/翻译引擎、更多菜单正文宽度），各处设置项/顶栏组补了组 aria_label。
    切换值时调用 `ui.waker().wake()` 让当帧稍后的选中高亮在下一帧立即刷新。
  - `third_party/cpui/.../ui/segmented.rs` 已恢复上游 0.4.0 原样；快照补丁 **9 → 8 文件（+299/−26）**：
    `rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs`、`ui/button.rs`、`ui/icon.rs`、`ui/menu.rs`、`style.rs`、`ui/popup.rs`。
  - 测试：`ui/segmented.rs` 两条 Harness 单测（RadioGroup/RadioButton + Tab/左右/Home/End + 跳过禁用 + 点击）；
    `sidebar_standard` 改 `Role::Link` 整行矩形断言（footer 14/251、back 14/252）并通过；`display_filter`、`layout`
    （`the_settings_row_in_the_rail_lights_up`）改用 `Role::Link`；`layout` 48/48 通过。
  - 文档：`AIMIO-MD-SNAPSHOT.md`（8 文件 +299/−26、segmented 移入已删除列表、sidebar 说明改 `nav_row`）、
    `CHANGELOG.md`、`q-161-ui-core-and-self-built-controls.md`（状态/§2.2/§3.2/§4/§6）、
    `architecture/02-app-modules.md`（登记 `ui/segmented.rs`）、`icon-system.md`、`typography.md`。
  - 验证：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
    `cargo test --workspace --locked`（已知 flake 单跑通过）、`cargo xtask selfcheck --shots`（9 张离屏图）、
    Git Bash `scripts/check-size` / `scripts/check-secrets` 通过；待所有者目测 P1 截图/实机后验收。
- 历史（已提交）：`9197271` cpui 0.4.0 快照升级；`9fe757f` W2 rfd 文件对话框 + W3 部分对齐；`4f7fb2d` 设置页左导航自研；
  `0d8fb5d` 系统设计稿。W2 已所有者实机验收通过并重建安装版（0.1.0）。
- **Q-161 模型配置/添加服务面板**：所有者裁决暂不重构（方案留档顺延）；W4/W5 不自动开工。

## 上一轮完成了什么

- 完成 Q-161 P1：NavRow 三处统一、应用层 Segmented 替换 10 处、恢复 cpui `ui/segmented.rs` 上游、8 文件补丁、
  相关 Harness/布局测试与文档更新；门禁与离屏图全通过；尚未提交/尚未实机验收。

## 下一步（新会话从这里开工）

1. **等待所有者对 P1 的 UI 目测/实机验收**（重点：设置页各分段控件外观/点击、键盘左右/Home/End/Tab/Enter/Space、
   顶栏布局 segmented、更多菜单宽度 segmented、设置页/文档侧栏底部/返回导航行 hover/键盘）。验收后再按规则构建安装版；
   验收前不进入 P2。
2. 所有者验收 P1 后进入 **P2（按钮与图标）**：常规文字按钮用官方默认外观；应用层 `PillButton`（代码块胶囊）/
   `IconButton`/`ToolbarButton`/`more_button` 自研；`ui::icons::paint` 基于 `cpui_icons::IconName::shapes()` +
   `placement()` + Painter 统一笔画；删 `ui/button.rs`、`ui/icon.rs`。先查官方文档/快照源码与 Winc/plinth 先例。
3. 后续 **P3 应用层菜单系统**（删 `ui/menu.rs`/`style.rs`/`ui/popup.rs`，含编辑器右键菜单与更多菜单），
   **P4 自研 `preview/inline_text`**（删 `rich.rs`/`ui/rich_text.rs`/`ui/rich_text/tests.rs`），
   **P5 编辑器共享编辑命令 + 右键菜单补齐**（剪切/复制/粘贴/全选/撤销/重做）。每阶段单独提交/验收。
4. 长期：Q-160/Q-161 分支待所有者决定合并 main；合并后按规则重建安装版（默认不升 0.1.0）。

## 未决问题 / 已知边界

- 真实系统文件对话框不能在离屏 Harness 中验证（mock 只覆盖请求登记与结果路由）。
- Winc 为 GPL-3.0 只读思路、禁止复制代码；plinth Apache-2.0 可参考并保留声明。
- 模型配置/添加模型商面板已精修暂不重构；不要因旧 512 记录再提议立即改。
- 既有 flake：`translation_refills_translated_text`（5s 超时偶发）、
  `thumbnail_image_area_still_clicks_open_the_document`；cpui 快照单测剪贴板环境限制（184/185）。
- 本机 cpui 仓库仍是 dev 未提交工作树；本分支快照已含其保留补丁，勿混用。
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
- **P1 实现要点**：canvas paint 闭包在声明时立即记录命令，因此 Segmented 的值变更需要 `ui.waker().wake()` 触发下一帧
  刷新高亮；Segmented 单项用 `ui.add(Widget).tab_stop(selected)` 才能在 focusables 层正确跳过未选中项；
  widget 返回的是内部 track 的 response（`.1`），aria role 挂在 `ui.add(widget)` 外层 Element 上。
- **新增依赖**：先写 ADR（门槛 #3）→ `standards/02` 附录 A 登记 → `THIRD-PARTY-NOTICES.md` → `Cargo.lock`
  更新；Windows 专属依赖放 `[target.'cfg(windows)'.dependencies]`（ADR-0012/rfd 例）。
- **P-044**：应用层替换 cpui 内置能力时，测试 mock 开关只能在离屏构造启用（不要复用 `--mock-translator`
  的 `App.mock`）；测试钩子经具体 `Offscreen` 包装暴露，不能藏在 `impl App` 后；删快照样式补丁要重跑
  `selfcheck --shots` 并目测官方默认差异。
- **P-043**：判“官方不支持”前查完官方全部入口 + 同类项目；512 是 Dialog 固定宽不是 cpui 上限；模型面板已
  精修暂不重构（备选留档）。
- **P-042**：0.4.0 缺本地 API；vendor 嵌套 workspace 需 `exclude`；光标闪烁用上游实现。
- **P-041**：深度上限处迭代丢弃剩余 mdast 子树；栈溢出不是 panic，`catch_unwind` 拦不住。
- 宫格：卡片缓存键 = `(目录, scan_epoch, locale)`，不要每帧刷新构建时刻/加回定时后台重建；`ThumbStore`
  mtime 校验在后台线程；空卡片分支 `store_cards` 要在提前 return 前调用。
- 编辑器：`App::ui` 帧首清 `source_editor.focused`；写命令走 `editor_target()`；`follow` 在 layout 为 None
  时不要清；`paint_caret` 只在 `state.focused` 时绘制。
- 侧栏/宫格前 `filter::ensure_visible(app)`；单实例空连接/坏消息只忽略继续监听；Q-158 缩小图缓存只属当前
  目录；模型目录懒加载；文本真源 `App.editor`；Tab 需 `ui.take_key(Key::Tab)`，Escape `ui.clear_focus()`。
- 门禁：`cargo fmt --all`、`clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、Git Bash 跑 `scripts/check-size` / `scripts/check-secrets`、
  `cargo xtask selfcheck [--perf] [--shots]`。当前 Windows PowerShell 环境 `bash` 指向 WSL 占位符，
  用 `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls/经验 + check-size/check-secrets；提交在门禁全连后主动执行；
  推送/发布/改设置/合并 main 须所有者明确要求；安装版在验收后主动构建（默认不升版本）。桌面
  `Start-Aimio-Dev.bat`。
