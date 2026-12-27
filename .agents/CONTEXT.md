# 会话交接接口

- 更新：2026-12-28 · 会话主题：**39 号全仓健康审计落盘（Must 1 / Should 9 / Nice 10，未修复）** · 分支 `main`
- 下一轮首项：从 [research/39](../docs/design/research/39-ponytail-audit-2026-12-27.md) 建修复 Q 行（Must 1「安装更新 quit 丢子窗口未保存编辑」优先，修法一行级；Should 2/3/4 为 CLI 写盘与脱敏边界）。无待验收项。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0（不改）；仓库 `qingbird1983/Aimio`（public）；`v0.1.0` 测试版（prerelease）已发布。
- 前情（均已验收封存）：Q-219（审计 38 全部 10 条修复；复核 8 闭环、发现 7 部分修复、发现 10 骨架合并但 key 口径残留→39 号发现 8）、Q-220（交互视觉打磨，含 tooltip 收口=明文决策）、Q-221（正名 Aimio + 关于页应用内更新接线——**Q-098「UI 未接线」已过时，更新链路已完整接通**——+ CI release + v0.1.0 发布）、Q-205-A（`aimio-actions` 36 动作注册表）、Q-205-B（CLI `edit`/`export`/`batch`）、Q-206（CLI `workspace`/`translate`/`settings` + GUI-bridge）。安装版 8,435,525 B（0.1.0 未升）。
- **39 号审计（本轮落盘，未改代码）**：`docs/design/research/39-ponytail-audit-2026-12-27.md`（约 145 行；基线 `48df7f8..1336e4f` 26 提交 +7718/-1615 全量 diff + 38 号 Not-checked 区补漏；6 路并行子代理深审 + 全部发现逐条亲自交叉核实）。**尚未建修复 Q 行、未修复、未验收**。研究账本已到 39，下一份 40。
- 39 号发现概要：**Must 1** 应用内更新「安装」quit 硬退绕过关窗拦截、丢文档子窗口未保存编辑（`settings_update.rs:395-408` + cpui `runner.rs:227`）。**Should 9**：CLI 自造 atomic_write 三缺（无 fsync/临时名不被清扫/无父目录，写原文共同路径）、`settings show` 泄露 proxy userinfo、`edit --in-place` 零改动重写+`--output` 旁路、bridge 转发失败误报成功+意外拉前台、bridge 消费绕过弹层/拖拽阻断、bridge 消费端零端到端测试、工作区根匹配三胞胎 key 口径、`workspace_root_for_original` 零测试、update tag 不可解析分支零测试+文案误导。**Nice 10**（skip_version 半接线/下载无取消/帧内 metadata/batch 死 summary/contains 判定/每 op 3 次哈希/callout 不能清+toggle_task 无入口/源码每帧双量测/键位守卫形状级/HtmlCache 未接线）+ 未编号小项约 10 处。Lean 约 -80 行 / -0 deps。
- 已核实为**有意决策勿改**：tooltip 收口（Q-220 CHANGELOG 明文+验收；时间列完整时间暂无查看途径是已知代价）、prerelease 单渠道、旧 `%APPDATA%\Aimio-MD` 不迁移、v7→v7 归一不落盘（三处兜底）、sweep 只清当前资产名（测试断言 only）。

## 自验（2026-12-27/28，39 号审计）

- 只读审计未改产品代码；落盘文件：research/39 报告 + `docs/design/README.md` 账本行。
- 门禁五连（HEAD `1336e4f` 实测）：全量 `cargo test --workspace --offline -- --test-threads=1` **1295 passed / 0 failed / 1 ignored**（114 targets，`tmp/q39-test.log`）；`fmt --check` exit 0；`clippy -D warnings` exit 0；`check-size` 通过（briefs 82>30、tmp 311>20 既有提醒）；`check-secrets` 通过（384 文件）。
- **未做**：修复轮（本轮零代码改动）；`govern.py verify` 未跑。

## 风险 / 待留意

- **cpui `Ui::quit()` 是硬退**（`runner.rs:227` `requests.quit → event_loop.exit()`，不走 `close_requested` 逐窗询问——那条路径仅 macOS `Event::Quit` 用）。任何「退出前想拦截脏数据」的需求必须自己查 dirty，不能依赖关窗拦截；审计者曾据此误判一次（已修正），后续改动 quit 相关逻辑先核这条。
- CLI 是新交付面：`envelope::atomic_write` 是 CLI 全部写盘共同路径且弱于 `aimio_config::write_atomic`（39 号 Should 2）；`settings show` 脱敏当前只覆盖 `api_key`，新增敏感字段需同步 `redact`（既有提醒仍有效，proxy userinfo 是已坐实缺口）。
- bridge 为单向转发无 ACK；`boot.rs` 的 if/else-if 转发链失败时落到 focus/notify（39 号 Should 5）；bridge 消费端无端到端测试（Should 7）——改 bridge 前先补测试。
- `Config::load` 旧版本配置迁移写回行为不变；`settings` 必须走 `load_read_only`（测试已锁）。
- 用户级 `govern.py` 有本地修改（verify 链接检查修正），重装/同步技能时需保留。
- 保留前轮遗留：CI test 串行约 10~16 分钟；工作区路径别名仅在 `gallery::open` 兜底；check-size 常驻提醒 briefs(82>30) 与 tmp(>20)。
