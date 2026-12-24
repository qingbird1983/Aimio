# 会话交接接口

- 更新：2026-12-25 · 会话主题：**Q-215 审计 35 修复轮闭环——所有者实机验收通过，安装版已重建（0.1.0 未升），已封存** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-215 已验收封存（2026-12-25）**：审计 35 全部发现（5 Must + 15 Should 含 1 条未编号 + 13 Nice）修复（提交 `99d4f50`）→ 所有者实机验收通过 → 安装版重建：`cargo build --release -p aimio --locked`（4m00s）→ `ISCC.exe installer\aimio-md.iss`（4.84s）→ `dist\aimio-md-0.1.0-setup.exe` **8,288,378 B**（2026-12-25 06:31，0.1.0 未升）。修复明细见 CHANGELOG Q-215 条目。
- **已验收封存链**：Q-194~198、Phase-20 M1~M4、Q-200~204、Phase-21、Q-211~215（细节见 roadmap/CHANGELOG）。全量测试基线 **1124 通过 0 失败**（Q-215 后，较 1110 +14 回归）。门禁全绿（fmt/clippy -D warnings/check-size/check-secrets）；check-size 常驻提醒 briefs（82>30）与 tmp（237>20）。无超 600 行文件（dir_cache/cache 测试拆出、unsaved_dialog 拆出）。研究账本已到 35（审计报告），下一份 36。
- **结构与口径备忘（Q-215 引入，后续改动的直接上下文）**：
  - 后台化统一模式：`DIR_LOAD_SYNC_WAIT`/`ROOTS_SYNC_WAIT`/`STORAGE_SYNC_WAIT` = 100ms——首帧短暂等待等效同步、超时骨架先行、后续帧收割回填（`harvest_dir_load`/`apply_dir_load`/`wait_roots_load`/`harvest_roots_load`/`StorageUi.inflight`）。
  - 节点文件 v4：`DirNode.dir_mtime`（目录自身 mtime 基线），命中校验不一致走 live 重读；目录重写走 `write_dir_node_pruning_gone_children`（剪除消失子目录节点文件）。
  - 路径归一唯一真源 `aimio-translate::normalized_path_text`（剥 `\\?\`、`\\?\UNC\`→`\\`、Unicode 折叠）；译文域判定默认免费源回退 `FreeSource::ALL[0]`（见 `aimio-workspace/src/document.rs`）。
  - `InputAssistHit` enum（`Plan{Box<EditPlan>,…}`/`Selection(DocSelection)`）；`REMOTE_INFLIGHT_LIMIT=8`；`t!("errors-load-interrupted")` 为死读盘线程文案。

## 下一步

1. 无 Q-215 遗留。既有 backlog：Q-201 统一浮层宿主（首项）、Q-205 动作注册表与 CLI 主命令、`settings-models.md` 草案收口等，见 roadmap §3。
2. 研究账本下一份 36（新的调研/审计按需立项）。

## 风险 / 待留意

- **后台化等待语义**（Q-215·14）：`ensure_dir_loaded`/`roots_entries`/设置页统计在「首次发起的那一帧」最多同步等待 100ms；本地盘 <5ms 无感，映射盘/SMB 断连时每目录首帧最多 100ms 后骨架先行、后续帧收割回填。若所有者后续反馈断连盘上仍有卡顿，下一轮把等待上限调小或完全骨架先行。
- 节点 v4（`DirNode.dir_mtime`）：旧 v3 节点因版本不符全部重读一次并落盘新格式（一次性成本）；mtime 是秒级精度——同秒内外部增删文件可能要等下一次变化才自愈（实机场景自然跨秒）。
- `preview_prefix_len`/`safe_prefix_len` 的 `$$` 闭合口径变严：行内/行文含 `$$` 不再提前闭合；`$$ … $$` 单行公式仍由开启分支处理。若缩略图出现公式未闭合截断（更保守方向），属预期行为。
- `InputAssistHit` enum：外部消费方只有 `history::type_text_assisted`；闭字符跳过不产生撤销步也不打断 Typing 分组。
- 后台线程清缓存（启动维护）：`prune_translation_cache`/legacy 清理在启动线程执行，只删过期/旧布局条目，与主线程写新缓存无冲突。
- 本地图片 Clone 链（`LocalDecodeOutcome`/`DecodedImage`/`GifFrame`/`GifAnimation` derive Clone）：位图为 Arc 共享，克隆廉价；不要在这些类型里塞非 Arc 大缓冲。
- 历史风险簿条目仍然有效：`LayoutCache` 复用签名依赖 `Block::origin_hash` 不变量、动效守卫白名单 4 文件、check-size 的 briefs/tmp 提醒、并行 flake 三例（`gallery_breadcrumb_back_plays_exit_transition` 等）。
