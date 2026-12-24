# 会话交接接口

- 更新：2026-12-25 · 会话主题：**Q-215 修复审计 35 全部发现（20 条编号 + 1 条未编号 Should + 13 条 Nice）已完成，门禁全绿（1124 测试 0 失败），待所有者实机验收** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-215（2026-12-25 修复完成待验收；上一轮验收基线 Q-214/Q-213/Q-211 均通过）**：按所有者指示修复 [调研 35](../docs/design/research/35-ponytail-audit-2026-12-25.md) 全部发现（修复明细见 CHANGELOG Q-215 条目）。要点回顾：
  - **Must 5 条**（Q-211/Phase-21 三条新状态层的失效与清理面）：阅读视图「清除译文缓存」对新分域布局失效（递归遇 `translation/` 整目录删除）；开箱默认域错位（未配置免费源时域/scope 与 provider 同口径回退 `ALL[0]`，测试断言同步更新）；删目录→重建同名幽灵节点（`write_dir_node_pruning_gone_children` 剪除消失子目录节点文件 + `forget_dir_cache_under` 清 `sidebar_loaded`/`sidebar_wants`）；外部修改零失效（`DirNode.dir_mtime` v4 命中校验，mtime 不一致 live 重读自愈）；宫格空文件夹卡摘要回填后消失（`entries_from_listing` 加 `keep` 例外）。
  - **Should 15 条**：落地竞态域字段（`LoadedDocument.domain/workspaces`，不匹配重读）；远程 Failed 会话重置；Loading 骨架期解锁拦截；死读盘线程转 `Failed`；草稿外部同名拒绝覆盖（新文案 `common-save-draft-exists`）；窗口块缓存超限 retain；远程图在飞上限 8（`REMOTE_INFLIGHT_LIMIT`，让位+按布局顺序补发）；缩略预取窗口脱离取消（新旧无交集 → cancel）；UI 帧同步 IO 三处后台化（设置页统计/根摘要/目录节点读——统一「首帧短暂等待 100ms 等效同步、超时骨架先行 + 收割回填」模式，`harvest_dir_load`/`apply_dir_load`/`wait_roots_load`/`harvest_roots_load`/`StorageUi.inflight`）；路径归一收敛（`aimio-translate::normalized_path_text` 共享 util：剥 `\\?\` + `\\?\UNC\`→`\\` + Unicode 折叠，`plain`/`folder_key` 补 UNC，桶删除双候选）；级联移除补清 `expanded`/`sidebar_wants`；刷新保兄弟摘要；窗口签名注释诚实化；type-over 不整篇克隆（`InputAssistHit` enum + `Box<EditPlan>`/`Box<SmartRollback>`，文档未变只移光标不占撤销步）；本地图双宿主分别注入（`LocalDecodeOutcome`/`DecodedImage`/`GifFrame` 补 Clone，位图 Arc 共享廉价克隆）。
  - **Nice 13 条**：`move_block_to` 原位 Ok；`resync` id→idx HashMap；`preview_prefix_len` 松散列表空行探一行（`continues_loose_list`）；`$$` 闭合同口径（两处）；`set_deferred_local_images` 统一失效口径；两处取消清 `suppress_sidebar_sync`；`debug_log` 惰性闭包（14 调用点）；宫格槽位索引化（`Slot.index`，每卡每帧 2 次 clone→1 次，layout 测试断言同步改 index）；启动维护移后台；`dir_size`/`collect_files` 不跟符号链接；工作区卡「N 项」统一直接项数；目录写盘线程/deferred 克隆已随后台化自然消化。
- **结构变化（600 行守卫）**：`dir_cache.rs`/`media/image/cache.rs` 内嵌测试拆出 `dir_cache_tests.rs`/`cache_tests.rs`；`workspace/document.rs` 的未保存确认对话框拆至 `workspace/unsaved_dialog.rs`（调用点 `shell/title_bar.rs` 改路径；`UnsavedProceed` 仍留 document.rs）。
- **注意**：`t!("errors-load-interrupted")` 为死读盘线程文案；`REMOTE_INFLIGHT_LIMIT=8` 与 `DIR_LOAD_SYNC_WAIT`/`ROOTS_SYNC_WAIT`/`STORAGE_SYNC_WAIT=100ms` 是后台化等待上限（本地盘等效同步、SMB 断连最多卡 100ms 后骨架先行）。
- 上一轮验收记录（Q-214 缩略图/远程徽标、Q-213 列表映射与图标、Q-211 渐进加载、Q-212 冻结缩放、Phase-21 等）见 CHANGELOG 与 roadmap；方案文档在 `docs/design/plans/`。

## 证据 / 门禁（Q-215，2026-12-25）

- `cargo fmt --all -- --check` ✅；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` ✅。
- `cargo test --workspace --locked --offline --no-fail-fast`：**1124 通过 0 失败**（基线 1110；新增 14 条回归：`clear_cache_removes_workspace_bucket_and_domain_layout`、`unconfigured_free_source_falls_back_to_the_default_source_domain`、`cache_scope_isolates_*`（断言更新）、`remove_workspace_cache_bucket_covers_the_canonicalized_bucket`、`plain_restores_unc_form_after_canonicalize_prefix`、`pruning_gone_children_removes_ghost_node_files`、`stale_node_rereads_when_directory_mtime_changes`、`removing_workspace_clears_its_expanded_paths`、`refresh_keeps_sibling_folder_summaries`、`entries_from_listing_uses_folder_summary_counts_and_first_doc`（keep 例外断言更新）、`clear_remote_resets_the_remote_session_state`、`draft_save_refuses_to_overwrite_a_preexisting_target`、`dead_load_thread_lands_in_failed_instead_of_a_stuck_skeleton`、`inflight_limit_blocks_overflow_and_recovers_after_harvest`、`disjoint_window_cancels_the_stale_prefetch_thread`；`cache_path_folds_path_case_on_windows` 旁新增非 ASCII 折叠测试）。
- `bash scripts/check-size` ✅（briefs 82>30 / tmp 237>20 两项既有提醒）；`bash scripts/check-secrets` ✅（352 文件）。
- `Cargo.lock` 零新包零升级。
- 既有并行 flake 仍在风险簿（`gallery_breadcrumb_back_plays_exit_transition` 等），单跑/复跑通过。

## 下一步

1. **Q-215 所有者实机验收**：重点走「清除译文缓存（阅读视图 + 设置页两路径）」「开箱未选源翻译 + 设置页选源后不重翻」「删目录重建同名（宫格/侧栏内容正确）」「外部编辑器改目录后重进自愈」「宫格新建空文件夹不消失」「慢盘/断连盘场景观感」「草稿目标被外部占用时 Ctrl+S 提示」。验收通过后重建安装版（0.1.0 未升）。
2. `cargo xtask selfcheck --shots` 本轮未跑（shots 视觉快照与本次行为修复无交集；验收轮需要时再跑）。
3. 既有 backlog：Q-201 统一浮层宿主（首项）、Q-205 动作注册表与 CLI 主命令、`settings-models.md` 草案收口等，见 roadmap §3。

## 风险 / 待留意

- **后台化等待语义**（Q-215·14）：`ensure_dir_loaded`/`roots_entries`/设置页统计在「首次发起的那一帧」最多同步等待 100ms；本地盘 <5ms 无感，映射盘/SMB 断连时每目录首帧最多 100ms 后骨架先行、后续帧收割回填（`apply_dir_load` 会使 `gallery_cards/rows` 失效并 wake）。若所有者反馈断连盘上仍有卡顿，下一轮把等待上限调小或完全骨架先行。
- 节点 v4（`DirNode.dir_mtime`）：旧 v3 节点因版本不符全部重读一次并落盘新格式（一次性成本）；mtime 是秒级精度——同秒内外部增删文件可能要等下一次变化才自愈（单测用轮询等待处理，实机场景自然跨秒）。
- `preview_prefix_len`/`safe_prefix_len` 的 `$$` 闭合口径变严：行内/行文含 `$$` 不再提前闭合；`$$ … $$` 单行公式仍由开启分支处理（`rest.contains("$$")`）。若缩略图出现公式未闭合截断（更保守方向），属预期行为。
- `InputAssistHit` 改 enum（`Plan{Box<EditPlan>,…}`/`Selection(DocSelection)`）：外部消费方只有 `history::type_text_assisted`；闭字符跳过现在不产生撤销步也不打断 Typing 分组（原实现推 patches 空的 Typing 步）。
- 后台线程清缓存（Q-215·启动维护）：`prune_translation_cache`/legacy 清理在启动线程执行，只删过期/旧布局条目，与主线程写新缓存无冲突；如需诊断可临时把线程改回同步。
- 本地图片 Clone 链（`LocalDecodeOutcome`/`DecodedImage`/`GifFrame`/`GifAnimation` derive Clone）：位图为 Arc 共享，克隆廉价；不要在这些类型里塞非 Arc 大缓冲。
- 历史风险簿条目仍然有效：`LayoutCache` 复用签名依赖 `Block::origin_hash` 不变量、动效守卫白名单 4 文件、check-size 的 briefs/tmp 提醒、并行 flake 三例。
