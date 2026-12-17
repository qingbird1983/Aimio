# 方案：Phase-7.1 缩略图运行时模块（缩放/状态/缓存隔离）

- 状态：已实施，待所有者实机复验（2026-12-16）
- 日期：2026-12-16
- 关联：[Phase-7 方案](phase-7-gallery-vector-thumbnails.md) · [Phase-7 报告](../specs/phase-7/report.md) ·
  [gallery-cards](../ui/gallery-cards.md) · [ADR-0009](../adr/ADR-0009-gallery-vector-thumbnails.md)
- 何时读：改缩略图缩放比例、缓存/会话、首屏渲染内容、转场快照缩略、宫格卡片命中之前

## 1. 动机

Phase-7 把缩略专用逻辑与缩放参数散进了正文排版渲染文件，并出现几类回归：

1. 正文里的列表圆点/序号没有自己的排版 token，缩略里仍用界面 13px，比例失调（比正文文字大）；
2. 缩略内图片（HTML `<img>` / Markdown 图片位图）是 cpui decoration：点击穿透到祖先容器而非卡片
   命中层，图片区域点击卡片无效（带大量图片的文档像「点击没反应」）；
3. 缩略状态（解析缓存/独立会话）靠每帧 `mem::take` 出 `App`、快照再借 thread_local 归还，
   任何早退都会丢缓存；`folder_docs` 还被按目录栈裁剪，切目录再回来要重算；
4. 缺少统一的缩放入口：字号/间距/圆角/图片/HTML 百分比宽/列表标记各自计算比例，容易漏项。

## 2. 边界

- **缩略模块**（`gallery/thumb/`）独占：缩放机制、状态与缓存生命周期、首屏裁剪策略、
  静态只读呈现、占位卡、与转场快照共享的状态。
- **正文渲染能力**（`preview/*`）只提供通用排版/绘制函数（`md_view`、`html`、`md_image` 等），
  不持有缩略状态、不做缩略缓存、不感知宫格；缩略模块调用它们时传入自己计算的
  `ReadingStyle`（缩放后的 `Typography` + 只读静态模式）。
- 所有固定 px 的长度类 token 由 `Typography`/`z` 统一缩放；正文默认字号下不变。

## 3. 模块划分（`crates/aimio-app/src/gallery/thumb/`）

| 文件 | 职责 |
|---|---|
| `mod.rs` | 模块边界与公开类型（`ThumbLayer`、`ThumbParams`、`ThumbStore`、`render_placeholder`） |
| `scale.rs` | **缩放机制唯一入口**：`ThumbParams::at(area) -> ThumbScale`（`ratio = area.w / page_width`、`Typography::scaled(ratio)`、静态 `ReadingStyle`、页边距/内容宽/视口高） |
| `state.rs` | **状态管理**：`ThumbStore`（解析文档缓存 LRU 256、路径+mtime 失效、独立 `CodeSession/String Math/Mermaid/RemoteImages/Lightbox`）；`Rc<RefCell<ThumbStore>>` 常驻 `App.gallery_thumbs` |
| `render.rs` | **首屏渲染调用**：按缩略排版估算首屏块、跳过文首 H1、调用正文 `render_block_inner`；只依赖传进来的缩放样式 |

删除 `gallery/thumbnail.rs` 与 `preview/md_thumb.rs`（后者不再属于正文排版区）。

## 4. 状态与缓存生命周期

- `App.gallery_thumbs: Rc<RefCell<ThumbStore>>`，进程生命周期常驻；宫格渲染与转场离屏快照
  克隆同一 `Rc`（快照 thread_local 只持克隆，渲染完清空引用，不移动/替换 App 内状态）。
- 缓存不随目录切换、视图切换、打开文档、转场清理；只在文件 mtime 变化、LRU 超过
  `MAX_DOCS = 256` 时淘汰；`folder_docs` 不再按目录栈 `retain`（随扫描代次自然失效）。
- 2026-12-17 起生命周期按 [Q-145 方案](q-145-gallery-thumb-prefetch.md) 调整：按需后台预取 +
  TTL/字节上限主动释放（取代「进程常驻不清理」）。
- 不做位图/抓帧缩略缓存（用户已否决）；解析树/会话为有界内存缓存。

## 5. 修复口径

- 列表圆点/序号：`Typography.list.marker_size`（默认 13；随 `from_reading`/`scaled` 同乘 z），
  `md_list` 用该 token + 正文行高对齐。缩略里与技术文字同比。
- 卡片命中：卡片外容器 `children_with_response` 与命中画布合并点击/按下（`CardHit.clicked/pressed`），
  画布 id 保持稳定用于菜单/转场；容器收到右键穿透时以画布为目标打开上下文菜单。
- 正文链路：不新增正文排版逻辑；`ReadingStyle.still` 作为通用只读静态模式参数由缩略模块构造。

## 6. 验收

- 单测：`scale_applies_one_ratio_to_all_typography_tokens`、`document_cache_survives_repeated_loads_and_evicts_oldest`、
  `thumbnail_image_area_still_clicks_open_the_document`、`thumbnail_content_is_static_and_clicks_open_the_document`。
- 样张：`tmp/shots/arcmd-gallery-tall2.png`（列表标记比例）、`tmp/shots/arcmd-click-image-fixed.png`（图片区点击打开）。
- 全量测试、clippy、fmt、`check-size`、`check-secrets` 通过；待所有者实机复验 ArcMD README 的正文显示、
  带图文档打开与列表比例。
