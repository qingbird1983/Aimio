# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**Phase-7 验收收尾 + 宫格卡片字重统一**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1~7 全部完成并通过所有者实机验收;当前无失败门禁、无待复验项。
- **Phase-7 已完成(2026-12-16 所有者实机验收通过)**:文档卡与文件夹前纸显示正文同管线、同排版、等比例缩小的矢量缩略(页首一屏,跟随字号/行距/列宽/亮暗主题;静态只读;无位图快照/磁盘缩略缓存;跳过文首 H1;异常固定样式占位);移除旧文本缩略;W0~W3 实现 + 两轮实机反馈修正。
  - 方案:`docs/design/plans/phase-7-gallery-vector-thumbnails.md`;报告:`docs/design/specs/phase-7/report.md`(A1~A10 全部 passed);ADR:`ADR-0009`(部分取代 ADR-0002)。
  - 关键实现:`Typography::scaled(s)`;`ReadingStyle.still`;`preview/md_thumb.rs::render_thumbnail`(估算截断 1.35 屏);`gallery/thumbnail.rs`(64KiB 前缀解析 + LRU 128 + 独立会话 + 离线占位);`gallery/card/mod.rs` 叠层;`gallery/snapshot.rs` 线程内复用 `Offscreen::with_fonts(document_fonts())`;转场 `Target::Live`(只旧画面淡出、新页实时渲染)+ `armed_identity` 防重复捕获;HTML 图片 `Pct` 宽度不再叠加 z。
  - 性能:`perf_gallery` release 1400×900:普通 13 卡 p50 2.5 / max 2.6ms;12 篇 205KB 长文档 p50 3.1 / max 3.4ms(修正前 112ms/帧);进入目录点击帧从 ~123~131ms 降至首次 ~47ms(含长文档)/热后 ~14ms。
- 待实机目测(2026-12-16 新修订,已提交):宫格文件夹卡名与前纸文档名去掉加粗,统一为文档卡标题的
  系统 UI 字体/常规 400;样式规格同步 gallery-cards §2.4/§4/§11 与 typography §2(取消卡片内 Bold 例外)。
- 验证:`cargo test --workspace --locked --no-fail-fast` exit 0;`cargo clippy --workspace --all-targets -- -D warnings` 通过;`cargo fmt --all`;`scripts/check-size` 通过(仅既有提醒:briefs >30、tmp 文件数);`scripts/check-secrets` 通过(Git Bash 执行)。

## 上一轮完成了什么(3~5 条)

- Phase-7 W0~W3 实现与两轮实机反馈修正(转场重复离屏捕获/双快照闪动/HTML 图片比例双重缩放),已提交;所有者实机复验「完美通过」。
- 收尾:roadmap §1.1 将 Phase-7 移入「已完成/已验收」并标 ✅;report 状态与 A10 所有者目测改 passed;计划状态、CHANGELOG 验收结论、CONTEXT 同步(提交 a1b4354 等)。
- 宫格卡片字重统一:文件夹卡名(`card/folder.rs`)与前纸文档名(`card/paper.rs`)去掉 `.bold()`,与文档卡标题同为常规 400;样张 `tmp/shots/phase7-card-font-regular.png`,待所有者实机目测。
- 新增 pitfalls P-028/P-029/P-030 记录缩略静态、高度回填与转场捕获教训。
- 本机 `tmp/shots/phase7-*.png` 为 AI 自检样张(不入库);`examples/perf_gallery.rs` 为可复用帧耗基准(含 `--enter` / `--cold`)。

## 下一步(下会话从这里开工)

1. 请所有者目测宫格卡片字重统一(文件夹卡名/前纸文档名与文档卡标题同为 400)后再收尾此项。
2. 交付前外部条件:Q-098、CI 触发策略、安装包/更新、cpui vendor 快照(ADR-0007)。
3. 债务清点:roadmap §3 Backlog(后缀语言代码固定卡已登记「后期做」;Phase-2/6 既有 backlog 仍在);`briefs/` 100 超软上限(由所有者自管)、`tmp/` 文件数属本地目录,是否清理由所有者决定。
4. 当前无待办 Phase;新工作从 roadmap §3 backlog 或所有者指令领任务。

## 未决问题

- 缩略不做跨重启磁盘布局持久化(当前冷启动首帧 ~3~4ms 已够;若将来需要跨重启零解析,做非位图矢量显示列表持久化,另行立项)。
- 既有框架限制续:cpui `ui.image` 转场首帧不渲染、目录面板停靠需窗宽 ≥1660、`Switch` 硬切;阅读固定像素不随系统文本缩放;滚轮滑行手感(cpui glide 125ms)。
- 门禁提醒(`check-size` 非阻断):`briefs/` 文件数超软上限、`tmp/` 文件数超 20,均属本地目录。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **缩略/转场**:[P-028](pitfalls/P-028-cpui容器disabled不拦选区与画布命中且文字渲染需参数化.md)(disabled 不拦选区与画布命中;still 参数化);[P-029](pitfalls/P-029-宫格缩略不要用BlockWindow在overflow_hidden内回填高度.md)(不要用 `BlockWindow` 在 `overflow_hidden` 内回填高度);[P-030](pitfalls/P-030-宫格转场旧画面捕获别在press时被重复作废.md)(转场 `armed_identity` 与目录导航 Live)。
- 缩略新增渲染固定 px 必须走 `Typography`/`z`;缩略 canvas 必须 `pointer_events_none()`;富文本 `.selectable()` 在 `still` 时短路;缩略 HTML `Pct` 宽度基于当前可用列宽、不可再乘 z。
- **宫格**:`gallery/grid.rs` 含 `grid_geometry`/`render_grid`;`gallery/mod.rs` 真实页调用 `thumbnail::ThumbLayer`;`ThumbState` 在 `App.gallery_thumbs`(每帧 take/还原);快照 `gallery/snapshot.rs` 线程内复用同一 `Offscreen` target。
- **卡片文字**:文档卡标题/文件夹卡名/前纸标题统一系统 UI 字体常规 400(gallery-cards §2.4/§4/§11;typography 的 Bold 例外已取消)。
- **缩略调试**:`shot --page gallery --path <dir> --workspace <dir>`(可加 `+reading-large` / `--theme dark`);`cargo run --release -p aimio-app --example perf_gallery -- <dir> [--cold] [--enter <folder>] [--dark]`。
- **阅读区排版基准**:ArcMD 纸面;`visual-baseline.md` 已改写;语法高亮 token/Mermaid 配色/`==高亮==` 底色/自绘表格智能列宽保留;新增块消费 `Typography`。
- **阅读偏好接线**:消费 `&ReadingStyle`;`reading_style_key` 清 `block_window`/`translation_window`;滑杆写盘 `settings/reading.rs::poll_save` 防抖;`Typography::from_reading` 的 `z=字号/16` 只缩内容,页面框固定;缩略用 `Typography::scaled(s)` 缩放内容+页面框。
- **cpui 陷阱**:disabled 不禁 selectable/canvas 命中(P-028);`children_with_response` + `.overflow_hidden()` 响应矩形高度归零(P-024);`overflow_hidden` 需显式 `.w/.h`(P-027);pill 保留 Button 语义;`rich_text` 对齐需 `.w_fill()`(P-019)。
- **交互接线**:链接/任务经 `LinkClick` + `OutlineMap.link_action` → `panes`/`translate_view` → `App::handle_link_click`;译文视图忽略 Task;`pending_anchor` 在 `poll_parse` 兑现。
- **配置 v7**:`FORMAT_VERSION = 7`;`reading_font_size`/`reading_line_height`/`BodyWidth::Narrow`。
- **改文案只改 `.ftl`**:改完跑 `cargo test -p aimio-i18n`(Phase-7 新增 `preview-image-offline`)。
- **色板字段**:`DocumentColors` 为 ArcMD 名称(`code_*`/`table_line`/`table_header`/`link` 等)。
- **提交授权**:自测合格后主动 commit;推送/分支/PR/发布/标签须所有者明确要求。
- **体量**:源文件 600 行上限;设计稿 ≤500 行/篇;账本 ≤300 行/篇;合同 ≤300 行;`docs/architecture/02-app-modules.md` 已贴近 300 行,增行需同步精简。
- **分层红线**:cpui 只在 `aimio-app`;网络只在 `aimio-translate`/`aimio-update`;HTTP 全仓唯一 ureq;禁 tokio。**原文边界**:原文仅由「保存」写回(任务勾选=编辑标脏)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`(Git Bash 执行)。
