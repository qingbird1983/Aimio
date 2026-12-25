# 会话交接接口

- 更新：2026-12-25 · 会话主题：**Phase-22 编辑器媒体块交互（M1~M4 + 二轮修订已实现，待所有者实机验收）** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-216 已验收封存（2026-12-25）**：宫格/资料库根视图文件夹卡项数只统计当前文件夹**直接一层**的支持格式文件数（不含子目录、不递归更深层）；当前层无文件即使子目录里有文件也显示 0 项（空目录隐藏条件仍按直接子目录+文件总数，只含子目录的文件夹保留卡片显示 0 项）。改动：`aimio-gallery` `index.rs`/`workspace_view.rs` 计数口径 + `index_tests`/`workspace_view`/`prefetch_tests` 断言；`gallery-cards.md` §2.4、`pages.md`、`q-156` 方案同步。内存实测：统计数字自身仅约 +0.2 MB（可见 8–16 卡，不随目录总数/本层文件数增长），大头是既有前纸缩略（+0.7~0.9 MB private）；所有者另确认宫格页内存大头来自缩略图与卡片、切列表视图明显下降（维持现状）。所有者验收通过 → 安装版重建：`cargo build --release -p aimio --locked`（3m26s）→ `ISCC.exe installer\aimio-md.iss`（3.98s）→ `dist\aimio-md-0.1.0-setup.exe` **8,287,574 B**（2026-12-25 10:08:52，0.1.0 未升）。明细见 CHANGELOG Q-216 条目。
- **Q-215 已验收封存（2026-12-25）**：审计 35 全部发现修复（提交 `99d4f50`）→ 所有者实机验收通过 → 安装版重建：`cargo build --release -p aimio --locked`（4m00s）→ `ISCC.exe installer\aimio-md.iss`（4.84s）→ `dist\aimio-md-0.1.0-setup.exe` **8,288,378 B**（2026-12-25 06:31，0.1.0 未升）。
- **已验收封存链**：Q-194~198、Q-200~204、Phase-20 M1~M4、Phase-21、Q-211~216（细节见 roadmap/CHANGELOG）。全量测试基线（Phase-22 三轮后）**1145 通过 0 失败 1 ignored**。门禁全绿（fmt/clippy -D warnings/check-size/check-secrets）；check-size 常驻提醒 briefs（82>30）与 tmp（237>20）。无超 600 行文件。研究账本已到 35，下一份 36。
- **结构与口径备忘（Q-215 引入，后续改动的直接上下文）**：
  - 后台化统一模式：`DIR_LOAD_SYNC_WAIT`/`ROOTS_SYNC_WAIT`/`STORAGE_SYNC_WAIT` = 100ms——首帧短暂等待等效同步、超时骨架先行、后续帧收割回填（`harvest_dir_load`/`apply_dir_load`/`wait_roots_load`/`harvest_roots_load`/`StorageUi.inflight`）。
  - 节点文件 v4：`DirNode.dir_mtime`（目录自身 mtime 基线），命中校验不一致走 live 重读；目录重写走 `write_dir_node_pruning_gone_children`（剪除消失子目录节点文件）。
  - 路径归一唯一真源 `aimio-translate::normalized_path_text`（剥 `\\?\`、`\\?\UNC\`→`\\`、Unicode 折叠）；译文域判定默认免费源回退 `FreeSource::ALL[0]`（见 `aimio-workspace/src/document.rs`）。
  - `InputAssistHit` enum（`Plan{Box<EditPlan>,…}`/`Selection(DocSelection)`）；`REMOTE_INFLIGHT_LIMIT=8`；`t!("errors-load-interrupted")` 为死读盘线程文案。
  - 宫格文件夹卡「N 项」口径（Q-216）：`GalleryEntry.child_count` = 当前层直接支持格式文件数（`entries_from_listing` 取摘要 `file_count`、扫描树路径只计直接 `Kind::File`、根视图取本层文件/直接文档数）；不统计子目录与更深层，当前层无文件显示 0 项。

## 下一步

1. **Phase-22 编辑器媒体块交互 M1~M4 + 二轮修订已实现（2026-12-25，所有者确认 D1~D8；二轮按验收反馈重构）**：方案 [plans/phase-22-editor-media-blocks.md]（§9 二轮修订记录）、设计稿 [specs/phase-22/00-media-blocks.md]；公式 / Mermaid / 独占图片编辑态默认折叠源码，统一源码卡（`source_reveal` 进度裁剪展开、复制对号/关闭），括号键盘进入自动展开/Esc 移出光标，`preview::lightbox` 图表矢量 viewer。**二轮**：① 统一媒体域——`typeset/media_card.rs` 让全部媒体（公式 / 图表 / 全部图片语法含 HTML 块 `<img>`/`<picture>`、行内 `RawHtml` `<a><img>`、表格图）登记 `MediaSlot`，`LaidBlock.media/chrome` 静态几何；`scene::emit_media_chrome` + `scene/build_chrome.rs::emit_block_chrome` 按瞬态 `UiState`（`media_hover`/`media_action_hover`/`block_hover`/`block_hover_action`，不再进缓存键）发射命中/换色，悬停零重排（`cache.last_misses == 0`）；app `overlay::paint_media_chrome` 在图片之上画环与按钮（画布声明在图片之后、`.track_pointer()`）——修复预览代码块/表格复制钮悬停卡顿 + 整窗缓存命中统计回填（`cache_window::record_window_hit`）。② 焦点环 1px 像素对齐发丝线、公式/图表全内容列宽、图片环外扩 8z；`button_rects` 放不下居中；移除链接同底色；点击源码/放大不再跳文首（去掉按下抢焦与 `toggle_source` follow）；滚动后 zoom/点击保持滚动位置。③ HTML 图片链接编辑：`document/image_link_{context,set,remove}_at` + `image_link_html.rs`（标签扫描/href+alt 转义写回/本地实体解码/包裹或去 `<a>`/`skip_tables`）+ `image_link_runs.rs`（行内 `RawHtml` run 配对），`html_bridge` 写 `object_anchor`，`HitPayload::ImageLinkEdit` 带 `index`；`media_link.rs` 浮层携带 `index`。**三轮（验收反馈）**：① 取消点击图片 / 引用图顶部裸态编辑条——删除 `ImageEdit` 状态 / 渲染 / 触发，`inline_edit::open_at` 仅对行内公式返回 true 弹锚定浮层，图片点击走落光标（`structure_guard` 反向锁定）；② 源码卡删除卡头发丝分隔线，卡顶 = `MediaSlot.content_bottom + 8z`（公式 / 图表为媒体绘制框底，图片为图片底；编辑态独占图片不排 alt 题注、阅读态保留；块高 `max(media_h, card_y + visible_h)`）；③ 源码框点击激活编辑蓝环：`BlockUiState.source_active`（app 按编辑页聚焦且光标在源码块置位）→ 边框 1px `ui_accent` 发丝线，失焦 / 外点恢复 `code_border`；④ HTML 图片 / 徽标 / 行内图 / 表格无 source 槽 / 源码钮 / 源码卡（仅公式 / Mermaid / Markdown 独占图片可展开；新增 core `phase22_html_media.rs::html_images_and_tables_have_no_source_card_in_editing` + app 同名回归，截图里 HTML 图片 / 表格源码来自上一版构建旧行为）。**已知边界**：HTML 表格内图片仅环+放大无链接编辑；HTML 图片 / 徽标 / 行内图 / 表格无源码卡；编辑态独占图片不排 alt 题注（阅读态保留）；占位图 `zoomable=false`；相对链接不出现 `Link` 钮。**下一步：所有者实机验收（含亮暗视觉走查、悬停即时性、滚动与跳文首、源码卡 8px / 无分隔线 / 激活蓝环、HTML 链接面板）；验收通过后再构建安装版（默认不升 0.1.0），未验收前不重建安装版。**
2. 无 Q-216 遗留。既有 backlog：Q-201 统一浮层宿主（首项）、Q-205 动作注册表与 CLI 主命令、`settings-models.md` 草案收口等，见 roadmap §3。
3. 研究账本下一份 36（新的调研/审计按需立项）。

## 风险 / 待留意

- **后台化等待语义**（Q-215·14）：`ensure_dir_loaded`/`roots_entries`/设置页统计在「首次发起的那一帧」最多同步等待 100ms；本地盘 <5ms 无感，映射盘/SMB 断连时每目录首帧最多 100ms 后骨架先行、后续帧收割回填。若所有者后续反馈断连盘上仍有卡顿，下一轮把等待上限调小或完全骨架先行。
- 节点 v4（`DirNode.dir_mtime`）：旧 v3 节点因版本不符全部重读一次并落盘新格式（一次性成本）；mtime 是秒级精度——同秒内外部增删文件可能要等下一次变化才自愈（实机场景自然跨秒）。
- `preview_prefix_len`/`safe_prefix_len` 的 `$$` 闭合口径变严：行内/行文含 `$$` 不再提前闭合；`$$ … $$` 单行公式仍由开启分支处理。若缩略图出现公式未闭合截断（更保守方向），属预期行为。
- `InputAssistHit` enum：外部消费方只有 `history::type_text_assisted`；闭字符跳过不产生撤销步也不打断 Typing 分组。
- 后台线程清缓存（启动维护）：`prune_translation_cache`/legacy 清理在启动线程执行，只删过期/旧布局条目，与主线程写新缓存无冲突。
- 本地图片 Clone 链（`LocalDecodeOutcome`/`DecodedImage`/`GifFrame`/`GifAnimation` derive Clone）：位图为 Arc 共享，克隆廉价；不要在这些类型里塞非 Arc 大缓冲。
- 历史风险簿条目仍然有效：`LayoutCache` 复用签名依赖 `Block::origin_hash` 不变量、动效守卫白名单 4 文件、check-size 的 briefs/tmp 提醒、并行 flake 三例（`gallery_breadcrumb_back_plays_exit_transition` 等）。
- **Phase-22 悬停 / chrome 口径**：任何悬停字段（`media_hover*`/`block_hover*`）都只放 `UiState` 顶层，不进 `BlockUiState`/缓存键；媒体 chrome 绘制顺序依赖「图片在画布之前声明」，新页面若用 `paint_media_chrome` 需保持该顺序；`document` 层自带 HTML 实体解码（不 import `semantic`，`dependency_guard` 守卫）；`LayoutCache` 整窗命中与悬浮面板均依赖本帧 `last_misses` 统计（`record_window_hit`）。
