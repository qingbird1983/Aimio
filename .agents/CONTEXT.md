# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-09（会话主题：**Q-065 目录跳转滚动过冲修复闭环 + 推送 + 本地安装包**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。
- **最新发布：`v0.1.2`**（2026-12-09，tag `v0.1.2` → `3a91cba`）；`main` 已推送至 `cd832d1`
  （含更新对话框 Markdown 渲染 + Q-065 滚动修复，未打 tag）。
- **本地安装包**：`dist/aimio-0.1.2-setup.exe` 已用含 Q-065 的代码重新构建（版本号仍 0.1.2，
  SHA256 `3d5f4b68…9b3b0`，**覆盖了发布时的同名旧包**；GitHub Release 上的原始包不受影响），
  暂不发布，随下次发版带出或届时重新构建。
- **看板**：`v0.1.0` / `v0.1.1` / `v0.1.2` 已折叠进 roadmap §1.2；Q-065 已结单（机器 + 手验全通过）；
  现存 24 条 Backlog、13 条轻量决策、9 条活跃风险。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）；下次发版时顺眼目测更新对话框的 Markdown 渲染视觉效果。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须明确要求。

## 本轮完成了什么

- **Q-065 目录跳转平滑滚动过冲修复**：
  - 根因：`smooth_scroll` 靠「滚到/滚过目标行」判停——向下跨进目标块后 `offset_in_item > 0.5`
    恒不成立，动画把整块标题滚完、跨进下一行才 `scroll_to` 弹回（过头一行多）；向上靠跨行兜底
    （过冲 ≤ 一帧 12px）。
  - 新增 `crates/aimio-app/src/outline_scroll.rs`（纯函数 `scroll_frame` + 8 项模拟测试）：
    向下用 `ListState::bounds_for_item` 的实测像素距离钳住步长、末段（<36px）距离折半减速；
    向上进入目标块后按块内偏移收敛到 0；远距离粗滚跨过目标立即对齐（回弹 ≤ 一步）。
  - `outline.rs::smooth_scroll` 改为消费决策；停帧时帧内比较滚动位置检测边界停滞。
  - 所有者手验通过后按反馈调快粗滚：每帧上限 96→144px、线性系数 1.2→1.8（封顶约 9000px/s），末段减速不变。
  - 坑已沉淀 pitfalls/P-026（`scroll_by` 块边界 Bias::Right 归 0、`bounds_for_item` 只看当前行及下方）。
- **看板闭环**：roadmap §1.1 建 Q-065 并结单；CHANGELOG `[Unreleased]` 记录。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo fmt --all --check`、`cargo check --workspace --all-targets`、
  `cargo clippy --workspace --all-targets -- -D warnings` 零警告；`cargo test --workspace --locked`
  271 项全绿（含新增 8 项 `outline_scroll` 模拟测试）；`bash scripts/check-size` 与
  `bash scripts/check-secrets` 通过。
- **passed（所有者真实手验，release 构建）**：目录向下/向上/远距离跳转均无过冲回弹，粗滚速度认可。

## 下一步

1. **v0.2.0 立项**（roadmap §1.1 空置）；本地安装包已备好，下次发版时直接用或重新构建。
2. **文档债**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 滞后于当前版本（所有者确认后修订）。
3. **清理债务**：`briefs/`（89>30）与 `tmp/`（169>20）超软上限；首次 `standards/09` 例行复查在下一个 Phase 收尾执行。

## 坑与注意

- **ListState 滚动动画判停必须用像素距离**：行号「滚过与否」会先滚完整块再回弹；详见 pitfalls/P-026
  （`scroll_by` 块边界 Bias::Right 归 0 可用于精确对齐；`bounds_for_item` 对视口上方项恒 None）。
- **gpui `TextView` 小字号场景必须传 `TextViewStyle`**：代码块 / 表格 / 标题有固定像素默认字号，不显式覆盖不继承外层
  `text_size`；且 `TextViewState::markdown` 不可放在 `open_dialog` 的每帧渲染闭包内创建。
- **`gpui_kit::open_window` 窗口根实体是 `Root`，不是 `App`**：异步回窗用 `AnyWindowHandle`，禁 `downcast::<App>()`。
- **`ureq 3.5` 默认会吃环境变量代理**：关代理或本机端点（Ollama）必须显式 `.proxy(None)`；`socks-proxy` 零新依赖。
- **单源文件硬卡 600 行**：`app.rs`（596）、`update.rs`（~575）、`more_menu.rs`（596）、`menu.rs`（596）、
  `gallery_card.rs`（599）均贴近红线，后续改动优先拆伙伴模块（本轮滚动决策即拆出 `outline_scroll.rs`）。
- **release 构建**：用 `RUSTC_WRAPPER= cargo build --release -p aimio -j 2` 控制内存峰值。
