# 方案：Q-213 列表/侧栏缓存映射与文件属性图标

- 状态：已验收（2026-12-25 所有者实机验收通过，含侧栏文件树与列表视图；安装版已重建，0.1.0 未升）
- 日期：2026-12-25
- 关联：[Q-211 全链路加载](q-211-long-document-progressive-load.md) ·
  [规范 12 交互优先与渐进加载](../standards/12-interaction-first.md) ·
  [Phase-21 分层目录缓存](phase-21-cache-layout-and-workspace-tree.md) ·
  [roadmap](../roadmap/00-roadmap.md) · [CHANGELOG](../../../CHANGELOG.md)
- 何时读：改列表视图/侧栏文件树的加载与数据来源、目录节点缓存时机、列表/树文件图标前。

## 1. 所有者反馈（2026-12-25）

> 宫格页切换成列表，实际加载逻辑更简单：就是读缓存数据目录的文件树数据，把它映射出来，
> 加载到哪一层就读到哪一层，根本不触及文档内容数据。再读下文件的创建时间、修改时间填上去；
> 最近打开是软件本身根据访问来当时计算的填上的。最后根据不同的文件属性挂对应的图标。
> 根本不需要扫描全部子目录的，也不触及文档数据，更不需要缩略图数据了。侧栏文件树也是同道理，
> 展开到哪一层映射到哪一层，根据属性挂不同的图标。映射的数据实际就是添加文件夹时创建的缓存
> 目录数据；平时工作区不发生文件改变，数据都不需要重建。

## 2. 现状核对（2026-12-25）

已符合、本轮保持：

- **缓存数据**：每目录节点 `data/workspaces/<ws-hash>/<dir-hash>.json`（v3）只存本层直接子目录与
  直接支持格式文档（名称 + `modified`/`created`，不存摘要/内容/缩略图）。`aimio-config` 的
  `remember_document`（打开文档时）、`gallery::set_accessed_at`（进目录时）记录访问时间；
  列表/根的「最近访问」从 `config.recent` + `folder_accessed` 计算，非磁盘时间。
- **按层读取**：`ensure_dir_loaded(dir)` 只读该目录自己的节点（缺失时 live 只读本层直接项并后台
  写该层节点）；`ensure_sidebar_dir_loaded` 展开才把该层映射进侧栏占位树，不读子目录节点；
  `deep_tree_reads_only_entered_layer` 等已锁定。宫格/列表切换不触发侧栏树。
- **缓存创建时机**：`add_workspace` 只在添加时加载工作区根层节点（不预建整棵树；子层首次进入/
  展开时才读该层并写节点）；应用内文件动作增量刷新受影响目录节点；工作区无变化不重建；只有
  手动「重新扫描」或 Quick Open 首次索引才做全量扫描并清节点重读（与列表/侧栏显示无关）。
  本轮不改为「添加时整树预建」，保持按需建层以符合「不扫描全部子目录」。
- **不触文档内容/缩略图**：`rebuild::rows_for` → `ensure_dir_loaded` 只碰目录节点；列表视图下
  `active_gallery_dir` 返回 `None`，`ThumbStore` 清空并在途预取取消；`folder_summary::poll` 只在
  宫格（Grid）运行，列表不补文件夹摘要。

本轮需改（差距）：

1. **列表映射仍绕经宫格条目语义**：`rows_for` 走 `entries_for` → `entries_from_listing` → `list_rows`，
   会构造宫格前纸/层数/摘要占位，且空目录在摘要未加载时显示、摘要加载后隐藏（列表与树/缓存不一致）。
   改为 `aimio-gallery::list_rows_from_listing` 直接由当前目录 `DirListing` 映射 `ListRow` 并复用同一
   排序规则（标题/修改/创建/最近、文件夹优先、空时间末尾）；文件按选中内容格式过滤；目录直接显示
   （含空目录，与侧栏文件树/目录缓存一致）；不构造前纸/摘要/宫格字段。
2. **图标未按文件属性区分**：列表与侧栏文件图标统一 `FileText`（目录已有 Folder/FolderOpen）。
   新增后端纯分类 `aimio-workspace::file_kind(name) -> FileKind`（Markdown / Image / Code / Config /
   Data / Text / Archive / Audio / Video / Font / Other），App `ui::icons::file_icon(name)` 映射到
   cpui 现成文件图标（Markdown → `FileMarkdown`，图片 → `FileImage`，代码 → `FileCode`/`FileShell`，
   JSON → `FileJson`，配置 → `FileConfig`，文本 → `FileText`，归档 → `FileArchive`，音视频/字体/
   其它对应图标）；目录按展开态 `Folder`/`FolderOpen`。列表行带上 `ListRow.file_kind`（显示名已去掉
   `.md`，不能用显示名推断类型）；侧栏行用原始 `name`。图标尺寸/颜色沿用规范（18px、默认
   `muted_foreground`、悬停选中 `foreground`），不新增自绘图标。
3. **列表/侧栏不扫描全部子目录的回归断言**：切列表后只保留当前目录节点缓存、无文件夹摘要请求、
   无缩略任务/缓存、`sidebar_loaded`/`scanned` 不变；列表直接映射时间列（modified/created）与最近
   访问；侧栏展开只加载该层、不读孙层节点；图标分类单测与列表/侧栏映射测试。

## 3. 实施与验收

- 后端：`aimio-gallery`（`list_rows_from_listing`、排序共享、`ListRow.file_kind`）与
  `aimio-workspace`（`file_kind`/`FileKind`）；App：`rows_for` 直接映射、`ui/icons` 文件图标映射、
  列表行/侧栏行图标接入。
- 已实现：
  - `aimio-workspace::file_kind(name) -> FileKind`（`crates/aimio-workspace/src/file_kind.rs`，扩展名
    不区分大小写分类，含单测）；`aimio-gallery::list_rows_from_listing` 直接由 `DirListing` 映射
    `ListRow`（空目录保留、文件按 formats 过滤、共享排序比较 `compare_fields`/`sort_list_rows`，
    覆盖标题/创建/修改/最近/文件夹优先/空时间末尾），`ListRow.file_kind` 由原始文件名计算。
  - App：`gallery/data.rs::rows_for_listing` + `rebuild::rows_for` 改为直接映射当前目录缓存；
    `ui/icons.rs::file_kind_icon/file_icon` 映射到 `FileMarkdown`/`FileImage`/`FileCode`/`FileShell`/
    `FileConfig`/`FileJson`/`FileData`/`FileText`/`FileArchive`/`FileAudio`/`FileVideo`/`FileFont`/
    `File`/`Folder`；列表行与侧栏文件行接入（侧栏目录保持 Folder/FolderOpen 展开态）。
  - 新增回归：`list_rows_from_listing_maps_cache_without_summaries_and_keeps_empty_dirs`、
    `list_rows_from_listing_matches_gallery_sort_order`、`file_kind_maps_extensions_case_insensitively`、
    `file_icons_map_markdown_and_other_types`、
    `list_view_maps_cached_directory_tree_without_summaries_or_thumbnails`（列表只读当前层、无摘要/缩略/
    侧栏/扫描树，时间与最近访问来自缓存/访问记录，进入 sub 只读该层不读 deep）、
    `sidebar_expanding_folder_reads_only_that_layer`（展开根/sub 各只映射一层，孙层 deep 仍 unloaded
    占位，`dir_cache.len()==2`）；侧栏 `tree_tests` 文件图标断言改为 `FileMarkdown`。
- 门禁（2026-12-25）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked
  --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（95 target，0 失败）、
  `cargo xtask selfcheck --shots`（fmt/clippy/check/test/check-size/check-secrets/10 shots 全 PASS）、
  `check-size`、`check-secrets` 通过。
- 验收：所有者 2026-12-25 实机验收通过（含侧栏文件树与列表视图）；`cargo build --release -p aimio
  --locked`（3m47s）→ `ISCC.exe installer\aimio-md.iss`（4.42s）→ `dist\aimio-md-0.1.0-setup.exe`
  **8,252,902 B**（2026-12-25 02:01:06，版本 0.1.0 未升）。
