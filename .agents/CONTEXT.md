# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**Phase-7 宫格卡片矢量缩略图 W0~W3 实现**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1~6 已完成；Zero/现状无失败门禁。
- **Phase-7（新增，进行中待验收）**：宫格文档卡与文件夹前纸显示正文同管线、同排版、等比例缩小的
  矢量缩略；无位图快照；移除旧文本缩略；异常卡固定样式占位；W0~W3 实现完成。
  - 方案：`docs/design/plans/phase-7-gallery-vector-thumbnails.md`；ADR：`ADR-0009`（部分取代 ADR-0002）。
  - 实现要点：`Typography::scaled(s)`；`ReadingStyle.still`；`preview/md_thumb.rs::render_thumbnail`（不依赖
    响应矩形的首屏估算截断，跳过文首 H1，见 P-029）；`gallery/thumbnail.rs`（64KiB 前缀解析 +
    LRU 128 + 独立会话 + 离线占位）；`gallery/card/mod.rs` 叠层与占位；`gallery/grid.rs`（从
    mod.rs 拆出守 600 行，转场快照只画视口内行）；转场快照 `snapshot.rs` 复用实时 `ThumbState`；
    删除 `PreviewLine/read_preview/clip` 等旧文本缩略链路。
  - 静态只读：链接/选区/任务框/公式/Mermaid/SVG 不注册命中（`.selectable` 短路 + canvas
    `pointer_events_none`）；代码/表格 hover 控件隐藏；GIF 首帧；远程图仅缓存不联网；frontmatter
    只显示摘要行。
  - 实机二次修正：转场 `armed_identity` 防重复捕获；宫格目录导航改 `Target::Live`（只旧画面淡出、
    新页实时渲染，消除闪一下）；`snapshot.rs` 线程内复用 `Offscreen::with_fonts(document_fonts())`；
    HTML 缩略图片 `Pct` 宽度不再叠加 z（cpui README 大图过小）；见 P-030。
  - 验收：`specs/phase-7/00-thumbnail-feasibility.md`（W0 审计/样张/帧耗）、`report.md`（A1~A9
    AI 自检 passed；A10 门禁 passed；**实机二次修正已提交，待所有者复验**）。
  - 实测（修正后）：`perf_gallery` release 1400×900：普通 13 卡 p50 2.5 / max 2.6ms；
    12 篇 205KB 长文档 p50 3.1 / max 3.4ms、cold 3.1~3.4ms（修正前 112ms/帧）。未做位图磁盘缓存
    （所有者否决图片快照；前缀解析+内存 LRU 已足够，跨重启需要时另评估矢量显示列表持久化）。
- 验证：`cargo test --workspace --locked --no-fail-fast` exit 0；`cargo clippy --workspace --all-targets
  -- -D warnings` 通过；`cargo fmt --all`；`scripts/check-size` 通过（仅既有提醒：briefs >30、
  tmp 文件数）；`scripts/check-secrets` 通过（Git Bash 执行）。

## 上一轮完成了什么(3~5 条)

- 完成 Phase-7 W0 审计与参数化：md_inline/md_extra/footnote/html/md_image/mermaid/code 的固定
  间距/圆角/内边距/阴影按 `z` 缩放；图片自然尺寸/HTML px 宽/SVG 也随 z 同缩。
- 实现 `gallery/thumbnail.rs` 同管线矢量微缩（`render_thumbnail` 估算截断 1.35 屏、64KiB 前缀
  解析、LRU 128、独立会话、固定样式占位卡、跳过文首 H1）并接入文档卡/文件夹前纸/转场快照。
- 新增测试：`Typography::scaled`、缩略静态点击穿透（SVG 画布+链接段）、空/缺失文档、远程离线
  不下载不写缓存；移除旧文本缩略与 `gallery_previews` 缓存。
- 文档：新增 Phase-7 方案/W0 审计/报告/ADR-0009，更新 gallery-cards/pages/architecture/roadmap/
  CHANGELOG/ADR-0002/README 索引；`gallery/grid.rs` 拆出使 mod.rs ≤600；压缩架构文档至 ≤300。
- 本机 `tmp/shots/phase7-*.png` 为 AI 自检样张（不入库）；`examples/perf_gallery.rs` 为可复用
  宫格帧耗基准。

## 下一步(下会话从这里开工)

1. **请所有者复验 Phase-7 修正**（重点）：多卡/长文档/切工作区是否还卡、文首 H1 不再重复、
   悬停/转场、亮暗、极端字号页宽、占位卡、点击穿透；通过后在 roadmap §1.1 标 Phase-7 ✅ 并写
   CHANGELOG 验收结论。
2. 收尾遗留：Phase-7 报告 A10 所有者目测、`.agents/CONTEXT.md` 更新；若目测发现观感问题（极小
   字号/图片比例/文件夹前纸裁切）按报告 §3 取舍修。
3. 债务清点：roadmap §3 Backlog（语言代码固定卡已登记；`briefs/` 100 超软上限、`tmp/` 161 文件
   待所有者决定清理）；Phase-2/6 既有 backlog 仍在。

## 未决问题

- 缩略极小字号（标准列宽 820 → ~208px 宽，正文 ≈3.84px）在个别中文字体/缩放下可能发虚（W0
  样张可辨，待所有者实机确认）。
- 缩略静态下代码块仅语言 pill（复制/折行按钮隐藏）、frontmatter 仅摘要行；如需更贴近正文可
  再议。
- 文件夹前纸缩略只显示口袋上缘 `0.49h+lean` 以上可见条带（与遮挡一致）；文档 H1 与卡片文件名
  标题同时出现属现行「原位替换缩略区」口径。
- 交付前外部条件仍同前：Q-098、CI 触发策略、安装包/更新、cpui vendor 快照（ADR-0007）。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录面板停靠需窗宽 ≥1660、`Switch` 硬切；
  阅读固定像素不随系统文本缩放；滚轮滑行手感（cpui glide 125ms）。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-7 新增**：缩略静态详见 [P-028](pitfalls/P-028-cpui容器disabled不拦选区与画布命中且文字渲染需参数化.md)；
  缩略不要用 `BlockWindow` 在 `overflow_hidden` 内回填高度（[P-029](pitfalls/P-029-宫格缩略不要用BlockWindow在overflow_hidden内回填高度.md)）；
  转场 `armed_identity` 与目录导航 Live 见 [P-030](pitfalls/P-030-宫格转场旧画面捕获别在press时被重复作废.md)；
  新增渲染固定 px 必须走 `Typography`/`z`；缩略中 canvas 必须 `pointer_events_none()`（still 模式），
  富文本 `.selectable()` 必须 `!colors.still` 短路；转场快照缩略复用 `ThumbParams` 同口径。
- **宫格**：`gallery/grid.rs` 含 `grid_geometry`/`render_grid`；`gallery/mod.rs` 真实页调用
  `thumbnail::ThumbLayer`；`ThumbState` 在 `App.gallery_thumbs`（每帧 take/还原）；`card_view`
  第 7 参数 `Option<&mut ThumbLayer>`，ghost/text 无缩略。
- **缩略调试**：`--page gallery --path <dir> --workspace <dir>` 的 `shot`（加 `+reading-large` /
  `--theme dark` 变体）；`cargo run --release -p aimio-app --example perf_gallery -- <dir> [--dark]`。
- **阅读区排版基准**：ArcMD 纸面；`visual-baseline.md` 已改写；语法高亮 token/Mermaid 配色/
  `==高亮==` 底色/自绘表格智能列宽保留；新增块消费 `Typography`。
- **阅读偏好接线**：消费 `&ReadingStyle`；`reading_style_key` 清 `block_window`/`translation_window`；
  滑杆写盘 `settings/reading.rs::poll_save` 防抖；`Typography::from_reading` 的 `z=字号/16` 只缩内容，
  页面框固定；缩略用 `Typography::scaled(s)` 缩放内容+页面框。
- **cpui 陷阱**：disabled 不禁 selectable/canvas 命中（P-028）；`children_with_response` +
  `.overflow_hidden()` 响应矩形高度归零（P-024）；`overflow_hidden` 需显式 `.w/.h`（P-027）；
  pill 保留 Button 语义；`rich_text` 对齐需 `.w_fill()`（P-019）。
- **交互接线**：链接/任务经 `LinkClick` + `OutlineMap.link_action` → `panes`/`translate_view` →
  `App::handle_link_click`；译文视图忽略 Task；`pending_anchor` 在 `poll_parse` 兑现。
- **配置 v7**：`FORMAT_VERSION = 7`；`reading_font_size`/`reading_line_height`/`BodyWidth::Narrow`。
- **改文案只改 `.ftl`**：改完跑 `cargo test -p aimio-i18n`（Phase-7 新增 `preview-image-offline`）。
- **色板字段**：`DocumentColors` 为 ArcMD 名称（`code_*`/`table_line`/`table_header`/`link` 等）。
- **提交授权**：自测合格后主动 commit；推送/分支/PR/发布/标签须所有者明确要求。
- **体量**：源文件 600 行上限；设计稿 ≤500 行/篇；账本 ≤300 行/篇；合同 ≤300 行；
  `docs/architecture/02-app-modules.md` 已贴近 300 行，增行需同步精简。
- **分层红线**：cpui 只在 `aimio-app`；网络只在 `aimio-translate`/`aimio-update`；HTTP 全仓唯一 ureq；
  禁 tokio。**原文边界**：原文仅由「保存」写回（任务勾选=编辑标脏）。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`（Git Bash 执行）。
