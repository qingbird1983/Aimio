# 方案：Q-211 长文档打开的交互优先与渐进加载

- 状态：已实现，待所有者实机验收（2026-12-24；门禁全绿，安装版待验收后重建）
- 日期：2026-12-24
- 关联：[规范 12 交互优先与渐进加载](../standards/12-interaction-first.md) ·
  [Phase-21 数据目录与目录缓存](phase-21-cache-layout-and-workspace-tree.md) ·
  [roadmap](../roadmap/00-roadmap.md) · [CHANGELOG](../../../CHANGELOG.md)
- 何时读：改文档打开/解析/排版/编辑会话、图片解码与远程图、侧栏/目录树加载、宫格缩略图预取、
  页面切换内存回收或长文档性能前。

## 1. 背景与目标

所有者口径：文档四类页面（预览 / 双栏 / 源码 / 编辑页）遵循同一原则——
**用户动作帧只做最小工作，先出页面骨架/首屏，后台读盘/解析/排版/图片解码回填；长文档不一次完整加载或排版，
下半内容按视口懒加载；后台内存按页面切换释放，缓存有界；侧栏只看目录数据、宫格缩略图只看视口窗口**。

实测基线（1MB 合成 Markdown，约 13k 块，debug 离屏）：

| 指标 | 改造前 | 改造后 |
|---|---|---|
| 打开文档动作帧 | 同步读盘 + 解析链路，首屏约 1.5s | 0.21ms 出 `Loading` 骨架；骨架帧 1.5ms |
| 首屏可读内容 | 等整篇 parse/import 完成 | 32KB 安全前缀约 29ms 先出首屏 |
| 整篇解析线程 | UI 线程同步等待 | 后台线程 + 代次取消，整篇完成后替换 |
| 稳态阅读帧 | 47ms | 9–10ms |
| 滚动换视口排版 | 37–40ms | 0.74–1.91ms（增量骨架只实排新进视口块） |
| 进入编辑页锁切 | 同步 1223ms | 0.46ms，长文档编辑会话后台导入 |
| 编辑页稳态帧 | — | 9–11ms |
| 整篇落地首帧排版 | — | 71–73ms（残余：全篇估算骨架一次构建，见 §5） |

## 2. 实现落点

| 模块 | 改动 |
|---|---|
| `workspace/document.rs` | `Document::Loading { name }` + 后台读盘 + 译文缓存读取；`switch_to` 动作帧只重置状态出骨架；`Loaded` 不再携带全文（文本由 `source` 持有）；`poll_document_load` 落地后启动渐进解析。 |
| `aimio-markdown/src/parse/mod.rs` | `safe_prefix_len(source, 32KB)`：安全前缀不切 frontmatter/围栏代码/块级公式，优先空行边界。 |
| `translate/mod.rs` | `ParseUpdate::{Prefix, Full}`；后台解析线程先发前缀再发整篇；`parse_token` 代次取消；前缀回填 `source_rich`/脚注索引，整篇替换并重建 units/outline；翻译行仅 `translation_on` 时重建；AST 建完脚注索引即释放不常驻。 |
| `typeset/cache.rs` + `cache_window.rs` | `LayoutCache` 窗口键复用（同文档/风格/UI/视口/媒体代次直接返回 `LaidDoc` 克隆）；`origin_hash` 取代每帧 `semantic_hash`；`SkeletonKey`/`SkeletonRow` 滚动增量排版（只实排新进入视口附近估算块并回写估算高度，重算后续 `tops`）；占位 `Rc<LaidBlock>` 复用；媒体注入失效块/窗口缓存但保留估算表。 |
| `aimio-markdown/src/media/image/cache.rs` | 延迟本地/data 图片模式（`defer_local`）、`decode_local_outcome` 后台解码结果注入；总预算 64MB（`trim_budget` 按代淘汰）。 |
| `md_base/local.rs`（新） | 后台本地/data 图片解码线程（最多 4 并发 `CpuiCodec`），UI 帧首 `poll` 注入结果并触发重排。 |
| `md_base/remote.rs` | 远程磁盘缓存读取/解码、下载+解码全部移入后台线程（`DecodeJob`/`decodes`）；升级失败记 `upgrade_failed` 防重复起线程；`still` 模式允许读缓存但不下载。 |
| `richtext/bridge.rs` + `mod.rs` | 编辑页长文档（≥32KB）后台 `RichEditor::from_source`，就绪前画文档骨架；短文档保持同步即时编辑；`poll_session` 帧首收割。 |
| `aimio-gallery/src/thumb.rs` + `gallery/layout.rs` + `thumb/prefetch.rs` | 缩略任务按当前视口（可见行 + 下一行）产出 `thumb_tasks_in_rows`；滚动时重启/保留任务；滚出窗口释放。 |
| `workspace/sidebar/tree.rs` + `dir_cache.rs` + `aimio-workspace/src/dir_view.rs` | 侧栏树仅在 `library_expanded` 且侧栏可见时加载；目录节点缓存上限 32（保护工作区根/展开目录/导航栈）；动作帧 `load_dir_listing_deferred` 只读不写，持久化在后台线程 `persist_dir_node`。 |
| `gallery/memory.rs` + `reading_base/mod.rs` | 离开文档正文页（宫格/主页/设置）释放 `rich_editor` 会话、源码 `layout`/`highlights`、本地图片缓存与阅读视图几何（保留文档模型与阅读缓存快速返回）；切文档/清文档释放上一文档 `LayoutCache` 块/图片缓存。 |
| `aimio-workspace/src/outline.rs` | `plain_titles` 改 HashMap 索引、空缓存快速返回。 |

## 3. 后台与让位口径

- 帧首顺序：`transition::poll` → `poll_document_load` → `poll_parse` → `richtext::poll_session` → `md_base::local::poll` → 既有轮询。
- 解析线程阶段间检查 `parse_token`，切文档/重解析立即作废旧结果。
- 改宽冻结期（`ThumbStore::is_resizing`）：暂停缩略任务窗口更新、缓存淘汰与后台新预取，
  冻结缩放用的旧基准/旧缓存保持不动；停止约 120ms 解冻后再按最终视口更新任务并补缺失。
  滚动/窗口任务微调只更新任务列表与保留缓存，不取消在途预取线程；仅目录/扫描代次变化才作废。
- 图片解码跨线程只传 `DecodedImage`（`ImageContent` 含 `Rc` GIF 不跨线程），UI 线程只注入结果与失效缓存。
- 远程图并发上限（4）：超额 URL 让位不下发 Pending，等现有线程完成 waker 唤醒下一帧继续启动；只有 Ready/Failed 短路，
  避免无任务 Pending 永久卡住（>4 张远程图必现已修复）。初始下载失败按 0.5s / 1.5s / 4s 退避重试（最多 4 次尝试），
  等待期内保持 Pending 保留上层观察并由 `request_repaint_after` 唤醒重试；`still` 禁下载与变宽升级失败不重试，最终失败转 Failed。
- 本地/data 图片延迟模式首帧不调用解码器，后台结果就绪前保留占位；远程 `still` 语义区分“读缓存解码”与“下载升级”。

## 4. 回归测试

- `workspace::document::tests::long_document_loads_async_and_shows_prefix_before_full_parse`（打开动作帧不等读盘、前缀先于整篇替换）
- `md_base::tests::windowed_layout_scrolls_incrementally_with_consistent_heights`（滚动增量排版与整篇排版块高/top 一致）
- `md_base::tests::deferred_local_images_collect_demand_and_apply_background_outcome`（延迟本地图片需求与后台结果注入）
- `media::image::cache::tests::deferred_local_decode_waits_for_background_outcome`（延迟模式不首帧解码）
- `gallery::memory::tests::leaving_document_view_releases_editing_session_and_source_layout`（离开文档页释放编辑会话与源码排版）
- `gallery::thumb::prefetch::tests` 视口缩略任务/滚动跟随/大目录窗口/拖宽冻结期任务与缓存不动；`aimio-gallery::thumb` 行窗口纯逻辑
- `workspace::sidebar::gate_tests::collapsed_library_or_hidden_sidebar_does_not_load_tree_dirs`、`dir_cache` 上限测试、`dir_view` 延迟读/持久化测试
- `media::image::remote::tests::retry_delay_backs_off_then_stops_at_attempt_limit`、`md_base::remote::tests`（失败退避重试/上限转 Failed、无在途任务 Pending 不短路）
- `parse` 安全前缀边界测试；`w4_content`/`w5_table_lightbox`/`readme_badges`/`diagrams_images` 等待后台本地图片解码后再断言

## 5. 残余与后续

- 整篇落地首帧 71–73ms：`LayoutCache::layout` 首次仍需遍历全篇块建立估算骨架（normalize/哈希/估算占位），
  1MB 极端文档一次性成本。首屏已由前缀先行覆盖；如需进一步压缩，需按段落分片建立骨架（估算先行、真骨架按滚动补齐），
  列为后续性能项。
- 源码页首帧全篇折行（1MB 约 16ms）未窗口化；超大源码文档可后续改为视口折行。
- 编辑防抖 `apply_source` 仍走全篇 `reparse_units()`（无前缀），长文档持续输入时由防抖合并；后续可复用渐进解析代次。
- 全仓并行偶发 flake 见 roadmap 风险簿（`layout::gallery_breadcrumb_back_plays_exit_transition` 曾一次差分 1254px / 阈值 1200px，
  单跑与 `--no-fail-fast` 复跑通过；疑与并行负载下转场快照时机有关）。
- 所有者验收通过后重建安装版（0.1.0 不升）。
