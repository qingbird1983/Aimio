# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 M2b（L3 唯一 InlineFlow/BlockFlow/块族/缓存迁入 `aimio-markdown::typeset` + 端口适配 + `md_base` 薄门面）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 进行中**：W0~W3 已交付（阅读/翻译/缩略图切换基座）；设计定稿（ADR-0015/0016、01/02/03、standards/11）；M0 完成。
- **M1 ✅**（`a51a487`）：`aimio-markdown` 骨架 + `parse`/`document` 迁入（旧 crate 为 `pub use` 门面）+ L1 `semantic/` + `scene/` + `ports` + 等价矩阵 22 条。
- **M2a ✅**（`8e10406`）：L2 单一真源 `render/`（阅读偏好 clamp、`Typography`、调色板/Diagram/Callout、语法高亮词法/语言表迁入；app 仅 cpui 映射/门面；`CalloutKind` 统一）。
- **M2b ✅ 已完成（2026-12-21，本次会话，门禁全过，未改用户行为；已提交见 git log）**：
  - 核心 `typeset/`（零 UI/零 cpui，依赖仅 `markdown` + 纯 Unicode `icu_segmenter`/`unicode-segmentation`）：`types.rs`/`style.rs`（`RenderStyle` + 核心自有几何/颜色/`FontSpec`/`Corners`/`IconName`/`Align`）；`inline*.rs`/`math_inline*.rs`/`wrap.rs` 唯一 `InlineFlow`（`wrap_styled` 自 app 迁入）；`layout.rs`/`blocks*.rs`/`code.rs`/`html_layout.rs`/`html_table.rs`/`images.rs`/`scroll_clip.rs`/`cache*.rs` 唯一 `BlockFlow`、各块族、块缓存/窗口化/离屏估算；`html/` 原 `preview/html` parse/build（含 11 测试）/align 迁入；`table`/`list`/`callout`/`footnote`/`quote`/`image` 纯函数单一真源。
  - 端口（`ports.rs`）：`TextEngine`（`FontSpec` 增 `tabular_nums`/构造器；`FontMetrics` 增 `x_height`/`cap_height`/`cell`）；`MediaProvider::{load_image, image_error, layout_math, layout_mermaid}` + `MediaHandle` 不透明句柄（图片解码/缓存/远程需求、TeX/Mermaid 布局仍留 app）；`Localizer::text(key)`。
  - app：`md_base` 7 文件薄门面（`mod`/`cache`/`paint`/`query`/`types`/`tests`/`shadow_tests`）；`cache.rs` 为 `LayoutCache` 包装 + `CpuiText`/`Host`/`Strings` 适配器；`paint.rs` 映射核心 Item→cpui 并 downcast 媒体句柄；`query.rs` 暂留 app 消费核心 `LaidDoc`；`reading_base/overlay.rs` 拆出 `image_layer.rs` 守 600 行；旧 `preview` 共享纯函数/HTML 构树/折行改重导出核心。
  - 证据（实测）：`cargo tree -p aimio-markdown --depth 1` 仅 `icu_segmenter`/`markdown`/`unicode-segmentation`；核心单测 52（含迁入 html parse/build 11 条）+ `semantic_normalize` 22 + `dependency_guard` 4（`render`/`typeset` 纳入禁读 parse AST 守卫）+ 新增 `typeset_flow` 3 独立端口测试；`cargo test --workspace --locked` 全过（app lib 431 = M2a 442 − 11 条随实现迁核心）；三组双路径截图门禁 `base_matches_legacy_reading_screenshots`（0.34s）/`base_translation_matches_legacy_screenshots`（9.04s）/`base_thumbnail_matches_legacy_screenshot`（0.05s）通过、零可见差异；`shadow_preview_vs_base_corpus` 0 mismatch；perf（复测）200KB steady 1.00ms/滚动 0.94ms、1MB steady 5.50ms/滚动 5.92ms；fmt/clippy `-D warnings --locked`/check-size/check-secrets 全绿（既有 briefs/tmp 提醒）。
  - 文档：01 §11 M2b 方案+落地记录、02 矩阵 §5/§7、roadmap Phase-12 行、CHANGELOG、架构总览/`02-app-modules`、根 `AGENTS.md` 地图、`aimio-markdown` README、CONTEXT。

## 上一轮完成了什么（3~5 条）

1. 先写 M2b 方案（核心 `typeset` 结构、端口扩展、范围边界）再改码。
2. 迁移 L3 全量（Inline/Block/块族/HTML/缓存/窗口化/纯函数）到 `aimio-markdown::typeset`，核心零 cpui/app。
3. 端口落地：`TextEngine`/`MediaProvider`/`Localizer` + `MediaHandle`；TeX/Mermaid/图片解码留 app 适配器。
4. app `md_base` 缩为薄门面并适配覆盖层/缩略图/译文；旧 `preview` 共享实现重导出核心；超行文件拆分。
5. 三组双路径截图、shadow 对比、200KB/1MB perf、全量测试/门禁/文档闭环。

## 下一步（按优先级，注明阻塞项）

1. **M2c（下一批，待开工指示）**：`Item → Scene`/`HitRegion`/`A11yNode`；`PaintBackend`/`Localizer` 场景出口；`query`（命中/光标/选区/锚点/滚动）迁核心；app 阅读/翻译/缩略图覆盖层改消费核心场景/查询；`MediaHandle` 收口为 `DrawOp`/`AssetId`；结构守卫完整版固化；`ReadingStyle`/cpui 颜色映射副本收口。范围/方案见 [01 §11](../docs/design/specs/phase-12/01-md-backend-layering.md)。
2. M3：图片/徽标/HTML 混排入口收口（§4 全表）、占位统一、等价/截图测试；评估 TeX/Mermaid 引擎核心化。
3. M4：W4 编辑收编 + W5 删旧 `preview`/`md_base` 残片与临时双轨、结构守卫 CI 化、文档同步。
4. 其它后端域按 [03 清单](../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 排期（P1 `aimio-workspace`、P2 `aimio-editor`、P3 扩展 translate/config/update、P4 `aimio-gallery`/`aimio-platform`）；待所有者排期。
5. 待所有者实机走查：W3 的 A6/A7；小项 backlog：并行偶发失败测试 `thumbnail_image_area_still_clicks_open_the_document`、设置页返回入口宽度自适应、远程图/data URL 后台解码、Phase-1 §10 卸载核验；Phase-8 剩余待安排。

## 已确认口径（红线，不重议）

- 解析/渲染/排版唯一基座；阅读/翻译/编辑/缩略图只是覆盖层；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene`/`render`/`typeset` 不直接读 `parse` AST（只经 `document`/`RichDoc`）；禁止 app 按语法分支与平行 layout 入口。
- **ADR-0016 硬原则**：app 零纯逻辑；除 UI 适配/覆盖层/瞬态界面状态/平台界面适配外，所有 UI 无关能力归后端分组并暴露唯一入口；不在 core 塞非 Markdown 领域逻辑。
- 编辑激活 = 整页所有块同时处于编辑态；`RichDoc` 真源（ADR-0013）；显示符号是全局设置参数（默认隐藏，设置 › 外观）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送；安装版在所有者验收合格后主动构建。
- Phase-12 新功能/修复先查 [02 覆盖矩阵](../docs/design/specs/phase-12/02-syntax-coverage-matrix.md) 分组并补等价测试；`aimio-md`/`aimio-richtext` 旧 crate 只是迁移期门面；门面最终删除。
- L2 调色板/规格/高亮/阅读偏好单一真源在 `aimio-markdown::render`；L3 唯一排版在 `aimio-markdown::typeset`；app `md_base` 只是门面/端口适配/绘制映射/暂留查询，**不要再在 app 新增排版、调色板、规格、折行、列宽、HTML 构树、纯函数副本**；旧 `preview` 冻结只做重导出/致命修复。
- 旧 `DocMeta.definitions` 只存 URL 字符串（不含 title）；引用式链接/图片 title 在语义层暂为 None。

## 关键证据 / 注意

- 命令（PowerShell）：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。核心测试：`cargo test -p aimio-markdown --locked --offline`（`--test typeset_flow` / `--test semantic_normalize` / `--test dependency_guard`）；依赖 `cargo tree -p aimio-markdown --depth 1`。截图门禁：`cargo test -p aimio-app --lib base_matches_legacy_reading_screenshots` / `base_translation_matches_legacy_screenshots` / `base_thumbnail_matches_legacy_screenshot`；性能：`cargo test -p aimio-app --lib probe_cache_performance_200kb_and_1mb -- --nocapture`。
- 2026-12-21 M2b 注意：核心 `typeset` 不得 import cpui/app/preview；measure/metrics 一律走 `TextEngine`（`typeset::text::TextEngineExt` 提供 `width`/`font_metrics` 便捷方法），字体用 `scene::FontSpec`（`ui`/`mono`/`weight`/`italic`/`tabular_nums`；app 适配器映射 cpui Font）。旧代码里的 `fonts.measure(font, text)` 口径对应 `engine.width(font, text)`。
- 2026-12-21 M2b 注意：`scene::Rect` 字段是 `width`/`height`（不是 cpui 的 `w`/`h`）；`Item` 的媒体字段：`Image.content: MediaHandle`、`Math.math: Rc<MathAsset>`（`.handle/.width/.ascent/.descent`）、`Mermaid.layout: Rc<DiagramAsset>`（`.handle/.width/.height`）；app 用 `MediaHandle::downcast::<T>()` 还原 `Rc<MathBox>`/`Rc<DiagramLayout>`/`Rc<ImageContent>`。
- 2026-12-21 M2b 注意：媒体缓存/远程图片注入仍在 app `md_base::cache::LayoutCache`（包装核心块缓存；`set_remote_image` 调核心 `clear()`；`Host` 实现 `MediaProvider` 的图片缓存/解码/统一错误文案 + `MathCache`/`MermaidCache`）；核心只做图片尺寸/圆角/布局、公式/图表块几何与回退。
- 2026-12-21 M2b 注意：`md_base` 类型是核心 `typeset` 重导出；`DisplayKey::new` 现收 `&RenderStyle`，app 调用点用 `md_base::display_key(width, &style, options)`（translate_base/测试已改）；`md_base::paint_doc` 仍只画块外观，图片层由 `reading_base/image_layer.rs` 绘制（overlay 拆出守 600 行）。
- 2026-12-21 M2b 注意：app 测试计数 442→431、核心 41→52 是 `preview/html` parse/build 11 条测试随实现迁入核心，不是丢测试；三组截图门禁与 shadow 对比仍全绿。
- 2026-12-21 M2a 注意：`aimio-config` 依赖 `aimio-markdown`（阅读偏好重导出）；`CalloutKind` 统一 `document::callout::CalloutKind`；`to_cpui(core::Color)` 直接拷贝分量，不能改公式否则截图差像素。
- 收尾后自测合格可主动 commit（不推送）；安装版构建须所有者验收合格后主动执行。
