# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-161 迁移落地——W2 文件对话框 rfd + W3 部分官方对齐与补丁收敛**；分支 `test/cpui-0.4-upgrade`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-159 已验收。
- **当前分支 `test/cpui-0.4-upgrade`（基于 main `2e98337`，未合 main、未推送）**。
- **本轮迁移已提交 `9fe757f`、所有者实机验收通过、安装版已重建**：
  - **W2 文件对话框 `rfd`（ADR-0012）**：`crates/aimio-app/Cargo.toml` 加 Windows 目标依赖
    `rfd = { version = "0.15", default-features = false }`（锁 0.15.4）；新增 `shell/dialogs.rs`（`App.dialogs`，
    UI 线程构造 + `set_parent(&*ui)`，后台 `std::thread` 弹窗 + `mpsc` + `ui.waker()`，同时只允许一个在途框，
    每帧 `shell/prompts.rs::collect_results` 收割）；5 处调用点（document/save/export/shortcuts/tree）改走
    `app.dialogs.open`；`boot::offscreen` 启用 mock；`lib.rs` 的 `offscreen` 改返回具体 `Offscreen` 包装，
    暴露 `dialog_request()` / `choose_file_dialog()` 测试钩子；`common::open` 返回
    `Harness<aimio_app::Offscreen>`；`input_and_dialogs` 与 `layout` 两条对话框用例已改并测试通过。
  - **快照补丁收敛（20 → 9 文件，+301/−28）**：删 `Slider::label`（改 `.aria_label`）、
    `TextInput::focus_ring(false)`（8 处调用移除，恢复官方焦点环）、`DropdownMenu::width`（应用调用点固定宽
    子容器 `width - 8`）、`text.rs` / `tabs.rs` / `collapsible.rs` / `breadcrumb.rs` / `tree.rs` / `table.rs`
    样式补丁、`platform/windows/file_dialog.rs` 的 `IFileDialog` 文件夹补丁（恢复上游 0.4.0 原样，含
    `selected()` #476 修复）、`cpui-icons` More 点补丁（应用已自绘）。另按所有者“非常规/难定制控件应用层自研”
    原则，设置页左导航改 `ui/components.rs::settings_nav_row` 自研 canvas 行（Enter/Space、Role::Link、焦点环），
    删除 `ui/sidebar.rs` 补丁（`4f7fb2d`，提前于方案落地）；新增 `sidebar_standard` 键盘激活测试。
    `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 已重写。**注意：所有者要求先出系统方案再动代码；确认前不再改代码。**
  - **保留的 9 个快照补丁文件（待按新原则继续自研/收敛，不再默认劝留）**：`rich.rs` + `ui/rich_text.rs` +
    `ui/rich_text/tests.rs`（逐 run 样式）、`ui/button.rs`（6 覆写 + 图标档）、`ui/menu.rs`、
    `ui/segmented.rs`、`ui/icon.rs`（小图标笔画上限 1.25）、`style.rs`（`Style::item`）、`ui/popup.rs`
    （仅 `open_context_menu_at`，2 处调用）。详情与上游候选见快照清单。
  - **文档**：新增 `docs/design/adr/ADR-0012-file-dialogs-via-rfd.md` 并登记 adr/README INDEX；
    `standards/02` 附录 A 加 `rfd`；`THIRD-PARTY-NOTICES.md` 加 `rfd 0.15.4`；`docs/architecture/02-app-modules.md`
    登记 `shell/dialogs.rs`；q-161 方案 §4.3/W 表、research/22 §6、roadmap Q-161、CHANGELOG 已更新；
    `.agents/pitfalls/P-044-file-dialog-rfd-test-seam-and-mock-switch.md` 新沉淀。
  - **验证（passed，mock/离屏级）**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets
    --locked -- -D warnings`、`cargo test --workspace --locked`、`cargo xtask selfcheck --shots`（含
    check-size/check-secrets）全通过；9 张离屏图已重出并目测正常（删官方样式补丁后表格表头等恢复官方
    muted 默认，可见变化已在 CHANGELOG 说明）。Git Bash 直接跑 `scripts/check-size` 与 `scripts/check-secrets`
    也通过（PowerShell 里直接 `bash` 是 WSL 占位符，须用 `C:\Program Files\Git\bin\bash.exe`）。
  - **验收与安装版（passed，真实环境）**：所有者实机走查文件对话框通过（“没发现有什么太大的变化”）；验收后
    已按规则重建 `dist/aimio-md-0.1.0-setup.exe`（6,859,353 字节，0.1.0 未升）。未推送、未合并 main。
- **Q-160 cpui 0.4.0 升级验证（此前提交 `9197271`）**：快照 `third_party/cpui/`，crates.io 0.4.0 直接切会
  因 22 错误失败；已 vendor + 门禁通过；待所有者验收/合并。
- **Q-161 历史记录**：调研/设计提交 `c9f56c8` 等；模型配置/添加服务面板所有者裁决**暂不重构**（方案留档
  顺延）；Q-161 W3 剩余/W4/W5 尚未执行。

## 上一轮完成了什么

- Q-160 升级验证（分支快照、门禁/离屏图/性能）；Q-161 官方优先对齐调研与设计（Winc/plinth 对照、补丁
  A/B/C 归因、W1~W5 方案）；所有者裁决模型面板暂不重构。

## 下一步（新会话从这里开工）

1. **等待所有者确认系统方案** `docs/design/plans/q-161-ui-core-and-self-built-controls.md`（cpui=UI 核心；非常规/
   难定制控件应用层自研；阶段 P0~P5；含编辑器右键菜单与行内富文本自研）。**确认前不再动代码**；`4f7fb2d`（设置页
   左导航提前自研）保留或回退待所有者定。确认后按原则继续：
   分段控件（10 处）→ 自研替代 `ui.segmented`；代码块胶囊/工具条图标按钮 → 自研替代 `ui/button` 覆写；
   菜单行/面板视觉与 `open_context_menu_at`（`ui/menu.rs`/`style.rs`/`popup.rs`）→ 应用层菜单系统；
   图标笔画 → 应用 icon 绘制层或接受官方；预览行内富文本逐 run 排版 → 自研 `preview/inline_text`（删
   `rich.rs`/`rich_text.rs` 补丁）。
2. **源码编辑器右键菜单补齐**：剪切/复制/粘贴/全选/撤销/重做（当前 `editor/view/mod.rs::context_menu` 只有粗体/
   行内代码/链接/翻译选区）；与键盘共用应用层编辑命令，不用 cpui 补丁（编辑器本来就是自研 canvas + IME）。
3. **Q-160/Q-161 分支**仍待所有者决定合并 main；合并后按规则重建安装版（默认不升 0.1.0）。
4. 既有悬挂项：Phase-8 布局视觉精修/50k 性能实测/阶段报告；图片覆盖精修；权限门禁/只读模式延后至知识库
   阶段；多格式查看与显示格式弹窗分类列表；Q-098 CI/更新通道；远程图/data URL 解码回填等。

## 未决问题 / 已知边界

- 真实系统文件对话框不能在离屏 Harness 中验证（mock 只覆盖请求登记与结果路由）；Q-161 W3 剩余/W4/W5
  未指定前不动。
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
