# 工作上下文交接卡

- 更新：2027-01-01（会话主题：启动链路 WikiLink 同步扫描回归修复）

## 当前状态（对照 roadmap 看板）

- 治理：T2 标准、模板版本 v2.1。版本 **0.1.5（已发布，Release workflow 成功）**，仓库 `qingbird1983/Aimio`（public，base `main`）。
- 分支：当前 `phase-30-markdown-dialects`（未推送/未合并）；Phase-30 M1~M6 已完成并验收（M6 收尾提交 `589cfce`），本轮修复在其上新增提交（`fix(app): skip wikilink directory scan for documents without links`）。
- 安装版（含本轮修复，所有者 2027-01-01 实机验收通过）：`target\release\aimio.exe` 24,464,896 B（17:55:39，sha256 `119bf1b923053d926e686d934f6e4e2ee1e08f1191ceccfbee1d3667404aac2d`）；`dist\aimio-0.1.5-setup.exe` 8,886,175 B（18:02:28，sha256 `e3a797a44273d9080ca49f9f6df29f2b53e7836bda8df1e2fdae123ae74f149f`）。GitHub Release v0.1.5 资产保持原 CI 构建不变。

## 本轮完成了什么（2027-01-01，启动链路修复）

1. 现象：资源管理器双击 md 文档（如 `E:\Warehouse\异步子智能体大团队思路调研与重启借鉴.md`，53KB 无 WikiLink），要 1–2 秒才弹出窗口/内容；此前秒开。
2. 根因（Phase-30 M4 `b54c0fa` 回归）：`crates/aimio-app/src/workspace/wiki.rs::sync_wiki_links` 缓存键含 `revision`/`units_generation`/`units_ready`，变化即重算；不管文档有无 WikiLink 都调用 `wiki_files` → `app.scanned` 无该根时 `collect_files(文档所在目录)` 同步递归扫描到 50k 条目上限。无工作区文档根回退到文档所在目录（`E:\Warehouse` 有 33 万条目，debug CLI 扫描 2.6 秒）；长文档渐进解析多次改变代次 → 多次重扫，首帧即卡。
3. 修复（`crates/aimio-app/src/workspace/wiki.rs`）：
   - `links.is_empty()` 时只记录缓存键、清空 targets/status，不访问文件系统。
   - 文件表缓存 `WikiLinksState.files: Option<(root, scan_epoch, Vec<PathBuf>)>`，仅当根变化或 `scan_epoch` 变化才重取；文档 revision/解析代次变化复用缓存。
4. 测试：`workspace::links::tests` 新增 2 条（无 WikiLink 不建文件表；解析代次变化复用文件表、`scan_epoch` 变化才重取新文件），共 7 条通过；全量 `cargo test --workspace` **1614 passed / 0 failed**（一次并行跑曾偶发 `base_media_source_toggle_expands_with_fold_animation` 失败，单跑与重跑通过）；fmt、`cargo clippy --workspace --all-targets --locked -- -D warnings`、check-size（1 项既有软上限提醒）、check-secrets 通过。
5. 实测：`target\release\aimio.exe`（17:55:39 构建）带目标文档冷启动到窗口标题出现 3 次：226 / 94 / 110 ms。

## 下一步（按优先级）

1. 本轮修复已验收且安装版已重建（见上）；等所有者决定分支推送/合并与后续阶段。
2. backlog 新增：WikiLink 文件表后台扫描（无已扫描工作区/大根目录首次仍有同步扫描一次；`wiki_click_target` 点击仍实时扫描）。
3. 既有 backlog：转义 `\#tag` 源字节修复、`![[文档]]` 文档嵌入、定义列表 B3、Emoji 短码 B8、`aimio-platform` 管道测试 CI flaky。

## 未决问题

- 无。

## 关键提醒

- 本轮只改 `workspace/wiki.rs` + 2 条测试 + 文档记录；未改解析/渲染语义。
- WikiLink 文件表缓存只在根或 `scan_epoch` 变化时刷新；显示侧缺失态可能滞后到下一次扫描代次变化，点击时 `wiki_click_target` 仍实时扫描判定最新。
- 测试基线：Phase-30 M6 后 1612/0/1，本轮修复后 **1614 passed / 0 failed**。
