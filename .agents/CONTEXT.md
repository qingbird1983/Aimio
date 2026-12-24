# 会话交接接口

- 更新：2026-12-25 · 会话主题：**Q-213 列表/侧栏缓存映射与文件属性图标实现完成、全门禁通过，待所有者实机验收；Q-211 已验收（安装版已重建 8,242,486 B）** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-213（2026-12-25，当前待验收；方案 [q-213](../docs/design/plans/q-213-cache-mapped-list-and-tree.md)）**：所有者验收 Q-211 后反馈列表/侧栏只映射目录缓存与属性图标。已完成：`aimio-gallery::list_rows_from_listing` 直接由当前目录 `DirListing` 映射 `ListRow`（不经宫格前纸/摘要占位；空目录保留与侧栏/缓存一致；文件按 formats 过滤；共享排序比较保证与宫格同序；不触内容/摘要/缩略）；`rebuild::rows_for` → `data::rows_for_listing`；`aimio-workspace::file_kind` + `ui::icons::file_kind_icon/file_icon` 映射 cpui 图标（Markdown → `FileMarkdown`、图片/代码/脚本/配置/JSON/数据/文本/归档/音视频/字体/其它各自图标；目录 Folder/FolderOpen），列表行 `ListRow.file_kind` 与侧栏文件行接入。缓存时机保持按需每层（添加工作区只建根层；子层首次进入/展开才建；无变化不重建；仅手动重扫/Quick Open 首次全量扫描，与列表/侧栏无关）。单测与 Harness 回归锁定（见下）。
- **Q-211（2026-12-25 所有者实机验收通过“流畅，内存占用比之前低”；安装版已重建至 `dist\aimio-md-0.1.0-setup.exe` 8,242,486 B，0.1.0 未升）**：按 [规范 12 交互优先与渐进加载](../docs/design/standards/12-interaction-first.md) 与 [方案](../docs/design/plans/q-211-long-document-progressive-load.md) 落地：
  - 2026-12-25 全链路收口：① 根视图轻摘要（`read_root_summary` 只读工作区根直接层；`roots_entries` 先查 `gallery_roots` 缓存，miss 才读；不加载目录节点/子目录摘要/侧栏树）；② 目录节点升级 v3 只存本层直接项，文件夹卡摘要按可见卡 + 下一行后台懒补（`gallery/folder_summary.rs`，屏外占位不显示假 0 项，摘要到达后空目录隐藏并触发首文档缩略）；③ 缩略图首页流式截取（`preview_prefix_len` 行/块边界到行数即停，`read_preview_source` 逐行读到达即停不读整篇，只常驻首页片段）；④ `translate_base.clear()` 在离开文档页及切/清文档时释放译文行缓存；⑤ 回归断言锁定工作集（根视图 2 根摘要+2 缩略且 `dir_cache`/`sidebar_loaded` 为空、40 文件夹仅可见窗口补摘要、长文档缩略 <4KB 首页片段）；测试拆出 `dir_view_tests.rs`/`index_tests.rs` 守 600 行。
  - 四类文档页（预览/双栏/源码/编辑）动作帧只出骨架；后台读盘/读缓存，32KB 安全前缀先出首屏，再后台整篇替换解析；`Document::Loaded` 不再保存全文（由 `source` 持有），AST 不常驻；解析线程代次可取消。
  - 排版窗口键复用 + 块级骨架按视口增量实排（滚出视口估算占位、进入视口才真排）；编辑页 ≥32KB 会话后台构建；进编辑首帧 0.46ms。
  - 本地/data 图片延迟模式 + 后台解码注入（当前视口全部可见需求并发解码，取消 4 并发上限并避免重复解码）；远程图磁盘读取/解码、下载+解码全后台，首屏远程图无并发门槛按布局顺序全量发起，初始失败 0.5s/1.5s/4s 退避重试（最多 4 次，`still`/升级失败不重试）；图片需求只登记当前视口块（首屏先文字后首屏图片，下方滚动接近再登记）；`ImageCache` 高水位 64MB/低水位 48MB 按上一代→最久未访问→注入远程回收。
  - 离开文档正文页释放编辑会话/源码布局/本地图片/远程会话/阅读排版与图片缓存（保留文档模型懒回填）；切换文档释放上一文档全部缓存；排版实排块超视口 ±2×余量按最远先回收为估算占位；侧栏树仅展开且可见时加载，目录节点缓存 32→24 高低水位按最久未访问回收并保护当前相关目录；宫格缩略加载窗口为可见行 + 下一行，保留缓冲含上方一行已加载行（冻结期间任务/缓存/预取保持不动，滚动微调不重启在途线程）。
  - 实测（1MB 合成文档、约 13k 块、debug 离屏）：打开动作 0.21ms、骨架帧 1.5ms、前缀首屏约 29ms（原约 1.5s）、稳态阅读帧 9–10ms、滚动换视口 0.74–1.91ms（原 37–40ms）、编辑稳态 9–11ms；残余整篇落地首帧 71–73ms（全篇估算骨架）。
- **Q-212 宫格改宽缩略图冻结缩放（已验收）**：体宽变化期间缩略图冻结基准用容器 `.scale()` 跟随，停止约 120ms 后每帧预算 2 张重排；细节见 CHANGELOG 与方案。
- **Phase-21 数据目录/目录缓存/宫格卡顿（已验收）**：目录节点每目录一文件且自带子目录轻量摘要，只读目标层；宫格/列表不联动侧栏、侧栏操作仍联动；规范 12 已立。
- **其它已验收**：Phase-20 编辑器强化（M1~M4；拖拽动效顺延 backlog）、Q-204/203/202/200/199/198/196/195/194、Phase-18/17/16/15/14/13 等；未闭环 backlog 见 roadmap §3（首项 Q-201 统一浮层宿主，其后 Q-205/Q-206）。

## 证据 / 门禁

- **Q-213（2026-12-25）**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（95 target，0 失败）、`cargo xtask selfcheck --shots`（fmt/clippy/check/test/check-size/check-secrets/10 shots 全 PASS；日志 `%TEMP%\aimio-selfcheck-q213.log`）、`check-size`、`check-secrets` 通过。新增回归：`index_tests::list_rows_from_listing_maps_cache_without_summaries_and_keeps_empty_dirs`、`index_tests::list_rows_from_listing_matches_gallery_sort_order`、`file_kind::tests::file_kind_maps_extensions_case_insensitively`、`ui::icons::tests::file_icons_map_markdown_and_other_types`、`gallery::list_tests::list_view_maps_cached_directory_tree_without_summaries_or_thumbnails`、`sidebar::gate_tests::sidebar_expanding_folder_reads_only_that_layer`；`sidebar::tree::tests::folder_icons_switch_to_open_when_expanded` 文件图标断言 `FileMarkdown`。
- **Q-211 本轮（2026-12-25 全链路收口，所有者实机验收通过“流畅，内存占用比之前低”；安装版 `dist\aimio-md-0.1.0-setup.exe` 8,242,486 B / 2026-12-25 01:18:40）**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（95 target，0 失败；日志 `%TEMP%\aimio-full-test.log`）、`cargo xtask selfcheck --shots`（fmt/clippy/check/test/check-size/check-secrets/10 shots 全 PASS；日志 `%TEMP%\aimio-selfcheck2.log`）、`check-size`、`check-secrets` 通过。新增/更新回归：`roots_view_loads_only_workspace_root_summaries_and_front_thumbs`、`gallery_folder_summaries_load_only_for_visible_cards_and_follow_scroll`、`long_document_thumbnail_keeps_only_first_screen_prefix`、`preview_prefix_len_keeps_first_screen_and_waits_for_fence_close`、`clear_releases_rendered_rows`、`root_summary_reads_only_root_direct_layer`、`entries_from_listing_uses_folder_summary_counts_and_first_doc`（占位→摘要回填）、`entering_dir_loads_roots_then_folder_fronts_only_and_clears_on_leave`（可见摘要懒补后任务就绪）。
- **Q-211 前序（2026-12-24）**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（95 target，0 失败；日志 `%TEMP%\aimio-q211-full-test3.log`）、`cargo xtask selfcheck --shots`（fmt/clippy/check/test/check-size/check-secrets/10 shots 全 PASS；日志 `%TEMP%\aimio-q211-selfcheck.log`）、`check-size`、`check-secrets` 通过。
  - 独立复跑曾见 `layout::gallery_breadcrumb_back_plays_exit_transition` 在并行全量时差分 1254px（阈值 1200px），单跑与 `--no-fail-fast` 复跑通过，已记风险。
  - 新增回归：`document_tests::long_document_loads_async_and_shows_prefix_before_full_parse`、`md_base::tests::windowed_layout_scrolls_incrementally_with_consistent_heights`、`md_base::tests::deferred_local_images_collect_demand_and_apply_background_outcome`、`media::image::cache::tests::deferred_local_decode_waits_for_background_outcome`、`gallery::memory::tests::leaving_document_view_releases_editing_session_and_source_layout`、`gallery::thumb::prefetch::tests` 视口窗口/滚动跟随、`sidebar::gate_tests::collapsed_library_or_hidden_sidebar_does_not_load_tree_dirs`、`dir_cache` 上限、`dir_view` 延迟读、`parse::safe_prefix_len` 边界。
  - 文件体量：`typeset/cache.rs` 拆出 `cache_window.rs`，`workspace/document.rs` 测试拆至 `document_tests.rs`。
- **Q-211 验收后安装版（2026-12-25 01:18:40）**：`cargo build --release -p aimio --locked`（3m52s）→ `ISCC.exe installer\aimio-md.iss`（4.63s）→ `dist\aimio-md-0.1.0-setup.exe` **8,242,486 B**（版本 0.1.0 未升）；上一版 8,170,228 B（2026-12-24 21:48:20）。

## 下一步

1. **等待所有者实机验收 Q-213**（列表/侧栏映射目录缓存、时间/最近访问列、文件属性图标：Markdown `FileMarkdown`；大目录/多层侧栏展开只看当前层）。验收通过后主动重建安装版：`cargo build --release -p aimio --locked` → `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（0.1.0 不升），记录体积/时间到 CHANGELOG 与 CONTEXT。若所有者另外要求「添加工作区时预建整棵树缓存」需先确认（与「不扫描全部子目录」冲突，当前为按层按需建节点）。
2. Q-211 后续可选性能项（方案 §5）：整篇落地首帧按段落分片建立骨架、源码页视口折行、编辑防抖复用渐进解析。
3. 随后 **Q-201 统一浮层宿主**（遮罩/锚定/翻转/外点/Esc/回焦/亮暗/无障碍/几何测试，进出场用 `motion::panel`/`slot`），迁链接/行内图片/callout/代码语言/查找替换；同时把 `menu_system`/`popup_list`/`selection_toolbar`/自绘模态/侧滑接入 `panel`（Q-204 迁移）。高亮/光标 `glide` 与自研菜单面板高亮平滑游走随后。再排 Q-205 动作注册表与 CLI 主命令。
4. `settings-models.md` 仍为草案（含历史 960/两栏过期描述），只取现行 512 单栏对话框决策进入 `component-standards` §5；勿当绑定合同。

## 风险 / 待留意

- Q-211 残余性能：1MB 文档整篇落地首帧 71–73ms（首次全篇估算骨架）、源码页首帧全篇折行约 16ms、编辑防抖仍走全篇重解析；首屏/滚动已流畅，后续按方案 §5 再优化。
- `LayoutCache` 复用签名依赖 `Block::origin_hash` 不变量：直接改 `Block` 字段的测试/代码须同步重算（见 `md_base/tests.rs` 修复样例）。
- 本地/data 图片现为延迟+异步解码：既有图片集成测试须等待 `harness.app.local_images_pending()` 归零后再断言真实图片几何/命中（helper 已加在 `diagrams_images`/`readme_badges`/`w4_content`/`w5_table_lightbox`）。
- Q-204 改了 `nav_fill` 数值（行悬停/选中）；改 `tokens::row_fills` 一处即可全局生效，但需同步 `component-standards.md` §7 与守卫期望。`slot`/`glide` 预设已提供未接线（标 `#[allow(dead_code)]`）。
- 动效守卫白名单 4 个文件仍手写 `Motion::new`/`animate_with`（大纲跟随、侧栏树折叠、正文跳转），迁移到 `ui/motion` 出口后收窄白名单。
- 新建草稿未保存前不落盘/不进最近是现行口径；输入框标准只覆盖文本输入，其它控件焦点环已由 Q-203 统一，但新增自绘控件须守 `manual_focus_rings_are_forbidden`。
- 本机 plinth GPL-3.0-or-later 只读思路禁复制；`bash` 用 Git Bash 路径（`C:\Program Files\Git\bin\bash.exe`）。
- 分层目录缓存口径（节点 v3，2026-12-25）：每目录节点文件只存本层直接子目录名称/时间 + 本层直接文档（不预存子目录摘要；旧 v2 节点版本校验失效自动重读覆盖）；进入/展开只读该目录自己的节点，缺失时 live 只读本层直接项；文件夹卡摘要按可见卡 + 向下预加载一行后台懒补（`load_folder_summary` 读直接子目录数/文档数/首篇文档名，不读内容不进入孙层；未加载摘要的卡先占位不显示“0 项”/空白纸，摘要到达后空目录隐藏）；回退命中 `app.dir_cache`/节点文件零读盘；宫格/列表只读写 `dir_cache`，不写侧栏 `scanned`/不推 `scan_epoch`；侧栏展开经 `ensure_sidebar_dir_loaded` 写入浅层占位并保留已展开子目录子树；侧栏树加载受 `library_expanded` 与 `sidebar_visible` 双门控；`dir_cache` 上限 32 并将节点写盘移后台线程；快速打开首次/手动重扫按需全量扫描，`poll_scan` 落地后清 `dir_cache`/`sidebar_loaded` 与旧节点文件。根视图只读 `read_root_summary`（工作区根直接层），不触发目录节点。子目录首文档按名称序（非标题排序下前纸可能非严格排序第一，`shortcut:` 已标）。
- 转场/缩略图口径：转场播放（`transition.running.is_some()`）期间 `poll_rebuild` 暂停预取、实时页 `ThumbLayer.defer=true` 只画骨架；转场结束才后台解析逐批淡入；后台线程已完成 `import_document`（返回 `RichDoc`），UI 线程 `insert_prefetched_rich` 只建 `LayoutCache`；缩略任务只由当前视口（可见行+下一行）驱动，滚出窗口释放。缩略解析用 `preview_prefix_len`/`read_preview_source` 按行流式读到首页行数即停（不读整篇、64KiB 仅安全阀），只保留首页片段 `RichDoc`。Q-212 冻结缩放：`ThumbStore::begin_frame(now, body)` 检测网格体宽变化进入 resizing，`render` 冻结态用旧基准 + 容器 `.scale(area.w/area_w)`，停止 120ms 后 `reflow_budget=2`/帧逐批重排；文件夹摘要懒加载同样在冻结期暂停发起。
- 全仓测试并行偶发 flake 见 roadmap 风险簿（`thumbnail_image_area_still_clicks_open_the_document`、`list_page_snapshots_stay_list_for_workspace_and_roots`、`gallery_breadcrumb_back_plays_exit_transition`）；check-size 的 briefs（82>30）/tmp 为既有限制提醒（briefs 由所有者自管）。
