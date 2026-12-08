# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-08（会话主题：**3 处 UI/交互 Bug 修复：宫格代码块缩放、目录自动跟随滚动、侧栏拖拽跟手**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**（2026-12-08 已从 T1 升级完成）。
- **v0.1.0 已发布**：annotated tag `v0.1.0` → `ac5d44b`（远端 CI run 48047595056 全绿），
  GitHub Release `https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0`（资产 `aimio-0.1.0-setup.exe`）。
- **远端 CI 策略（`ADR-0011`）**：平时向 `main` 的小推送不触发远端 CI；仅发布版本前通过 `gh workflow run ci.yml --ref main`（或 `release/**` / PR）运行远端 CI，全绿后再打 tag 发版。
- **审查缺陷全量闭环**：`docs/design/research/01-v0.1.0-code-audit.md` 记录的全部 13 项必须修复、7 项应该修复与 8 项次要瑕疵已通过 `Q-059`（`abcfe88`）、`Q-060`（`221b0e4`）、`Q-061`（`522a1df`）全部修复并入主线（已随 2026-12-08 批量推送至 `origin/main`，暂不发布版本）。
- **看板状态（`docs/design/roadmap/00-roadmap.md`）**：`v0.2.0` / Unreleased 已完成 Q-059、Q-060、Q-061 三单；现存 25 条 Backlog、12 条轻量决策、9 条活跃风险。
- 遗留手验：Q-031（另存为 / 导出到系统落盘）、Q-039（免费源限流表现与真实模型长文翻译质量）、以及本轮 Q-059~Q-061 的桌面 GUI 交互手验（停止翻译、免费源切换、宫格重命名、快捷键切译文、本地 Ollama 连接）。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

- **3 处 UI/交互 Bug 修复**：
  1. **宫格缩略图代码块缩放**：在 `document_theme.rs` 新增 `thumb_style(is_dark, scale)`，将代码块 / 表格字号、内边距、圆角与段间距按 `SCALE (0.28)` 等比缩放，通过 `gallery_thumb::thumb_text_view` 统一套用到文档卡与文件夹卡前纸；
  2. **目录蓝点随正文自动滚入可视区**：在 `outline_view.rs` 为 `OutlineList` 新增 `reveal(index)`（调用 `ListState::scroll_to_reveal_item`），在 `outline.rs::sync_outline_active` 切换活跃标题时自动滚出目标条目；
  3. **侧栏拖拽全视图跟手**：在 `rail.rs` 新增 `RailMotion::Direct`，`rail_motion()` 在 `self.rail_drag.is_some()` 时返回 `Direct`，拖拽期间 `rail_spacer` 与 `rail_panel` 均直接 `.w(target)` 不走弹簧动画，消除空白页 / 宫格页 / 单栏预览页下发丝线先跑、页面滞后现象。
- **前序批次（同日已入主线）**：Q-059（`abcfe88`）、Q-060（`221b0e4`）、Q-061（`522a1df`）全量闭环。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings` 全零警告；`cargo test --workspace --locked` 236 项单测 + 2 项 doctest 全绿；`bash scripts/check-size` 与 `bash scripts/check-secrets` 全过；`cargo build --release -p aimio` 与 Inno Setup（6.7.3）打包成功，产物 `dist\aimio-0.1.0-setup.exe`。
- **passed（所有者目测，安装版实测 2026-12-08）**：本轮三处修复——宫格缩略图代码块等比缩放、目录蓝点随正文滚入可视区、空白/宫格/单栏预览页侧栏拖拽跟手。
- **not run**：Q-059~Q-061 其余交互手验（停止翻译、免费源切换、宫格改名、`Ctrl+T` 切译文、本地 Ollama 实连）、真实联网请求、Q-031（另存为落盘）、Q-039（免费源限流）。

## 下一步

1. **GUI 手工抽验 & 推送决策**：由所有者或下轮启动桌面窗口对 Q-059~Q-061 关键交互做一次快速冒烟（`cargo run -- tmp/samples/sample.md --mock-translator` 等），确认是否推送本地提交至 `origin/main`。
2. **文档债提醒**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 内容滞后于 v0.1.0（需所有者确认后修订）。
3. **手验遗留**：Q-031（另存为 / 导出到落盘）、Q-039（免费源限流与真实模型长文翻译）。
4. **清理债务**：`briefs/`（89>30）与 `tmp/`（168>20）文件数超软上限，待沉淀后清理；历史自动加入的工作区待所有者确认；首次 `standards/09` 例行复查在下一个 Phase 阶段收尾执行。

## 坑与注意

- **看板防膨胀纪律**：状态列绝不写实测毫秒数、文件清单或命令输出；里程碑发版后将当批任务折叠进 §1.2；已收 Backlog 直接移出。
- **原子写必须唯一临时名**：全仓统一用 `aimio_config::write_atomic`（`aimio-translate` 内部共用 `cache::write_atomic`），临时名 `.{file}.{pid}.{seq}.aimio-tmp`，禁止固定 `.aimio-tmp` 互踩。
- **防抖任务关窗必全刷**：新增防抖写盘 `Option<Task>` 时同步加入 `save.rs::flush_before_close`，用按位或 `|` 避免短路漏 `take()`。
- **停止翻译与窗口化续译**：取消令牌置位后 `pump_window_translation` 不得自动续译；换文档 `switch_to` / `clear_document` 取消旧任务后须立即替换为新 `CancelToken`，防止污染新文档。
- **单源文件硬卡 600 行**：补单测或加功能前留心大文件行数（`more_menu.rs` 当前 596 行接近红线），超限优先按职责拆分至伙伴模块。
- **测试别扫系统临时目录**：断言"没有残留文件"必须先在 `temp_dir()` 下建进程私有子目录，只扫该目录。
- **文件参数 ≠ 工作区**：启动参数、打开文件对话框或另存为只打开/写文件，绝不自动 `add_workspace`。
- **发布顺序（ADR-0011）**：push main → `gh workflow run ci.yml --ref main` → 远端 CI 全绿 → 打 annotated tag → push tag → `gh release create`。
- **构建与脚本**：多重 tree-sitter feature 时 `$env:RUSTC_WRAPPER=""`；`check-size` / `check-secrets` 在本机用 Git Bash。
