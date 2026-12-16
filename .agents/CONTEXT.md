# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**缩略图运行时模块重构与缩放/缓存/点击修复**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1~7 全部完成并通过所有者实机验收;当前无失败门禁。
- **Q-142 进行中（待所有者实机复验）**：缩略图专用缩放/状态/缓存/首屏/静态策略独立成模块
  `gallery/thumb/{mod,scale,state,render}.rs`，替代 `gallery/thumbnail.rs` 并删除 `preview/md_thumb.rs`；
  只调用正文 `md_view::render_block_inner` 等渲染能力，正文渲染排版链路不再承载缩略状态。
  - 设计：`docs/design/plans/phase-7.1-thumb-runtime.md`；报告：`specs/phase-7/report.md` §2.3。
  - 缩放唯一入口 `ThumbParams::at(area) -> ThumbScale`（ratio = area.w / page_width；Typography::scaled(ratio)
    + ReadingStyle.still；margin/top/content_w/view_h）。
  - 状态管理 `ThumbStore`（`Rc<RefCell<ThumbStore>>` 挂 `App.gallery_thumbs`）：解析文档缓存 LRU 256
    （路径+mtime）、独立 CodeSession/Math/Mermaid/RemoteImages/Lightbox；转场离屏快照克隆同一 Rc
    （thread_local 仅持克隆，不 take）→ 缓存跨目录/页面/打开文档常驻；`folder_docs` 不再按目录栈裁剪。
  - 修复：列表圆点/序号用新 token `Typography.list.marker_size`（默认 13，随字号/scaled 缩放）；
    卡片外容器响应与命中画布合并（`CardHit.clicked/pressed`，画布 id 保持稳定用于菜单/转场），
    修复缩略内 cpui 图片 decoration 点击穿透到容器导致「点击图片没反应」。
- 待实机复验（重点）：打开 `F:\Warehouse\Github\ArcMD\README.md` 带大量图片文档的缩略/正文显示、
  从宫格点该卡（含图片区）是否顺畅打开、列表圆点/序号比例；离屏 preview（含 `--scale 1.5`）与
  从宫格点击均正常，若正文仍空白请所有者提供具体布局/主题以便再定位。
- 已知未复现：所有者报告「带图片文档正文整段不显示」未在离屏 replay（preview/分栏/scale 1/1.5、
  亮色、点击进入）复现；结构上缩略模块改动不触碰正文排版算法。

## 上一轮完成了什么(3~5 条)

- 新建 `gallery/thumb/` 缩略专用模块（scale/state/render/mod），状态常驻 `Rc<RefCell<ThumbStore>>`
  并在实时宫格与转场离屏快照间共享；移除 `gallery/thumbnail.rs`、`preview/md_thumb.rs`。
- 缓存生命周期改为进程级常驻（LRU 256；mtime 失效；不随目录/视图清空），移除 `prune_offscreen_caches`。
- 列表标记比例修复（`Typography.list.marker_size`）；卡片点击合并容器响应修复缩略图片区穿透。
- 测试：`scale_applies_one_ratio_to_all_typography_tokens`、`document_cache_survives_repeated_loads_and_evicts_oldest`、
  `thumbnail_image_area_still_clicks_open_the_document`、`thumbnail_content_is_static_and_clicks_open_the_document`；
  全量 workspace 测试、clippy `-D warnings`、fmt、check-size、check-secrets 全通过。
- 样张：`tmp/shots/arcmd-gallery-tall2.png`（列表标记）、`arcmd-click-image-fixed.png`（点图片打开文档）、
  `arcmd-readme-s15.png`（DPI 1.5 正文正常）；`examples/shot.rs` 新增 `--scale` 便于 DPI 自检。

## 下一步(下会话从这里开工)

1. 请所有者实机复验 Q-142 重点项（ArcMD README 打开/缩略正文/列表比例/点击图片区）；通过后把 roadmap
   Q-142 移入已完成、report A 项与 pages.md 同步。
2. 交付前外部条件:Q-098、CI 触发策略、安装包/更新、cpui vendor 快照(ADR-0007)。
3. 债务清点:roadmap §3 Backlog(后缀语言代码固定卡已登记「后期做」;Phase-2/6 既有 backlog 仍在);
   `briefs/` 100 超软上限(由所有者自管)、`tmp/` 文件数属本地目录,是否清理由所有者决定。
4. 当前无待办 Phase;新工作从 roadmap §3 backlog 或所有者指令领任务。

## 未决问题

- 所有者实机「带图片文档正文整段不显示」未复现；下次复验若仍出现，记录窗口布局/主题/是否刚打开或滚动后、
  并确认指正文页还是缩略卡片。
- 缩略不做跨重启磁盘布局持久化/位图缓存(当前冷启动首帧 ~3~4ms 已够；若将来需要做矢量显示列表持久化另立项)。
- 既有框架限制续:cpui `ui.image` 转场首帧不渲染、目录面板停靠需窗宽 ≥1660、`Switch` 硬切;阅读固定像素不随
  系统文本缩放;滚轮滑行手感(cpui glide 125ms);cpui decoration 点击穿透到最近祖先控件的机制见 `card_view` 注释。
- 门禁提醒(`check-size` 非阻断):`briefs/` 文件数超软上限、`tmp/` 文件数超 20,均属本地目录。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **缩略模块**：一切缩略专用逻辑在 `gallery/thumb/`：`scale.rs`（ThumbParams/ThumbScale 缩放唯一入口）、
  `state.rs`（ThumbStore 缓存/会话/占位）、`render.rs`（只调用正文渲染能力做首屏截断）。改缩略比例/缓存/静态呈现
  先改这里；正文 `preview/*` 只提供通用排版/绘制能力（`ReadingStyle.still` 为由缩略传入的通用静态展示模式）。
- **缩略 pitfalls**：[P-028](pitfalls/P-028-cpui容器disabled不拦选区与画布命中且文字渲染需参数化.md)(disabled 不拦
  选区与画布命中;still 参数化);[P-029](pitfalls/P-029-宫格缩略不要用BlockWindow在overflow_hidden内回填高度.md);
  [P-030](pitfalls/P-030-宫格转场旧画面捕获别在press时被重复作废.md)。新增：列表标记走 `Typography.list.marker_size`；
  缩略里图片是 cpui decoration，点击经 `press_through_decorations` 落到祖先控件，卡片点击须合并容器响应。
- **宫格**：`gallery/grid.rs` 含 `grid_geometry`/`render_grid`；`gallery/mod.rs` 真实页借用 `Rc<RefCell<ThumbStore>>`
  （不 take）；快照 `gallery/snapshot.rs` 克隆同一 Rc，不保留跨帧借用。
- **缩略调试**：`shot --page gallery --path <dir> --workspace <dir> [--scale 1.5] [--theme dark]`；
  `cargo run --release -p aimio-app --example perf_gallery -- <dir> [--cold] [--enter <folder>] [--dark]`。
- **卡片文字**：文档卡标题/文件夹卡名/前纸标题统一系统 UI 字体常规 400（gallery-cards §2.4/§4/§11；typography 的 Bold 例外已取消）。
- **阅读区排版基准**：ArcMD 纸面；`visual-baseline.md` 已改写；语法高亮 token/Mermaid 配色/`==高亮==` 底色/自绘表格
  智能列宽保留；新增块消费 `Typography`。
- **阅读偏好接线**：消费 `&ReadingStyle`；`reading_style_key` 清 `block_window`/`translation_window`；滑杆写盘
  `settings/reading.rs::poll_save` 防抖；`Typography::from_reading` 的 `z=字号/16` 只缩内容，页面框固定；缩略用
  `Typography::scaled(ratio)` 缩放内容+页面框。
- **cpui 陷阱**：disabled 不禁 selectable/canvas 命中(P-028)；`children_with_response` + `.overflow_hidden()` 响应矩形
  高度归零(P-024)；`overflow_hidden` 需显式 `.w/.h`(P-027)；pill 保留 Button 语义；`rich_text` 对齐需 `.w_fill()`(P-019)。
- **交互接线**：链接/任务经 `LinkClick` + `OutlineMap.link_action` → `panes`/`translate_view` → `App::handle_link_click`；
  译文视图忽略 Task；`pending_anchor` 在 `poll_parse` 兑现。
- **配置 v7**：`FORMAT_VERSION = 7`；`reading_font_size`/`reading_line_height`/`BodyWidth::Narrow`。
- **改文案只改 `.ftl`**：改完跑 `cargo test -p aimio-i18n`(Phase-7 新增 `preview-image-offline`)。
- **色板字段**：`DocumentColors` 为 ArcMD 名称(`code_*`/`table_line`/`table_header`/`link` 等)。
- **提交授权**：自测合格后主动 commit;推送/分支/PR/发布/标签须所有者明确要求。
- **体量**：源文件 600 行上限;设计稿 ≤500 行/篇;账本 ≤300 行/篇;合同 ≤300 行;`docs/architecture/02-app-modules.md`
  已贴近 300 行，增行需同步精简。
- **分层红线**：cpui 只在 `aimio-app`;网络只在 `aimio-translate`/`aimio-update`;HTTP 全仓唯一 ureq;禁 tokio。
  **原文边界**：原文仅由「保存」写回(任务勾选=编辑标脏)。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`(Git Bash 执行)。
