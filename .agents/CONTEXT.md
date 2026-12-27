# 会话交接接口

- 更新：2026-12-28 · 会话主题：**修复宫格返回目录后重开同一文档预览白屏** · 分支 `main`
- 下一轮首项：待所有者验收本轮修复（验收后按惯例重建安装版，0.1.0 不升）；其余按 §3.1 backlog 顺序取。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0（不改）；仓库 `qingbird1983/Aimio`（public）；`v0.1.0` 测试版（prerelease）已发布。
- 前情（均已验收封存）：Q-222 修复审计 39 全部发现（2026-12-28 验收通过并重建安装版）、Q-219/Q-220/Q-221、Q-205-A/B、Q-206；细节见 CHANGELOG 与 roadmap。
- 本轮修复：从宫格打开文档 → 面包屑回目录 → 再开同一文档，预览白屏（编辑页正常、切回预览正常、再回目录重开又白屏）。根因：离开文档页的工作集回收 `rich_editor.clear()` 把唯一活文档 `RichDoc` 一起清掉，`open_document` 同路径短路不再解析，预览页读到 `editor=None` 只画骨架。修复：新增 `RichEditor::release_editing_session` 与 `RichEditorState::release_document_page`，离开文档页保留活文档模型、只丢历史/选区/待定样式与覆盖层状态；`gallery/memory.rs` 改调它。新增回归测试 `gallery::memory::tests::reopening_same_document_from_gallery_still_renders_preview`。

## 自验（2026-12-28，本轮修复）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；全仓串行 `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1` 115 targets **1311 passed / 0 failed / 1 ignored**（`tmp/same-doc-test.log`，基线 1310→1311）；`scripts/check-size` 通过（briefs 82>30、tmp >20 既有提醒）；`scripts/check-secrets` 通过（384 文件）。
- **未做**：实机验收（待所有者）；`govern.py verify`（惯例由所有者定期跑）；安装版未重建（待验收后按惯例）。

## 风险 / 待留意

- cpui `Ui::quit()` 是硬退（`runner.rs:227`），退出前拦截必须自查 dirty（Q-222 Must 1 修法）；后续动 quit 相关逻辑先核这条。
- CLI 契约变更两点（Q-206 起生效）：`batch` 的 `data` 置 `null`；`edit --format text` stdout 以源文档末尾换行写法结尾。schema 未变。
- `UpdateSettings::skip_version` 已删：旧配置读取时忽略、写盘自然消失；未来做「跳过版本」UI 需重建字段+7 个 dialog 文案 key。
- CLI 写盘唯一路径 `aimio_config::write_atomic`；`settings show` 脱敏覆盖 `api_key`+proxy userinfo，新增敏感字段需同步 `redact`。
- bridge：转发失败=exit 2；消费端两道闸；改 bridge 先跑 `tests/bridge.rs`。
- **Q-211 工作集回收边界**（见 P-070）：离开文档页只回收排版/图片/历史等页面工作集，唯一活文档 `RichDoc` 必须保留（预览直接消费它）；同路径短路返回不会重新解析，别在别处把它清空。
- 用户级 `govern.py` 有本地修改（verify 链接检查修正），重装/同步技能时需保留。
- 保留前轮遗留：CI test 串行约 10~16 分钟；工作区路径别名仅在 `gallery::open` 兜底；check-size 常驻提醒 briefs(82>30) 与 tmp(>20)。
