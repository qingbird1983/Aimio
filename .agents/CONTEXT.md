# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 M2c（L4 `scene::build`/`query/` 迁核心 + app `PaintBackend`/覆盖层切换 + 结构守卫初版）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 进行中**：W0~W3 已交付；设计定稿（ADR-0015/0016、01/02/03、standards/11）；M0 完成。
- **M1 ✅**（`a51a487`）：`aimio-markdown` 骨架 + `parse`/`document` 迁入 + L1 `semantic/` + `scene/` + `ports` + 等价矩阵 22 条。
- **M2a ✅**（`8e10406`）：L2 单一真源 `render/`（阅读偏好、排版规格、调色板、语法高亮词法/语言表）；app 仅 cpui 映射/门面。
- **M2b ✅**（`d37d23b`）：L3 唯一 `InlineFlow`/`BlockFlow`/块族/缓存/窗口化迁 `typeset/`；`TextEngine`/`MediaProvider`/`Localizer` 端口；`md_base` 7 文件薄门面。
- **M2c ✅ 已完成（2026-12-21，本次会话，门禁全过，未改用户可见行为；已提交见 git log）**：
  - 核心 `scene/`：`DrawOp` 补 `Rect`（fill/border/`Corners`，`inside` 描边生成时换算，`BorderSpec.round`）/`Circle`/`Vector`/`Icon`（`IconName`+`native`）/`Image`/`Math`/`Diagram`/`Clip`；`ImageOp`/`MathOp`/`DiagramOp`/`HitPayload::ImageLightbox` 只带 `AssetId`，`Scene` 增 `assets: Vec<MediaHandle>` + `asset(id)`（`MediaHandle` 为资产表内部载体、指针相等比较）；`HitRegion.a11y: Option<usize>` 关联节点；`HitPayload` 类型化（`Link`+`LinkUnderline`/`Task`/`Action`/`ImageLightbox`/`ScrollRegion`/`Footnote`/`MediaRetry`）；`ActionKind` 归 `scene`（typeset 重导出）；`Localizer::text_with(key,arg)`。
  - 核心 `scene/build.rs::build(LaidDoc, viewport, UiState, Localizer) -> Scene`：内容坐标 `ops` 按旧绘制裁剪口径；`hits`/`a11y` 按 `VIEWPORT_OVERSCAN=240`；叶/标签/公式/图表/图片/控件无障碍；任务 Checkbox 名经 `Localizer::text_with("preview-task-toggle", …)`，胶囊 Button 按 `UiState` 选键经 `Localizer::text`。
  - 核心 `query/`（纳入禁读 `parse` AST 守卫）：`hit_test`/`caret_rect`/`selection_rects`/`text_selection_rects`/`selection_text`/`block_text`/`link_at`/`task_at`/`word_range{,_hit}`/`leaf_range_hit`/`block_at`/`interactive_block_at`/`outline_tops`/`jump_geometry`/`hit_region_at`/`hit_is_control`；几何 `scene::{Point,Rect}`，测量经 `TextEngine`。
  - app `md_base/paint.rs` 改为 `PaintBackend` 适配 `CpuiPaint` + `PaintConfig { width,height,offset,z,shadow,still,passive,gifs }`：主画布绘制非媒体 op（文本/矩形/圆/矢量/图标/公式/图表），再按 `Scene.ops` 统一声明图片/GIF/SVG 元素（圆角裁剪/阴影/静态首帧/GIF 推进）；`open_image_lightbox`/`a11y_role`；`md_base/query.rs`、`reading_base/image_layer.rs`、`preview/md_image/item_static.rs` 删除。
  - 覆盖层：`workspace/reading_base/overlay.rs` 消费 `Scene.hits/a11y`（链接/任务/胶囊/图片点击、滚动代理、无障碍控件），选区/词叶/复制/悬停块/大纲跳转改调核心 `query`；`gallery/thumb/base_render.rs` 消费 `Scene` + `PaintBackend`（`still=true, passive=true`）+ `Scene.a11y`；`translate_base` 调用面保持；`ReadingStyle`/旧 `preview` 回退路径保留。
  - 结构守卫：核心 `tests/dependency_guard.rs` 扩 `query`；新增 app `tests/structure_guard.rs`（2 条）阻断 `md_base` 第二套查询/排版与覆盖层 `Item::`/`MediaHandle`/图片绘制回潮。
  - 证据（实测）：`cargo tree -p aimio-markdown --depth 1` 仍仅 `icu_segmenter`/`markdown`/`unicode-segmentation`；新增 `scene_query_flow` 3 条；`cargo test --workspace --locked --offline` 全过（app lib 431 + structure_guard 2；`scene_query_flow` 3、`typeset_flow` 3、`dependency_guard` 4、`semantic_normalize` 22、doctest 1）；三组双路径截图门禁通过（既有边界不变）、`shadow_preview_vs_base_corpus` 0 mismatch；perf 单独复测 200KB steady 1.00ms/滚动 0.96ms、1MB steady 6.30ms/滚动 6.06ms；fmt/clippy `-D warnings`/check-size/check-secrets 全绿（既有 briefs/tmp 提醒）。
  - 文档：01 §11 M2c 方案+落地记录、02 矩阵 §5/§7、03 清单、roadmap、CHANGELOG、架构总览/`02-app-modules`、根 `AGENTS.md`/app `AGENTS.md` 地图、`aimio-markdown` README、CONTEXT。

## 上一轮完成了什么（3~5 条）

1. 先写 M2c 方案（场景/查询出口、资产表、覆盖层切换、守卫边界）再改码。
2. 核心落地 `scene/build.rs`（DrawOp/HitRegion/A11yNode/本地化）与 `query/`（全部命中/选区/锚点查询）。
3. app `PaintBackend`（统一图片/GIF/SVG 元素绘制）+ 阅读/缩略/译文覆盖层切 `Scene`/`query`；删除 app 查询与图片层/静态图片绘制旧文件。
4. 初版结构守卫（核心 AST 守卫 + app 源码守卫）；新增独立端口测试与全量门禁/截图/shadow/perf 验证。
5. 文档闭环（01/02/03、roadmap、CHANGELOG、架构、AGENTS 地图、README、CONTEXT）。

## 下一步（按优先级，注明阻塞项）

1. **M3（下一批，待开工）**：图片/徽标/HTML 混排入口收口（§4 全表）；`Scene.media_requests` 入库（当前仍 app `remote_wanted`）；占位统一、等价/截图测试；评估 TeX/Mermaid 引擎核心化。见 [01 §11](../docs/design/specs/phase-12/01-md-backend-layering.md)。
2. M4：W4 编辑收编 + W5 删旧 `preview`/`md_base` 残片与双轨、结构守卫 CI 化、文档同步。
3. 其它后端域按 [03 清单](../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 排期（P1 `aimio-workspace`、P2 `aimio-editor`、P3 扩展 translate/config/update、P4 `aimio-gallery`/`aimio-platform`）。
4. 待所有者实机走查：W3 的 A6/A7；backlog：设置页返回入口宽度自适应、远程图/data URL 后台解码、Phase-1 §10 卸载核验、Phase-8 剩余。
5. 安装版：待所有者验收 M2c 后按红线主动构建（`cargo build --release -p aimio --locked` → ISCC → `dist\aimio-md-{版本}-setup.exe`，不升版本号）。

## 已确认口径（红线，不重议）

- 解析/渲染/排版/场景/查询唯一基座；阅读/翻译/编辑/缩略图只是覆盖层；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene`/`query`/`render`/`typeset` 不直接读 `parse` AST（只经 `document`/`RichDoc`）；禁止 app 按语法分支与平行 layout/查询入口。
- **ADR-0016 硬原则**：app 零纯逻辑；除 UI 适配/覆盖层/瞬态界面状态/平台界面适配外，所有 UI 无关能力归后端分组并暴露唯一入口。
- 编辑激活 = 整页所有块同时处于编辑态；`RichDoc` 真源（ADR-0013）；显示符号是全局设置参数（默认隐藏）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- L2 单一真源在 `aimio-markdown::render`；L3 在 `typeset`；L4 出口/查询在 `scene`/`query`；app `md_base` 仅端口适配/`PaintBackend` 绘制适配/类型重导出；旧 `preview` 冻结只重导出/致命修复。
- 旧 `DocMeta.definitions` 只存 URL 字符串（不含 title）；引用式链接/图片 title 在语义层暂为 None。
- M2c 已知边界：图片空 alt 的无障碍名沿用 core `alt`（SVG 空 alt 旧为 "SVG" 的差异留 M3 媒体分类统一）；`MediaRequest` 登记暂留 app `remote_wanted`。

## 关键证据 / 注意

- 命令（PowerShell）：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。核心测试：`cargo test -p aimio-markdown --locked --offline`（`--test scene_query_flow` / `--test typeset_flow` / `--test semantic_normalize` / `--test dependency_guard`）；依赖 `cargo tree -p aimio-markdown --depth 1`。截图门禁：`cargo test -p aimio-app --lib base_matches_legacy_reading_screenshots` / `base_translation_matches_legacy_screenshots` / `base_thumbnail_matches_legacy_screenshot`；性能：`cargo test -p aimio-app --lib probe_cache_performance_200kb_and_1mb -- --nocapture`。
- 2026-12-21 M2c 注意：`Scene::asset(AssetId)` 索引 `Scene.assets`；媒体 `DrawOp` 只带 `AssetId`，app `CpuiPaint` 解析 `MathBox`/`DiagramLayout`/`ImageContent` 绘制；`PaintConfig::passive` 仅缩略图 true（主画布不拦卡片点击）。`paint_ops` 只画非媒体 op（测试/主画布闭包用），图片元素由 `CpuiPaint::paint_images` 统一声明。
- 2026-12-21 M2c 注意：`reading_base/overlay.rs` 必须用 `scene.a11y[hit.a11y]` 取交互控件 Role/名称；A11y `Label` 用 `aria_value`、其它用 `aria_label`；直接删 `md_base/query.rs` 后 app 测试走 `aimio_markdown::query::*` + `CpuiText(&fonts)` 与 `scene::Point`。
- 2026-12-21 M2c 注意：`ActionKind` 定义在 `scene`（typeset 重导出）；`BorderSpec { color, width, round }`；`RectOp { rect, fill, border, corners }`；`IconOp { rect, name, color, native }`；`Scene` 派生 `PartialEq` 依赖 `MediaHandle` 指针相等。
- 2026-12-21 M2b 注意：`typeset` measure/metrics 统一走 `TextEngine`（`TextEngineExt::width/font_metrics`），字体用 `scene::FontSpec`；`scene::Rect` 字段 `width/height`；媒体缓存/远程注入仍在 app `md_base::cache::LayoutCache`。
- 收尾后自测合格可主动 commit（不推送）；安装版构建须所有者验收合格后主动执行。
