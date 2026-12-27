# 会话交接接口

- 更新：2026-12-28 · 会话主题：**Q-222 修复审计 39 全部发现（实现完成，待所有者验收）** · 分支 `main`（HEAD `3256365`）
- 下一轮首项：所有者验收 Q-222（按 [research/39](../docs/design/research/39-ponytail-audit-2026-12-27.md) 逐条核对；数据安全 Must 1 建议实机验证：开两个文档子窗口、其一留未保存编辑 → 关于页点「立即安装」应拒绝并提示）。**验收通过后主动构建安装版**（release → ISCC，0.1.0 不升）。无待办阻塞。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0（不改）；仓库 `qingbird1983/Aimio`（public）；`v0.1.0` 测试版（prerelease）已发布。
- 前情（均已验收封存）：Q-219/Q-220/Q-221、Q-205-A/B、Q-206（含 GUI-bridge 与应用内更新接线）；审计 39（2026-12-28，`7281332` 落盘）。
- **Q-222（本轮，5 提交 `4007dc3`→`3256365`）**：20 条编号发现全修 + 未编号小项。分组：① app 更新链路（Must 1 安装 quit 丢子窗口编辑守卫 `any_unsaved`、接通取消下载按钮、下载 size 后台线程取、删 `skip_version` 死字段+9 死 key）；② CLI（`envelope::atomic_write` 转发 `aimio_config::write_atomic`、`settings show` 补 proxy userinfo 脱敏、`edit` 零改动不重写+`--output` 闸+换行共用、batch summary 删+布尔判定、`doc_hash` 公开化清零 op 哈希、`set_callout_head` kind 可省=清除、新增 `toggle_task` op）；③ bridge（转发失败 exit(2) 不落 focus/notify、消费端两道闸=拖拽挂起+弹层只放行 quick-open、`validate_bridge_args` 纯函数+`tests/bridge.rs` 5 条端到端）；④ workspace/update/actions/markdown（根匹配 key 统一剥 `\\?\` 长度、`workspace_root_for_original` 补测、tag 不可解析改报 `NoInstallerAsset`、键位守卫 `mod-`→`ctrl-` 归一、删零接线 `HtmlCache`）；⑤ 未编号小项（next-path `--base` 接 `valid_component`、rows 空行补 warnings、table_edit 诚实报错、注释修正、export_text 补测）。
- 门禁五连（HEAD `3256365` 前工作树实测）：fmt exit 0；clippy `-D warnings` exit 0；全量串行 **1310 passed / 0 failed / 1 ignored**（115 targets，基线 1295→1310，`tmp/q222-test.log`）；check-size 通过（briefs 82>30、tmp 312>20 既有提醒）；check-secrets 通过（384 文件）。零新增依赖。

## 自验（2026-12-28，Q-222）

- 修复按审计报告逐条执行；20 条编号 + 未编号项全动；有意决策项（tooltip 收口等）未触碰。
- 新增测试：多窗口 dirty 守卫、`workspace_root_for_original` 三行为、离线/在线根 key 一致性、tag 不可解析跳过、bridge 端到端 5 条、edit 零改动不重写/`--output` 闸/callout 清除+toggle_task、proxy userinfo 脱敏、export_text 分支、`validate_bridge_args`、config skip_version 退役往返。
- **未做**：所有者实机验收；`govern.py verify` 未跑；安装版未重建（等验收）。

## 风险 / 待留意

- **cpui `Ui::quit()` 是硬退**（`runner.rs:227` `requests.quit → event_loop.exit()`，不走 `close_requested` 逐窗询问）。任何「退出前拦截」必须自查 dirty（本轮 Must 1 即此修法）；后续改动 quit 相关逻辑先核这条。
- ** Must 1 验收注意**：安装守卫拒绝时只 toast 不阻断检查/下载；`Downloaded` 态取消下载已可用（`UpdateUi.cancel`）。
- CLI 契约变更两点：`batch` 的 `data` 置 `null`（此前 `requests/failed` 从未被输出过，无消费方）；`edit` 的 `--format text` stdout 现以源文档末尾换行写法结尾（与 `--output`/in-place 产物一致）。schema 未变。
- `UpdateSettings` 删了 `skip_version`：旧配置里的该键读取时被忽略、下次写盘自然消失（测试锁定不回写）。未来若做「跳过版本」UI 需重建字段+文案（7 个 dialog/skip key 已删，见 research/39 发现 11）。
- CLI 是新交付面：写盘唯一路径 `aimio-config::write_atomic`（CLI 私有副本已删）；`settings show` 脱敏覆盖 `api_key` 与 proxy userinfo，新增敏感字段需同步 `redact`。
- bridge 消费端已有端到端测试（`tests/bridge.rs`）；改 bridge 先跑它。转发失败=exit 2，不改。
- 用户级 `govern.py` 有本地修改（verify 链接检查修正），重装/同步技能时需保留。
- 保留前轮遗留：CI test 串行约 10~16 分钟；工作区路径别名仅在 `gallery::open` 兜底；check-size 常驻提醒 briefs(82>30) 与 tmp(>20)。
