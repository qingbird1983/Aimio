# 会话交接接口

- 更新：2026-12-28 · 会话主题：**Q-222 验收收口（验收通过，安装版已重建）** · 分支 `main`
- 下一轮首项：无阻塞项；下一项按 §3.1 backlog 顺序取（长函数清理、测试债务等）。研究账本到 39，下一份 40。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0（不改）；仓库 `qingbird1983/Aimio`（public）；`v0.1.0` 测试版（prerelease）已发布。
- 前情（均已验收封存）：Q-219/Q-220/Q-221、Q-205-A/B、Q-206、审计 39（`7281332` 落盘）、**Q-222 修复审计 39 全部发现（2026-12-28 所有者验收通过；6 提交 `4007dc3`..`abcfd08` + 收口 docs）**。安装版本轮重建（尺寸见 CHANGELOG；0.1.0 未升），测试基线 **1310 passed / 0 failed / 1 ignored**（115 targets，零新增依赖）。
- Q-222 落点速记：Must 1 安装 quit 丢子窗口编辑守卫（`any_unsaved` 扩 `doc_windows.sessions`）；CLI 写盘唯一路径 `aimio_config::write_atomic`、proxy userinfo 脱敏、edit 零改动不重写+`--output` 闸；bridge 失败 exit(2)+消费两道闸+`tests/bridge.rs` 端到端；根匹配 key 统一剥 `\\?\` 长度、`workspace_root_for_original` 补测、tag 分支改报 `NoInstallerAsset`；Nice 全做（取消下载接通/删 `skip_version`+9 死 key/`doc_hash` 公开清零 op 哈希/`toggle_task`+callout 清除 op/删 `HtmlCache`/守卫 `mod-`→`ctrl-`）+ 未编号小项。细节见 [research/39](docs/design/research/39-ponytail-audit-2026-12-27.md) 与 CHANGELOG。

## 自验（2026-12-28，Q-222 验收收口）

- 所有者验收通过（2026-12-28）；release 构建 → ISCC → `dist\aimio-0.1.0-setup.exe` 重建（0.1.0 未升，尺寸见 CHANGELOG）。
- 门禁五连（修复轮 HEAD 实测）：fmt exit 0；clippy `-D warnings` exit 0；全量串行 **1310 passed / 0 failed / 1 ignored**（`tmp/q222-test.log`）；check-size 通过（briefs 82>30、tmp 312>20 既有提醒）；check-secrets 通过（384 文件）。
- **未做**：`govern.py verify` 未跑（修复轮与收口轮均未跑，惯例由所有者定期跑）。

## 风险 / 待留意

- **cpui `Ui::quit()` 是硬退**（`runner.rs:227` `requests.quit → event_loop.exit()`，不走 `close_requested` 逐窗询问）。任何「退出前拦截」必须自查 dirty（Q-222 Must 1 即此修法）；后续改动 quit 相关逻辑先核这条。
- **CLI 契约变更两点（本轮起生效）**：`batch` 的 `data` 置 `null`（逐行流即输出）；`edit --format text` stdout 以源文档末尾换行写法结尾（与 `--output`/in-place 产物一致）。schema 未变。
- **`UpdateSettings::skip_version` 已删**：旧配置里的该键读取时被忽略、下次写盘自然消失（测试锁定不回写）。未来做「跳过版本」UI 须重建字段+7 个 dialog 文案 key（见 research/39 发现 11）。
- CLI 写盘唯一路径 `aimio_config::write_atomic`（CLI 私有副本已删）；`settings show` 脱敏覆盖 `api_key`+proxy userinfo，新增敏感字段需同步 `redact`。
- bridge：转发失败=exit 2；消费端两道闸（拖拽挂起/弹层只放行 quick-open）+端到端测试在 `tests/bridge.rs`——改 bridge 先跑它。
- 用户级 `govern.py` 有本地修改（verify 链接检查修正），重装/同步技能时需保留。
- 保留前轮遗留：CI test 串行约 10~16 分钟；工作区路径别名仅在 `gallery::open` 兜底；check-size 常驻提醒 briefs(82>30) 与 tmp(>20)。
