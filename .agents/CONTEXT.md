# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-09（会话主题：**Q-066 固定时长目录跳转动效（参考 ArcMD）+ 工具污染清理 + 本地安装包**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。
- **最新发布：`v0.1.2`**（2026-12-09，tag `v0.1.2` → `3a91cba`）；`main` 本地已提交至 `207d58a`
  （Q-065 滚动修复 + Q-066 固定时长跳转动效，均未打 tag），**未推送**——所有者本轮未要求推送。
- **本地安装包**：`dist/aimio-0.1.2-setup.exe` 已用含 Q-066 的代码重新构建（版本号仍 0.1.2，
  SHA256 `1ad7f8f6f3f5…`，**覆盖了上轮含 Q-065 的同名包**；GitHub Release 上的原始包不受影响），
  所有者已本地安装；暂不发布，随下次发版带出或届时重新构建。
- **看板**：`v0.1.0` / `v0.1.1` / `v0.1.2` 已折叠进 roadmap §1.2；Q-065、Q-066 已结单
  （均机器 + 手验通过）；现存 24 条 Backlog、13 条轻量决策、9 条活跃风险。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）；下次发版时顺眼目测更新对话框的 Markdown 渲染。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须明确要求。

## 本轮完成了什么

- **Q-066 目录跳转固定时长动效**（所有者点名参考 `F:\Warehouse\Github\ArcMD`）：
  - ArcMD 方案确认：`internal/editor/outline.go` 的 `outlineJump`——`jumpDuration = 320ms` 固定
    总时长 + easeOutCubic 绝对插值，时长与距离无关；
  - 我方等效实现：`outline_scroll.rs` 改时间驱动——测得起点到目标块顶的**有向距离 `d0`**，
    每帧推进 `d0 × [e(t) − e(t_prev)]`（与绝对插值逐帧等价、永不越过目标）；
  - **向上测距用同帧往返探测**：`scroll_to(target)` → 读 `bounds_for_item(start_ix)` →
    `scroll_to(start)` 恢复，同步完成不渲染，拿到精确 `d0`；测不到时按「行数 × 平均块高」
    估计兜底（只影响瞬时速度，不影响时长与终点）；
  - 新增**手动滚动打断**：帧内锚点反向移动或同块位移偏差 >64px 即让位（参照 ArcMD `stepJump`）；
  - 所有者手验通过：「几乎跟参考项目一样的速度，不管隔多长都能快速跳转」。
- **模块拆分**：`outline.rs`（646 行超限）拆出 `outline_jump.rs`（执行层：reveal_heading /
  smooth_scroll / settle / 测距）；outline.rs 461、outline_jump.rs 197、outline_scroll.rs 303。
- **工具污染清理**：某笔记类工具 2026-12-09 08:22 监视本仓库，遍历目录生成 32 个空壳
  `<目录名>.md`（frontmatter 带 `_id`/`type: Note`）并把 README.md、roadmap 格式化污染
  （frontmatter、剥列表缩进、`\~` 转义）——已全部删除/恢复；**提醒所有者别让该工具再开仓库目录**。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo fmt --all --check`、`cargo check --workspace --all-targets`、
  `cargo clippy --workspace --all-targets -- -D warnings` 零警告；`cargo test --workspace --locked`
  271 项全绿（含重写的 8 项 `outline_scroll` 时间驱动模拟测试——核心断言「跳 5 行与跳 200 行
  帧数一致」）；`bash scripts/check-size` 与 `bash scripts/check-secrets` 通过。
- **passed（所有者真实手验，release 构建）**：近/远跳转时长一致（约 320ms）、动效平滑无顿挫、
  终点精确；确认「跟 ArcMD 一样快」。

## 下一步

1. **`207d58a` 待推送**（所有者未要求，下轮开工先问或直接推）；**v0.2.0 立项**（roadmap §1.1 空置）。
2. **文档债**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 滞后于当前版本（所有者确认后修订）。
3. **清理债务**：`briefs/`（89>30）与 `tmp/`（169>20）超软上限；首次 `standards/09` 例行复查在下一个 Phase 收尾执行。

## 坑与注意

- **笔记工具会污染仓库**：让笔记/知识库类应用监视本仓库目录会批量生成空壳笔记并改写 md
  （本轮 08:22 事件）；发现大面积未跟踪 `<目录名>.md` 先查 frontmatter 特征（`_id`/`type: Note`）。
- **ListState 滚动动画**：像素距离判停会「越长越慢」，固定时长用时间差分 + 同帧往返探测测距；
  详见 pitfalls/P-026（Q-066 追加段：`d0 × [e(t)−e(t_prev)]`、探测不触发渲染、动画让位检测）。
- **gpui `TextView` 小字号场景必须传 `TextViewStyle`**：代码块 / 表格 / 标题有固定像素默认字号，
  不显式覆盖不继承外层 `text_size`；且 `TextViewState::markdown` 不可放在 `open_dialog` 每帧闭包内创建。
- **`gpui_kit::open_window` 窗口根实体是 `Root`，不是 `App`**：异步回窗用 `AnyWindowHandle`，禁 `downcast::<App>()`。
- **`ureq 3.5` 默认会吃环境变量代理**：关代理或本机端点（Ollama）必须显式 `.proxy(None)`；`socks-proxy` 零新依赖。
- **单源文件硬卡 600 行**：`app.rs`（596）、`update.rs`（~575）、`more_menu.rs`（596）、`menu.rs`（596）、
  `gallery_card.rs`（599）仍贴红线，后续改动优先拆伙伴模块（本轮即拆出 `outline_jump.rs`）。
- **release 构建**：用 `RUSTC_WRAPPER= cargo build --release -p aimio -j 2` 控制内存峰值；
  安装包 `ISCC.exe installer/aimio.iss`（`%LOCALAPPDATA%/Programs/Inno Setup 6/`）。
