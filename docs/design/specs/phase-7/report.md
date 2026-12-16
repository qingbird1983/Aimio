# Phase-7 进度报告：宫格卡片矢量缩略图

- 状态：Phase-7 完成并通过所有者实机验收（2026-12-16）；§2.3 缩略模块重构与修复待所有者实机复验（standards/10）
- 日期：2026-12-16
- 关联：[方案](../../plans/phase-7-gallery-vector-thumbnails.md) ·
  [W0 可行性/审计](00-thumbnail-feasibility.md) ·
  [ADR-0009](../../adr/ADR-0009-gallery-vector-thumbnails.md) · 看板 [roadmap §1](../../roadmap/00-roadmap.md)

## 1. 交付摘要（W0~W3）

| 片 | 交付 | 证据 |
|---|---|---|
| W0 | `Typography::scaled(scale)`（任意浮点、页面框同缩）；`render_document` 视口/余量参数化；`BlockWindow::plan_overscan`；硬编码尺寸审计清单与参数化（md_inline/md_extra/footnote/html/md_image/mermaid/code）；原型样张与帧耗实测；`perf_gallery` 示例基准 | [00-thumbnail-feasibility.md](00-thumbnail-feasibility.md)；`tmp/shots/phase7-w0-*`、`phase7-final-*` |
| W1 | 缩略渲染入口（`gallery/thumbnail.rs`）：解析缓存（路径+mtime，上限 64）、每卡独立 `BlockWindow`（键含面积/排版，自动补 2 帧收敛）、独立 `CodeSession/Math/Mermaid/RemoteImages/Lightbox`；`ReadingStyle.still` 静态只读：链接/选区/任务框不注册命中、公式块/行内公式/Mermaid/SVG 画布 `pointer_events_none`、代码/表格隐藏 hover 控件、GIF 停首帧、远程图仅用缓存未命中给占位不联网、frontmatter 只显示摘要；滚动/未热超出仍按页首一屏窗口化 | 单元测试：`empty_or_missing_documents_are_rejected`、`still_frames_show_cached_only_without_starting_downloads`；代码路径 |
| W2 | 文档卡标题下与文件夹前纸 `file_stem` 标题下原位叠放矢量缩略（圆角/悬停随纸位移；前纸裁到口袋上缘以上可见带）；异常固定样式占位卡（白纸+通用文档图标）；转场快照 `render_grid` 同口径缩略；**旧文本缩略全链路移除**（`PreviewLine/LineKind/read_preview/parse_line/clip/cached_preview/gallery_previews`）；`gallery/grid.rs` 拆出守 600 行 | 单测 `thumbnail_content_is_static_and_clicks_open_the_document`（缩略内 SVG 画布/链接段落点击穿透打开文档）；`shot` 亮/暗/多卡/占位/大字号 |
| W3 | 验收、文档同步（gallery-cards/pages/architecture/CHANGELOG/CONTEXT）、门禁 | 本报告 §2~§3 |

## 2. 验收结果（AI 自检口径）

| 项 | 结果 | 证据/备注 |
|---|---|---|
| A1 同渲染 | passed | `tmp/shots/phase7-final-light.png` / `-dark.png`：标题层级、代码高亮、表格列宽、引用/列表缩进与正文同源；公式/图片走同缩放 z |
| A2 等比例 | passed | `phase7-w2-large.png`（`+reading-large` 字号 22）；字号/行距/列宽/主题均经 `reading_style` + `column_width` 当帧传入，窗口键随排版变化失效；全宽档缩略按标准 820 |
| A3 无位图 | passed | 全仓无缩略位图/抓帧/缩略图片缓存代码；`ThumbStore` 仅存解析文档与会话缓存（Phase-7.1 起统一在 `gallery/thumb/`）；缓存目录不写缩略图 |
| A4 卡片 | passed | `shot` 文档卡/文件夹前纸/多卡/亮暗；点击缩略区打开文档（`phase7-w0-click.png`）；悬停上浮由既有缺口几何驱动（元素层随 flap 计算） |
| A5 静态 | passed | harness 测试在缩略内 SVG 画布与链接段落点击仍打开文档（指针穿透、无浏览器外链）；代码复制/表格复制隐藏，任务框/公式/Mermaid 画布被动化，GIF 首帧，`colors.still` 单测覆盖远程离线 |
| A6 异常 | passed | `phase7-w2-placeholder.png`：空文件与不可读文件显示固定占位卡；`empty_or_missing_documents_are_rejected`；全仓检索旧文本缩略符号无残留 |
| A7 远程 | passed | `still_frames_show_cached_only_without_starting_downloads`：未缓存远程 URL 直接 Failed 占位、缓存目录零写入；`phase7-w2-placeholder.png` 无远程请求 |
| A8 性能 | passed | `perf_gallery` 1400×900、13 文档卡+文件夹卡：亮 p50 2.6 / p95 2.9 / max 3.3 ms；暗 p50 2.6 / p95 2.9 / max 3.0 ms（<16.7ms） |
| A9 长文档 | passed | 缩略视口高=缩略区高、overscan=0.5×视口；只声明页首一屏块；解析结果按 mtime 缓存，64 篇上限 |
| A10 门禁 | passed（AI 侧） | `cargo test --workspace --locked --no-fail-fast` exit 0；`cargo clippy --workspace --all-targets -- -D warnings` 通过；`cargo fmt --all`；`scripts/check-size` 通过（2 提醒：briefs 超软上限 / tmp 文件数）；`scripts/check-secrets` 通过 |
| A10 所有者目测 | passed | 2026-12-16 所有者实机复验通过：多卡缩略观感、目录导航卡顿与闪动、长文档、亮暗与 HTML 图片比例（含 cpui README） |

## 2.1 实机反馈修正（2026-12-16，已验收）

1. **卡顿根因**：缩略容器 `overflow_hidden` 内块包装 `children_with_response` 的响应矩形恒为 0
   （P-024），`BlockWindow.measure` 把每块记为 1px，导致窗口计划逐帧扩大并最终把整篇长文档
   逐块渲染（12 篇 205KB 文档从 3.1ms 退化到 112ms/帧，且冷帧逐帧上涨）。修正为
   `preview/md_thumb.rs::render_thumbnail` 不再回填高度表，仅按缩放正文宽度的字符估算截断到约 1.35 屏；
   解析只读前 64KiB（UTF-8 边界安全截断），`ThumbState` 文档缓存 LRU 128。
2. **重复标题**：缩略跳过文首一级标题（允许前置 YAML/定义块），正文从第二个顶层块起显示，
   与卡片文件名标题不再重叠；`open` 样张 `tmp/shots/phase7-fix-light.png` / `-many.png`。
3. **转场/导航**：快照渲染复用实时 `ThumbState`（thread_local 借用、渲染完归还），且只渲染
   视口内的行，避免每次导航在离屏帧里重新解析/渲染全部卡片。`phase7-fix-folder-nav.png` /
   `-folder-transition.png`、`thumbnail_content_is_static_and_clicks_open_the_document` 回归通过。
4. **复测**：`perf_gallery` release 1400×900：w0-bench p50 2.5 / p95 2.5 / max 2.6ms；w0-big
   （12×205KB）p50 3.1 / p95 3.2 / max 3.4ms，cold 首 10 帧 3.1~3.4ms（修正前 112ms/帧）。
5. **关于持久化缓存**：不采用位图缓存（所有者否决图片快照）；解析前缀/会话在进程内按
   路径+mtime 缓存，跨工作区切换复用。冷启动首帧已降到 3~4ms，无需再引入结构化布局文件的
   磁盘缓存（若将来需要跨重启零解析，可再做非位图矢量显示列表持久化，另行立项）。

## 2.2 实机二次反馈修正（2026-12-16，已验收）

所有者反馈「还是有点卡顿；从文件夹点进文件夹还是要卡；每轮进入卡片内容闪一下」后定位并修正：

1. **重复离屏捕获**：`poll` 消费 `intent` 后，渲染 pass / 按住帧再次 `press` 同一意图会清掉
   `armed`，导致每次导航/按压反复冷/热捕获旧画面（实测 5 次，每次 18ms）。`State` 增加
   `armed_identity`（方向+视图键+目标）供 `press` 识别同一意图；`start/poll/cancel` 同步清理。
   实测导航只捕获一次旧画面。
2. **导航转场改实时新页**：宫格目录进入/返回统一 `Target::Live`（旧画面淡出覆盖实时新宫格页），
   不再捕获第二张新画面位图；消除新快照与实时页（悬停/字体/状态）差异造成的「卡片闪一下」，
   并去掉第二次离屏捕获。
3. **离屏 target 复用 + 字体一致**：`snapshot.rs` 在线程内复用 `Offscreen`（保留字形图集），
   改用 `Offscreen::with_fonts(document_fonts())` 与窗口字体一致。实测（`perf_gallery`
   release 1400×900）：旧流程进入目录点击帧 ~123~131ms（5 次捕获）→ 现 w0-bench（13 卡含长文档）
   点击两帧合计首次 ~47ms、热后 ~14ms（转场动画帧 ~8ms）；小目录 w0-nest 热后点击两帧 ~14ms。
4. 测试更新：`gallery_enter_transition_keeps_incoming_grid_live` 锁「转场中 `b` 实时在树上、
   旧目录 `a` 已移除」；`gallery_transition_survives_a_held_press` 同步新语义；旧位图可见性仍由
   `gallery_transition_bitmap_shows_the_old_page` 像素测试守门；`transition` 单测
   `armed_identity_survives_repeated_same_press` 锁不重复捕获。
5. 复验基准：`cargo run --release -p aimio-app --example perf_gallery -- <dir> --enter <folder>`
   （输出逐帧耗时）；其余稳态与长文档基准见 §2.1。
6. **缩略内 HTML 图片比例**：`html::render_image` 的 `Pct` 宽度已按缩略可用列宽求值，原实现
   在 `md_image::draw_content` 又乘一次字号缩放 z，导致 `<img width="49%">` 等图在缩略里
   双重缩小（cpui README 前置大图过小）。现 `Px` 在 HTML 层按 z 缩一次、`Pct` 不再乘 z；
   单测 `html_image_width_scales_px_once_but_percent_not_twice`，样张 `tmp/shots/phase7-cpui-gallery.png`。

## 2.3 缩略图运行时模块重构与修复（2026-12-16，待所有者复验）

所有者指出缩略改动影响了正文渲染链路、带图片文档缩略正文整段不显示、点击打开图片文档卡顿/点图片区域
没反应、列表圆点/序号比例过大，并要求缩略状态/缩放单独成模块、缓存跨页面常驻。实施见
[Phase-7.1 方案](../../plans/phase-7.1-thumb-runtime.md)：

1. **独立缩略模块** `gallery/thumb/{mod,scale,state,render}.rs`（替代 `gallery/thumbnail.rs`、
   删除 `preview/md_thumb.rs`）：缩放机制（`ThumbParams::at -> ThumbScale`）、状态管理（`ThumbStore`）、
   首屏渲染（只调用正文 `render_block_inner` 与缩放 `ReadingStyle`）与正文排版区分离。
2. **缓存常驻**：`App.gallery_thumbs` 改为 `Rc<RefCell<ThumbStore>>`；宫格与转场离屏快照共享同一
   状态（不 `mem::take`、不借用后丢失）；解析缓存 LRU 256、独立会话常驻；`folder_docs` 不再按
   目录栈裁剪。切换目录/页面/打开文档不清缓存，仅 mtime 变化或超容量淘汰（无位图缓存）。
3. **列表标记比例**：`Typography.list.marker_size`（默认 13，随 `from_reading`/`scaled` 与 z 同缩）；
   `md_list` 用该 token 并对齐正文行高，缩略里圆点/序号不再大于正文。
4. **缩略图片区点击穿透**：缩略内图片是 cpui decoration，点击会穿透到祖先容器；卡片外容器响应
   与命中画布合并（`CardHit.clicked/pressed`），容器收到右键穿透时以画布为目标开菜单（保持
   画布 id 稳定）。单测 `thumbnail_image_area_still_clicks_open_the_document`；样张
   `tmp/shots/arcmd-click-image-fixed.png`（点击 ArcMD README 缩略图片区已进入文档）。
5. **正文不变**：未新增/改动正文排版算法；`ReadingStyle.still` 仅作为缩略模块传入的通用静态
   展示参数。离屏 `--page preview`（含 `--scale 1.5` DPI 样张 `tmp/shots/arcmd-readme-s15.png`）
   与从宫格点击打开的 ArcMD README 正文均正常显示；若实机仍见正文空白，需按所有者具体布局/
   主题/操作复现再定位。
6. 复验重点：ArcMD README（及大量图片文档）缩略正文显示、图片区域点击打开、打开卡顿、列表比例；
   工具：`shot --page gallery ...`、`cargo run --release -p aimio-app --example perf_gallery -- <dir> --enter README`
   （实测 ArcMD README 进入帧 14.6 13.4 25.7 13.6…转场稳定 ~4.3ms）。

## 3. 交付边界与遗留

- 不做：位图快照、按后缀语言代码固定卡（已记 roadmap §3.1）、图片文件预览、整篇长图。
- 已知取舍：缩略静态下代码块只保留语言 pill（复制/折行按钮隐藏）、frontmatter 只显示摘要行；
  文件夹前纸只显示口袋上缘以上可见条带（与叠放遮挡一致）；极小字号（<4px）靠 cpui 栅格化，若
  某些字体出现发虚按已知限制记录，不回退为位图。
- 后续守则：新增任何渲染固定 px 必须走 `Typography`/`z`；缩略静态交互须同时 `colors.still`
  或 `disabled(true)`+被动画布；转场快照缩略与实时页共用 `ThumbParams`，勿另建口径。
