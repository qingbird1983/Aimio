# 会话交接接口

- 更新：2026-12-28 · 会话主题：**Q-223 测试并行恢复（已验收）；Q-224 长函数清理（进行中）** · 分支 `main`
- 下一轮首项：**Q-224 长函数清理进行中**（[phase-26-quality-debt.md](../docs/design/plans/phase-26-quality-debt.md)，开工先重扫勘误数字）；不改用户可见行为，验收后不重建安装版。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0（不改）；仓库 `qingbird1983/Aimio`（public）；`v0.1.0` 测试版（prerelease）已发布。
- Q-223 已验收封存（2026-12-28，提交 `25b1726`）：测试并行偶发失败四类根因已复现归类并修复（转场快照全局槽→thread_local；未等真实后台→`App::background_pending` + `Offscreen::thumbnails_pending` + wait_idle 统一等待与 30s 超时；预取取消用例的真实时序假设→确定性占位；系统剪贴板多线程堆损坏→`ui::clipboard_text` 进程锁）。CI test 步骤已去 `--test-threads=1`。细节见 CHANGELOG 与 P-010/P-049 增补。
- 前情（均已验收封存）：同文档重开预览白屏修复（`127d34f`）、Q-222 修复审计 39 全部发现、Q-219/Q-220/Q-221、Q-205-A/B、Q-206；细节见 CHANGELOG 与 roadmap。

## 自验（2026-12-28，Q-223，证据分级）

- `cargo fmt --all -- --check` passed；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`scripts/check-size` passed（3 项既有提醒）；`scripts/check-secrets` passed（387 文件）。
- 默认并行全量 **10/10 轮全绿**：115 targets · **1312 passed / 0 failed / 1 ignored**（`tmp/q223-full-final-r1..10.log`）。
- 高压复验：`aimio-app --lib --test-threads=64` 30 轮 **0 失败 0 崩溃**（`tmp/q223-lib-stress64-fixed4.log`）；12 核忙循环 + 32 测试线程 layout 5 轮 **0 失败**（`tmp/q223-burn-layout-fixed2.log`）；此前加压失败清单（roots/source_editor/gallery_hover 等）已消除。
- **not run**：GitHub CI 并行流水线（本轮未 push，待所有者验收后推送验证）；安装版未重建（方案约定，无 exe 行为变化）。
- 复现证据（修复前）：全量默认并行 15 轮 1 次失败（`list_page_snapshots...` diff=5272 px）；lib 64 线程 30 轮多次失败与 0xc0000374；12 核忙循环 layout 4 条 + source_editor 1 条必现。

## 风险 / 待留意

- Q-223 新增测试设施约束：异步 UI 新能力要挂 `App::background_pending()`（或显式 pending 判据），测试用 `wait_idle`/`wait_until` 条件等待，禁止固定 sleep/短 deadline；系统剪贴板读取统一走 `ui::clipboard_text`（勿直接 `ui.clipboard_text()`）；详见 [P-010](pitfalls/P-010-并行测试共享进程级静态状态互相污染.md)、[P-049](pitfalls/P-049-cpui-clipboard-read-once-per-menu-open.md)。
- cpui `Ui::quit()` 是硬退（`runner.rs:227`），退出前拦截必须自查 dirty（Q-222 Must 1 修法）；后续动 quit 相关逻辑先核这条。
- CLI 契约变更两点（Q-206 起生效）：`batch` 的 `data` 置 `null`；`edit --format text` stdout 以源文档末尾换行写法结尾。schema 未变。
- `UpdateSettings::skip_version` 已删：旧配置读取时忽略、写盘自然消失；未来做「跳过版本」UI 需重建字段+7 个 dialog 文案 key。
- CLI 写盘唯一路径 `aimio_config::write_atomic`；`settings show` 脱敏覆盖 `api_key`+proxy userinfo，新增敏感字段需同步 `redact`。
- bridge：转发失败=exit 2；消费端两道闸；改 bridge 先跑 `tests/bridge.rs`。
- **Q-211 工作集回收边界**（见 [P-070](pitfalls/P-070-document-page-release-keeps-live-doc.md)）：离开文档页只回收排版/图片/历史等页面工作集，唯一活文档 `RichDoc` 必须保留（预览直接消费它）；同路径短路返回不会重新解析，别在别处把它清空。
- 用户级 `govern.py` 有本地修改（verify 链接检查修正），重装/同步技能时需保留。
- 保留前轮遗留：工作区路径别名仅在 `gallery::open` 兜底；check-size 常驻提醒 briefs(82>30)、tmp(>20)、活文档 151>150 软上限。
