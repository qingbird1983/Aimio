# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 架构收口设计（独立后端核心 crate + 分层/分类覆盖，先设计后改）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 进行中**（合同/设计稿/W0~W3 记录/架构收口设计均在 `docs/design/specs/phase-12/` 与 `docs/design/adr/`）：
  - 合同：`docs/design/plans/phase-12-unified-markdown-base.md`；设计稿：`00-unified-markdown-base.md`；**架构修订：ADR-0015 生效**（部分取代 ADR-0014 的「md_base 留在 app / 不新增 crate / cpui 只在 app」表述）。
  - 已完成：W0 审计/探针、W1 内核/影子对比、W2 阅读切换、**W3 翻译/缩略图切换**（见 git 提交 `efd9818`）；本轮徽标回归修复已提交 `f4aa767`、`8234d26`。
  - **2026-12-21 完成架构设计（仅文档，未改代码）**：[ADR-0015](docs/design/adr/ADR-0015-independent-markdown-core.md) · [ADR-0016](docs/design/adr/ADR-0016-ui-only-app-backend-core.md) · [后端分层设计](docs/design/specs/phase-12/01-md-backend-layering.md) · [语法覆盖矩阵](docs/design/specs/phase-12/02-syntax-coverage-matrix.md) · [app 可独立后端清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)；所有者确认「先立设计再改」「允许独立 crate」「按 `aimio-markdown` 总分组，原 `aimio-md` 是基座内的一类」「按类别细分（图片等）缺口在对应分组补、UI 出口不分散」，并升级为 **ADR-0016 硬原则：app 里不保留任何与 UI 无关的纯逻辑，全部归后端分组并暴露入口，层级分明、谁调用谁可循**。
  - 设计要点：总后端 crate `aimio-markdown`（内部类 `parse` 原 aimio-md、`document` 原 aimio-richtext、`semantic`/`render`/`media`/`typeset`/`scene`/`query`/`ports`）；单向流水线 `RichDoc → L1 语义归一 SemanticDoc → L2 渲染样式 StyledDoc → L3 排版几何 LaidDoc → L4 出口场景 Scene`；端口注入 `TextEngine/MediaProvider/Localizer/PaintBackend`；UI 只消费绘制/命中/无障碍指令与查询；先归一为有限语义节点 + 正交属性轴再走唯一 `InlineFlow`/`BlockFlow`；禁止 app 按语法分支与平行 layout 入口。
  - **app 内其它可独立后端清单（03）**：app 约 8.4 万行，preview 31.5k / richtext 15.4k / md_base 7.6k 的排版渲染纯逻辑整体归 `aimio-markdown`；此外今日零 cpui/零 App 可立即收拢约 2,361 行 = 工作区扫描/树/面包屑/路径 1,171（`workspace/mod.rs` 465、`sidebar/model.rs` 376、`document_trail.rs` 125、`file_ops_fs.rs` 205）+ 源码编辑器核心 1,190（`editor/{model,layout,highlight}.rs`）；另有约 3,000~4,500 行混在 App 文件中的纯逻辑候选（document/links/filter/file_ops/save、editor 命令查找、richtext 显示/会话、媒体解码 SVG/GIF、translate 会话/导出、settings 探测/目录、gallery 数据/预取/状态、single_instance IPC）。**ADR-0016 硬原则：app 零纯逻辑，全部下沉后端并暴露唯一入口**；排序 P0 `aimio-markdown` → P1 `aimio-workspace` → P2 `aimio-editor` → P3 扩展现有 translate/config/update → P4 `aimio-gallery`/`aimio-platform`（可先模块）；目标 7~9 个逻辑 crate，不为每模块造 crate。
  - **新增规范 11（后端优先与新能力归属判定，已定稿）**：`docs/design/standards/11-backend-first.md` 立规——任何新功能/能力先做后端归属判定（能否独立成后端核心逻辑块，写入任务单/设计稿后再实现）；除必须 UI 接管的绘制适配/覆盖层/瞬态界面状态/平台界面适配外，纯逻辑一律归后端分组并暴露唯一公开入口，app 零业务/算法/IO/文档几何/第二份数据；混合文件先拆接缝、例外需明示并经所有者确认；同步 `standards/00` 索引（00~11）、`standards/02 §8`、`standards/08 §2.8/§3`、根 `AGENTS.md` 红线/文档索引/一轮工作、ADR-0016 执行规范链接。
  - 状态：设计为「评审中」；**未动代码、未拆 crate、未改 `md_base`**，等待所有者评审 M0 后按 M1~M4 迁移，再按 03 清单与 ADR-0016/standards 11 分域下沉其余后端。
- **W3 已完成（AI 自测门禁全过；待所有者实机走查 A6/A7）**：
  - 徽标/段落内联图片排布修复（2026-12-21）：`md_base/images.rs::layout_paragraph_with_images` 改为连续 Markdown/链接包图片复用 `html::layout_image_flow` 横向流式换行排布；`html.rs::layout_mixed_paragraph` 用 `images.rs::has_visible_text` 忽略空白/硬换行/纯 HTML 标签占位（修复 ArcMD README 顶部 `<a><img></a>`+裸 `<img>` 徽标逐张竖排、原始标签外露）；独占 `<br>` 段落高度按旧预览 4z；门禁 `md_base::tests::{consecutive_inline_images_flow_and_wrap, raw_html_anchor_images_flow_without_text_splits, standalone_br_paragraph_keeps_html_break_height}` + `workspace::reading_base::tests::base_badge_rows_flow_like_legacy`（含原始 HTML 徽标与 `<br>`，亮暗与旧预览零可见差异）。
  - 微交互：`Item::Link` 增 `underline_y/thickness/color`（下划线口径同旧 `inline_text`）；`BlockUiState.hover_action` + `ReadingBase.action_hover` 逐按钮悬停；`md_base/code.rs`/`blocks_table.rs` 使用 `code_pill_hover`。
  - 翻译视图：新增 `translate/translate_base.rs`（`App.translate_base`）：逐行 `RichDoc/FootnoteIndex/行高/ReadingBase` 缓存 + 条件全量重排；`render_document` 新增显式 `top` 参数（阅读传 `page.top`，译文行传行间距）；`LinkClick::Translate` 从 `render_document` 的 `link_action` 透传；旧 `render_markdown`/`RowWindow` 路径由 `base_reading.enabled=false` 回退保留至 W5。
  - 缩略图：`gallery/thumb/base_render.rs` 用每文档 `LayoutCache` + `layout_windowed_with_ui`/`paint_doc`（跳过文首 H1、`still` 缩放样式、首屏裁切）；`preview/md_image/item_static.rs` 静态图片层；`DisplayOptions.max_code_lines=24/max_table_rows=12` 预算；`ThumbParams.base_enabled` 回退旧渲染保留至 W5。
  - 基座修正：`md_base/blocks.rs::row_spacing`；`still` frontmatter 摘要行高改 `ceil(ascent+descent)`（修正旧 1.08px 偏移）；`Item::Link` 脚注回链下划线字段。
  - 双路径截图门禁：翻译 `base_translation_matches_legacy_screenshots`（only-light/dark 325/328px=代码卡阴影；both-light/dark 1348/1354px=表格水平细线 ≤15 通道抗锯齿；其余零）；缩略图 `base_thumbnail_matches_legacy_screenshot`（light 1494/dark 1787px=代码卡阴影；其余零，语料含图片/表格/代码/列表/公式/frontmatter）。
  - 行为测试：`base_link_hover_draws_underline_and_pill_uses_hover_color`、`base_translation_this_paragraph_link_starts_translation`、既有 `layout.rs` 翻译 4 项/缩略 15 项/workspace 全量通过；`md_base` 性能采样 200KB 0.96/0.94ms、1MB 6.29/5.62ms（预算内）。
  - 全门禁通过：fmt / clippy -D warnings / `cargo test --workspace --locked` / check-size / check-secrets。

## 下一步：M0 评审 → M1~M4 核心迁移 → W4/W5（W4 暂缓）

1. 先请所有者评审 [后端分层设计](docs/design/specs/phase-12/01-md-backend-layering.md)、[语法覆盖矩阵](docs/design/specs/phase-12/02-syntax-coverage-matrix.md) 与 [app 可独立后端清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)（M0）；确认总后端 crate `aimio-markdown`（含 `parse`/`document` 类收拢旧 `aimio-md`/`aimio-richtext`）、分层/端口/出口契约、分类轴、迁移批次及其它后端优先级后定稿，再动代码。
2. M1：新增 `crates/aimio-markdown` 总后端骨架：`parse/` 承接原 `aimio-md`、`document/` 承接原 `aimio-richtext`（旧 crate 名保留重导出 shim）、语义归一（块族/行内语义节点/等价写法归一/HTML 纯解析迁入/图片分类与媒体状态/自有几何与 Scene 类型/端口 trait），依赖守卫（禁 cpui/aimio-app/preview/AST 越层）；补等价归一单测，旧 crate 测试全过。
3. M2：L2 渲染样式（主题/高亮/chrome/占位文案键）+ L3 唯一 `InlineFlow`/`BlockFlow` 与各块族迁入核心；app 实现 `TextEngine/MediaProvider/Localizer/PaintBackend` 适配；`md_base` 改薄门面；保留 W2/W3 双路径截图、行为、200KB/1MB 性能门禁全绿。
4. M3：收口图片/徽标/HTML 混排入口（删 `layout_paragraph_with_images`/`layout_mixed_paragraph`/`layout_html` 平行分组；图片全分类 + 统一占位 + 真实 ArcMD/cc-haha 样例）；M4：W4 编辑收编在核心上接入，W5 删旧 `preview`/`md_base` 残片与结构守卫固化、同步架构/AGENTS。
5. 迁移期先设计后改、旧路径只接受致命修复、每批门禁未过不进下一批：fmt/clippy/test/check-size/check-secrets + 双路径截图/行为/perf；提交自测合格后主动执行，推送/版本号/安装版按红线。
6. W4 原编辑收编内容（读设计稿 §3.4/§4/§6 W4 与 `richtext/` 入口、整页全块编辑态、下方块下移与滚动锚定、显示标记全局开关默认关、复杂块显示态、删除 `richtext/` 自算 layout/paint/`tests_align`）移至 M4，在核心边界稳定后执行，不在现 `md_base` 上续补分支。

## 已确认口径（红线，不重议）

- 解析/渲染/排版唯一基座：阅读/翻译/编辑/缩略图只是覆盖层，不再另起排版；禁止 `md_base`/核心排版直接读 `aimio-md` AST；禁止模式层自算坐标/行盒/折行/列宽/块间距。
- 编辑激活 = 整页所有块同时处于编辑态；编辑真源保留 `RichDoc`（ADR-0013 核心继续有效）；显示符号是全局设置参数（默认隐藏，设置 › 外观）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送；安装版在所有者验收合格后主动构建。
- **2026-12-21 规范**（`standards/11-backend-first.md`，定稿）：新功能/能力先做后端归属判定——能否独立成后端核心逻辑块（脱离 app/cpui/窗口/App 可单测）；除必须 UI 接管的绘制适配/交互覆盖层/瞬态界面状态/平台界面适配外，全部归后端分组并暴露唯一公开入口（命令/查询/事件/类型），app 零纯逻辑；判定写入任务单/设计稿后再写码，例外明示并所有者确认；新能力先开后端入口再接 UI；配套 ADR-0016 与 [03 清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)。
- **2026-12-21 更新**：允许新增独立逻辑 crate `aimio-markdown` 作为 Markdown 总后端（内吸收 `aimio-md`/`aimio-richtext` 为 `parse`/`document` 类；ADR-0015，取代旧「不新增 crate」约束；仍要求零 UI/零 cpui/零 app 依赖、不改解析/往返/原文语义）。**ADR-0016 硬原则**：app 零纯逻辑，所有与 UI 无关的解析/模型/状态机/算法/fs/网络/缓存/调度/校验/文档几何/命中能力全部归后端分组并暴露唯一公开入口，app 只留 UI/适配/瞬态界面状态/编排；混合文件先拆接缝，新能力先开后端入口再接 UI。app 其它后端按 [03 清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 排期（P1 `aimio-workspace`、P2 `aimio-editor`、P3 扩展现有 translate/config/update、P4 `aimio-gallery`/`aimio-platform`；不为每模块造 crate）。语法覆盖按 [02 覆盖矩阵](docs/design/specs/phase-12/02-syntax-coverage-matrix.md) 分组，新增只在各自归属层补并补等价测试；UI/覆盖层不得按语法分支或重画块外观。

## 关键证据 / 注意

- 测试命令（PowerShell）：`cargo test --workspace --locked`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。
- 双路径诊断：`cargo test -p aimio-app --lib translate::translate_base::tests::base_translation_matches_legacy_screenshots -- --nocapture`；`cargo test -p aimio-app --lib gallery::thumb::state::tests::base_thumbnail_matches_legacy_screenshot -- --nocapture`；阅读 `workspace::reading_base::tests::base_matches_legacy_reading_screenshots`；影子 `md_base::shadow_tests`；性能 `md_base::tests::probe_cache_performance_200kb_and_1mb -- --nocapture`。
- 2026-12-21 命中：`reading_base::render_document` 的绝对覆盖层锚定 Immediate 父容器 border-box（忽略 padding），嵌套译文行时必须显式传 `top`（`gap`），否则行内绘制被错误 viewport 裁掉/覆盖层偏移。
- 2026-12-21 命中：`still` 缩略下 frontmatter 摘要用 cpui 文本默认单行高 `ceil(ascent+descent)`，不能写 `caption_size*1.6`（否则后续块整体偏移 1.08px，缩略截图门禁暴露）。
- 2026-12-21 命中：缩略 `ThumbDoc` 必须每文档独立 `LayoutCache`（`base_path` 不同会清空 entries，跨卡共享会逐卡失效）；`ThumbParams.base_enabled` 是内部回退开关（与 `app.base_reading.enabled` 同步）。
- 2026-12-21 命中：翻译截图测试同一文档路径会命中磁盘译文缓存使 toast 文案不同；每次运行前删 `aimio_translate::cache_path(cache_dir, path)`（同时清 `doc.zh.cache.json` 通过换临时根目录保证）。
- 2026-12-21 命中：`md_base` 段落内联图片必须按旧预览 `render_paragraph`/`render_images` 语义分组——连续图片（中间仅空白/软换行/纯 HTML 标签占位）走 `layout_image_flow` 横向流式换行居中，不能逐张竖排；判断文本段不能直接 `trim()` 整片 `rich.text`，`RawHtml` 非图标签/硬换行是 `OBJECT_CHAR` 占位，须按 run 用 `images.rs::has_visible_text` 判可见内容（ArcMD README `<a><img></a>` 徽标即因此被拆行并外露原始标签）；截屏对比须复用同一临时目录 tag，避免标题栏路径文本造成假差异。
- 收尾后自测合格可主动 commit（不推送）；安装版构建须所有者验收合格后主动执行。
