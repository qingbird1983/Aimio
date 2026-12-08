# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-09（会话主题：**v0.1.2 实测全链路通过 + 修复更新对话框发布说明 Markdown 渲染**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。
- **最新发布：`v0.1.2`**（2026-12-09，tag `v0.1.2` → `3a91cba`，安装包 `aimio-0.1.2-setup.exe`）：
  - 所有者已在本机实测跑通完整升级链路：**启动自动弹出更新对话框 → 挂代理秒下载 → 校验 → UAC → 静默升级 → 自动重启**。
- **本轮新增修复（待下次发版带出）**：更新对话框里的 Release Notes 从纯文本改为 `TextViewState::markdown` 真渲染，
  并配紧凑 `dialog_notes_style`（本地已提交，未推送）。
- **看板**：`v0.1.0` / `v0.1.1` / `v0.1.2` 均已折叠进 roadmap §1.2；`v0.2.0` 待下一批立项；
  现存 24 条 Backlog、13 条轻量决策、9 条活跃风险。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）；下次发版时顺眼目测更新对话框的 Markdown 渲染视觉效果。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须明确要求。

## 本轮完成了什么

- **更新对话框发布说明 Markdown 渲染**：
  - `crates/aimio-app/src/document_theme.rs`：新增 `DIALOG_NOTES_BODY`（13px）、`DIALOG_NOTES_LINE_HEIGHT`（21px）
    与 `dialog_notes_style(is_dark)`（复用飞书明/暗色板，显式覆盖标题 / 代码块 / 表格 / 段间距，避免
    `TextView` 块级元素不继承外层字号的坑）；
  - `crates/aimio-app/src/update.rs`：`prompt_update_dialog` 打开弹窗前一次性构造 `Entity<TextViewState>`
    （不放在每帧重渲的 `open_dialog` 闭包里），用 `gpui_kit::base::text::TextView` 渲染、支持选中复制与点击链接，
    外层容器 `max_h(px(260.))` + `overflow_y_scrollbar()` + 右内边距防滚动条压字。
- **看板闭环**：更新 roadmap `v0.1.2` 状态为所有者实测全链路通过，移除 Q-064 遗留手验块；记录 CHANGELOG `[Unreleased]`。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo fmt --all --check`、`cargo check --workspace --all-targets`、
  `cargo clippy --workspace --all-targets -- -D warnings` 零警告；`cargo test --workspace --locked`
  263 项全绿；`bash scripts/check-size` 与 `bash scripts/check-secrets` 通过。
- **passed（本轮所有者真实手验，`v0.1.2`）**：启动自动弹出更新对话框、自动识别本地代理高速下载、安装与自动重启。
- **not run**：更新对话框 Markdown 渲染效果待下次发版或本地预览时目测确认。

## 下一步

1. 决定是否推送本地修复提交（或攒到下次小版本 / `v0.2.0` 一起发布）。
2. **文档债**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 滞后于当前版本（所有者确认后修订）。
3. **清理债务**：`briefs/`（89>30）与 `tmp/`（169>20）超软上限；首次 `standards/09` 例行复查在下一个 Phase 收尾执行。

## 坑与注意

- **gpui `TextView` 小字号场景必须传 `TextViewStyle`**：代码块 / 表格 / 标题有固定像素默认字号，不显式覆盖不继承外层
  `text_size`；且 `TextViewState::markdown` 不可放在 `open_dialog` 的每帧渲染闭包内创建。
- **`gpui_kit::open_window` 窗口根实体是 `Root`，不是 `App`**：异步回窗用 `AnyWindowHandle`，禁 `downcast::<App>()`。
- **`ureq 3.5` 默认会吃环境变量代理**：关代理或本机端点（Ollama）必须显式 `.proxy(None)`；`socks-proxy` 零新依赖。
- **Win32 `HKEY_CURRENT_USER` 在 64 位下需符号扩展**：`0x8000_0001_u32 as i32 as isize`。
- **Inno 静默升级后自动重启**：靠 `[Run]` 的 `nowait runasoriginaluser skipifnotsilent` 按原用户权限拉起。
- **单源文件硬卡 600 行**：`app.rs`（596）、`update.rs`（~575）、`more_menu.rs`（596）、`menu.rs`（596）、
  `gallery_card.rs`（599）均贴近红线，后续改动优先拆伙伴模块。
- **release 构建**：用 `RUSTC_WRAPPER= cargo build --release -p aimio -j 2` 控制内存峰值。
