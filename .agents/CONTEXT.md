# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 M2 拆批 + M2a（L2 渲染样式/调色板/高亮迁入 `aimio-markdown::render`）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 进行中**：W0~W3 已交付（阅读/翻译/缩略图切换基座）；设计已定稿（ADR-0015/0016、01/02/03、standards/11）；M0 关闭。
- **M1 ✅ 已完成**（提交 `a51a487`）：`crates/aimio-markdown` 骨架；`parse/`（原 aimio-md）、`document/`（原 aimio-richtext）全量迁入，旧 `crates/aimio-md`/`aimio-richtext` 为 `pub use aimio_markdown::{parse,document}::*;` 门面；L1 `semantic/`（`normalize(RichDoc, DocMeta) → SemanticDoc`、`image.rs` 图片分类/媒体状态、`inline.rs`、`block.rs`、`html/` 迁入纯 HTML 解析）；`scene/` 自有几何/颜色/字体规格/`DrawOp`/`HitRegion`/`A11yNode`/`Scene`；`ports.rs` 端口 trait；`tests/dependency_guard.rs` + `tests/semantic_normalize.rs` 22 条。
- **M2 拆三子批**（[01 §11](../docs/design/specs/phase-12/01-md-backend-layering.md)）：M2a 样式单一真源 → M2b L3 排版核心与端口适配 → M2c L4 Scene 出口/覆盖层切换/结构守卫。
- **M2a ✅ 已完成（2026-12-21，本次会话，门禁全过，未改用户行为；已提交）**：
  - 核心 `aimio-markdown::render/`（零 UI/零 cpui）：`reading.rs`（阅读字号/行高 clamp；`aimio-config/reading.rs` 改重导出 → 依赖 `aimio-config → aimio-markdown`）；`typography.rs`（`TYPOGRAPHY`/`Typography`/全部 spec/`from_reading`/`scaled`/`heading*`）；`colors.rs`（`DocumentColors`/`SyntaxColors`(21 类)/`CalloutKind` 重导出 `document::callout::CalloutKind`/`CalloutTone`/`callout_tone`/亮暗调色板）；`diagram.rs`（`DiagramSpec`/`DiagramColors`/`diagram_colors`）；`highlight/`（原 app `preview/highlight` 13 文件全量迁入并公开 `Language/LineState/Token/TokenKind/HighlightCache/highlight_source/highlight_line/language_label/resolve_fence`）。颜色统一用 `scene::Color`（新增 `hex`/`alpha`，数学同 cpui）。
  - app 适配层：`preview/typography.rs` 重导出核心规格 + 保留 `ReadingStyle`（cpui Color/Align 上下文，`new`/`with_defaults`）；`preview/document_theme.rs` 删本地调色板/规格常量与重复 `CalloutKind`，保留 cpui 版 `DocumentColors`/`SyntaxColors`/`CalloutTone`/`to_cpui` 映射与 `App::{typography,reading_style,reading_style_key}`；`preview/diagram_theme.rs` 保留 cpui 版 `DiagramColors`/`diagram_colors`，`DiagramSpec` 重导出核心；`preview/highlight/mod.rs` 仅重导出（`highlight_source` 仅 `#[cfg(test)]` 导出给 app 测试）。调用方路径/类型名不变；app 新增 `aimio-markdown` 依赖。
  - 证据（实测）：`cargo tree -p aimio-markdown` 仍仅 `markdown → unicode-id`；`aimio-markdown` 单测 41（含迁移的规格/调色板/高亮/阅读偏好测试）；`cargo test --workspace --locked` 全过（app lib 442——原高亮 14 测试随实现迁核心）；三组双路径截图门禁 `base_matches_legacy_reading_screenshots`（0.34s）/`base_translation_matches_legacy_screenshots`（9.07s）/`base_thumbnail_matches_legacy_screenshot`（0.05s）通过、零可见差异；`probe_cache_performance_200kb_and_1mb` 200KB steady 1.30ms/滚动 0.93ms、1MB steady 5.98ms/滚动 5.81ms；fmt/clippy/check-size/check-secrets 全绿（均有既有 briefs/tmp 提醒）。
  - 文档同步：01 §11 计划 + M2a 记录、02 §5/§7、roadmap Phase-12 行、CHANGELOG、架构总览/`02-app-modules`、根 `AGENTS.md` 地图、`aimio-markdown` README、CONTEXT。

## 上一轮完成了什么（3~5 条）

1. 定 M2 三子批拆分并写入 01 §11（先设计后改）。
2. L2 单一真源落地 `render/{reading,typography,colors,diagram,highlight}`（含 3,830 行高亮词法/语言表迁移与测试）。
3. app `preview/{typography,document_theme,diagram_theme,highlight}` 改适配/门面；`CalloutKind` 统一；`aimio-config` 阅读偏好改重导出。
4. 门禁全绿（含三组双路径截图与 perf 回测）；文档闭环。

## 下一步（按优先级，注明阻塞项）

1. **M2b（下一批，待开工指示）**：把 `md_base`（约 6k 行）+ 其依赖的 `preview` 纯逻辑迁入核心 `typeset/`：
   - 唯一 `InlineFlow`/`BlockFlow` 与各块族（段落/标题/列表/表格/代码/公式/图表/HTML/图片/frontmatter/脚注）；`TextEngine`/`MediaProvider` 端口接入（app 实现 cpui FontSystem/图片解码适配）。
   - 关键耦合现状（开工先读）：`md_base/{types,layout,cache,paint,inline,inline_spans,inline_query,math_inline*,blocks*,code,html*,images}.rs` 深度使用 `cpui::{Font,FontSystem,FontWeight,Color,Rect,IconName,Corners,Painter}` 与 `preview::{typography,document_theme,highlight}`（后两者现在是 app 适配层/门面，`aimio-markdown::render` 是底层真源）；`md_base/inline.rs` 调 `preview::inline_text::wrap_styled`；`md_base/paint.rs` 调 `preview::{math,mermaid,ui::icons}` 绘制；`md_base` 还读 `aimio_richtext::meta`（现经门面 → `aimio_markdown::document::meta`）。
   - 建议路径：先在核心定 `RenderStyle`（core colors/typo/Align）与 `TextEngine`（cpui 适配在 app）、`FontSpec` 补齐（cpui Font 需要 size/weight/family 等）；再按块族逐个迁（或整目录迁入 `typeset/` 后用自有类型替换 cpui 类型/测量），`md_base` 变薄门面保留 W2/W3 覆盖层接口；每步跑三组双路径截图 + 行为 + perf。
2. M2c：`Item → Scene/DrawOp/HitRegion/A11yNode`、`PaintBackend`/`Localizer` 适配（占位/按钮文案键）、查询迁核心、阅读/翻译/缩略图覆盖层切换、结构守卫初版；之后 M3（图片/徽标/HTML 混排入口收口）、M4（W4 编辑收编 + W5 删旧 `preview`/`md_base` 残片）。
3. 其它后端域按 [03 清单](../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 排期（P1 `aimio-workspace`、P2 `aimio-editor`、P3 扩展 translate/config/update、P4 `aimio-gallery`/`aimio-platform`）；待所有者排期。
4. 待所有者实机走查：W3 的 A6/A7；小项 backlog：并行偶发失败测试 `thumbnail_image_area_still_clicks_open_the_document`、设置页返回入口宽度自适应、远程图/data URL 后台解码、Phase-1 §10 卸载核验；Phase-8 剩余待安排。

## 已确认口径（红线，不重议）

- 解析/渲染/排版唯一基座；阅读/翻译/编辑/缩略图只是覆盖层；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene` 不直接读 `parse` AST（只经 `document`/`RichDoc`）；禁止 app 按语法分支与平行 layout 入口。
- **ADR-0016 硬原则**：app 零纯逻辑；除 UI 适配/覆盖层/瞬态界面状态/平台界面适配外，所有 UI 无关能力都归后端分组并暴露唯一入口；不在 core 塞非 Markdown 领域逻辑。
- 编辑激活 = 整页所有块同时处于编辑态；`RichDoc` 真源（ADR-0013）；显示符号是全局设置参数（默认隐藏，设置 › 外观）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送；安装版在所有者验收合格后主动构建。
- Phase-12 新功能/修复先查 [02 覆盖矩阵](../docs/design/specs/phase-12/02-syntax-coverage-matrix.md) 分组并补等价测试；`aimio-md`/`aimio-richtext` 旧 crate 只是迁移期门面；门面最终删除。
- L2 调色板/规格/高亮/阅读偏好单一真源在 `aimio-markdown::render`；app `preview::{document_theme,typography,diagram_theme,highlight}` 只是 cpui 映射/门面，**不要在这些 app 文件里再加常量或规格**；新颜色/规格/语言改核心 render。
- 旧 `DocMeta.definitions` 只存 URL 字符串（不含 title）；引用式链接/图片 title 在语义层暂为 None。

## 关键证据 / 注意

- 测试命令（PowerShell）：`cargo test --workspace --locked`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。M1 测试：`cargo test -p aimio-markdown`（`--test semantic_normalize` / `--test dependency_guard`）；依赖核对 `cargo tree -p aimio-markdown`。双路径截图门禁：`cargo test -p aimio-app --lib base_matches_legacy_reading_screenshots` / `base_translation_matches_legacy_screenshots` / `base_thumbnail_matches_legacy_screenshot`；性能：`cargo test -p aimio-app --lib probe_cache_performance_200kb_and_1mb -- --nocapture`。
- 2026-12-21 M2a 注意：`aimio-config` 现在依赖 `aimio-markdown`（`reading.rs` 重导出 clamp/常量），避免两份阅读偏好范围；若后续不想保留该依赖方向，需把 clamp 归属改由 app 传入并同步测试。
- 2026-12-21 M2a 注意：app 中 `CalloutKind` 已统一为 `aimio_markdown::document::callout::CalloutKind`（`preview::document_theme` 重导出）；`preview::callout` 返回值同类型。不要再定义重复枚举。
- 2026-12-21 M2a 注意：app `preview/highlight` 仅重导出（`highlight_source` 仅测试期导出）；app 旧的 `editor/highlight.rs` 测试与 `md_base` 引用都经门面，改核心高亮请改 `aimio-markdown/src/render/highlight`。
- 2026-12-21 M2a 注意：`to_cpui(core::Color)` 直接拷贝 r/g/b/a 分量（法同 cpui `Color::hex`），不能改公式否则截图门禁差像素；核心 `Color::hex` 在 `scene/mod.rs`。
- 2026-12-21 M2a 注意：`view`/测试计数变化（app lib 454→442、核心 24→41）是 highlight 14 测试随实现迁入核心所致，不是丢测试。
- 收尾后自测合格可主动 commit（不推送）；安装版构建须所有者验收合格后主动执行。
