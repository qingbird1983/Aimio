# 会话交接接口

- 更新：2026-12-28 · 会话主题：**Phase-26 质量债轮收口（Q-223 / Q-224 均已验收封存）** · 分支 `main`
- 下一轮首项：待所有者指定；候选项 = roadmap §3.1 代码卫生行登记的剩余 17 个 200~299 函数，后续 Q 按「一个函数一提」分批清理（参考 [phase-26 方案](../docs/design/plans/phase-26-quality-debt.md)，开工先重扫勘误）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.1**（本次升级并发布，取代 0.1.0）；仓库 `qingbird1983/Aimio`（public）；`v0.1.0` 测试版（prerelease）历史已发布。
- Q-224 已验收封存（2026-12-28，提交 `4aa1e0d`）：重扫勘误（非测试 fn≥200 27 个 / ≥300 7 个（`tex/table.rs lookup` 488 按文件头既有长度说明保留）/ 文件 ≥590 9 个）；6 个 ≥300 函数拆分、9 个贴顶文件外移留余量（均明显 <600）、另拆 4 个余量函数；剩余 17 个 200~299 函数已在 roadmap §3.1 登记去向留后续 Q。公开路径经 `pub use`/原模块不变，纯行为等价重构，无新依赖、未重建安装版。
- Q-223 已验收封存（2026-12-28，提交 `25b1726`）：测试并行四类根因修复与 CI 去 `--test-threads=1`；CI 并行流水线待下次 push 验证。
- 前情（均已验收封存）：同文档重开预览白屏修复（`127d34f`）、Q-222 修复审计 39、Q-219/Q-220/Q-221、Q-205-A/B、Q-206；细节见 CHANGELOG 与 roadmap。

## 自验（2026-12-28，Q-224，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`scripts/check-size`（单源文件均在 600 行内）；`scripts/check-secrets`（387 文件）；`govern.py verify`；默认并行全量连续 **3/3 轮** **1312 passed / 0 failed / 1 ignored**（`tmp/q224-final-r1..3.log`）。
- **not run**：安装版重建（方案约定，无 exe 行为变化）；GitHub CI 并行（Q-223 遗留，待 push）。

## 风险 / 待留意

- Q-224 教训见 [P-072](pitfalls/P-072-splitting-long-functions-also-file-size-and-guard-paths.md)：拆函数同时要算文件体量（大函数直接外移子模块，否则同文件加 helper 会破 600 闸）、守卫路径同步、扫描器 raw string 误报。
- 新结构守卫路径：`richtext` 渲染断言读 `richtext/render.rs`、菜单断言合并读 `context_menu.rs`+`context_menu/menu.rs`、输入断言合并读 `input.rs`+`input/keys.rs`、`cpui::App` 断言读 `app_runner.rs`；后续移动这些文件必须同步守卫。
- Q-223 测试约束：异步 UI 新能力挂 `App::background_pending()`（或显式 pending 判据），测试用 `wait_idle`/`wait_until` 条件等待，禁止固定 sleep/短 deadline；系统剪贴板读取统一走 `ui::clipboard_text`（勿直接 `ui.clipboard_text()`）；详见 [P-010](pitfalls/P-010-并行测试共享进程级静态状态互相污染.md)、[P-049](pitfalls/P-049-cpui-clipboard-read-once-per-menu-open.md)。
- 保留前轮条目：cpui `Ui::quit()` 硬退须自查 dirty；CLI 契约两点（`batch` data=null；`edit --format text` 末尾换行）；`UpdateSettings::skip_version` 已删；`aimio_config::write_atomic` 写盘；CLI `settings show` 脱敏；bridge 转发失败 exit 2；Q-211 唯一活文档 `RichDoc` 必须保留（[P-070](pitfalls/P-070-document-page-release-keeps-live-doc.md)）；用户级 `govern.py` 有本地修改；check-size 常驻提醒 briefs(82>30)、tmp(>20)、活文档 151>150 软上限。
