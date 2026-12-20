# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 M0 评审通过 + M1（`aimio-markdown` 总后端骨架、parse/document 迁入、L1 语义归一）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 进行中**（合同/设计稿/记录在 `docs/design/specs/phase-12/` 与 `docs/design/adr/`）：
  - 设计已定稿：所有者 2026-12-21 M0 评审通过 [ADR-0015](../docs/design/adr/ADR-0015-independent-markdown-core.md) · [ADR-0016](../docs/design/adr/ADR-0016-ui-only-app-backend-core.md) · [后端分层设计](../docs/design/specs/phase-12/01-md-backend-layering.md) · [语法覆盖矩阵](../docs/design/specs/phase-12/02-syntax-coverage-matrix.md) · [app 可独立后端清单](../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)；`standards/11-backend-first.md` 生效。
  - 已完成：W0~W3（阅读/翻译/缩略图切换基座，见 `w0~w3` 记录与 git `efd9818` 等）；徽标回归修复 `f4aa767`/`8234d26`。
  - **本会话完成 M1（2026-12-21，代码 + 文档，AI 自测门禁全过；未改用户行为）**：
    - 新增 `crates/aimio-markdown/`（零 UI/零 cpui/零 app，仅依赖 `markdown`）：`parse/` 承接原 `aimio-md`（源码/单测/doctest 全迁），`document/` 承接原 `aimio-richtext`（全部源码/编辑事务/测试迁入）；旧 `crates/aimio-md`、`crates/aimio-richtext` 改为 `pub use aimio_markdown::{parse,document}::*;` 门面，集成测试原样保留并通过；app/translate 零改动。
    - L1 `semantic/`：`normalize(RichDoc, DocMeta) → SemanticDoc`（`semantic/mod.rs` 类型 + `image.rs` 图片分类/媒体状态 + `inline.rs` 行内归一 + `block.rs` 块层归一 + `html/` 迁入的纯 HTML 解析 `parse/tree/attrs/table/align`）。覆盖：块族、行内节点、对齐（跨块 HTML 对齐栈同旧 `preview/html/align.rs` 规则）、链接（含 title/自动链接/HTML `<a>`/单图链接折叠为 `Image{link}`）、图片 6+ 写法、徽标链派生、硬换行、GFM/HTML 表格、任务/列表/callout/frontmatter/脚注/公式、未知标签保留内容不漏字形。
    - `scene/mod.rs` 自有几何/颜色/字体规格/`DrawOp`/`TextOp`/`RectOp`/`ImageOp`/`VectorOp`/`IconOp`/`Clip`/`HitRegion`/`HitPayload`/`A11yNode`/`Scene`；`ports.rs` 定义 `TextEngine`/`MediaProvider`/`Localizer`/`PaintBackend`（场景生成器与 app 适配留 M2）。
    - 守卫/测试：`tests/dependency_guard.rs`（依赖/源码/层级方向，含 `semantic`~`scene` 禁 `crate::parse`）+ `cargo tree -p aimio-markdown`（仅 `markdown → unicode-id`）；`tests/semantic_normalize.rs` 22 条，覆盖矩阵 §3 各行；`aimio-markdown` 单测 24 + 集成 26 + doctest 1 全过。
    - 文档同步：01 §10 落地记录（含 M1 微调）/02 活台账与状态/03/ADR-0015 实施注记/roadmap/CHANGELOG/架构总览/`02-app-modules`/根 `AGENTS.md` 地图与红线/crate README/P-047 补充。
  - 归档：上轮架构设计文档 `d2c57f4`/`3d9a104`/`90826e8`/`7cc8d42` 已在库；所有者已评审通过（M0 关闭）。
- 门禁（2026-12-21，M1 收尾实测）：`cargo fmt --all -- --check` / `cargo clippy --workspace --all-targets --locked -- -D warnings` / `cargo test --workspace --locked`（全过，含 `aimio-app` lib 454）/ `bash scripts/check-size`（仅既有 briefs 超软上限、tmp 101 提醒）/ `bash scripts/check-secrets` 通过。未跑 perf 基准（M1 未改 app 路径，无性能影响；M2 再跑 200KB/1MB）。

## 上一轮完成了什么（3~5 条）

1. 所有者 M0 评审通过 → 开工 M1：新建 `aimio-markdown` 总后端 crate，`parse`/`document` 全量迁入、旧 crate 改门面（全部旧测试通过）。
2. 实现 L1 语义归一与等价写法矩阵（22 条测试覆盖 02 §3 各行 + 图片 6+ 写法/徽标链/HTML 表格图/未知标签）。
3. 迁入纯 HTML 解析（`semantic/html/`）并保留原 app 旧路径冻结并存（旧行为零变化）。
4. 立 `scene/` 自有出口类型与 `ports.rs` 端口 trait 骨架、加依赖与层级守卫。
5. 文档闭环：01 §10、02/03 状态与证据、ADR-0015、roadmap、CHANGELOG、架构文档、根 AGENTS、crate README、CONTEXT。

## 下一步（按优先级，注明阻塞项）

1. **M2（需所有者指示开工）**：L2 渲染样式（主题令牌/调色板自有 Color/语法高亮从 `preview/highlight` 迁入/占位文案键经 Localizer）+ L3 唯一 `InlineFlow`/`BlockFlow` 与各块族/表格/代码/公式/图表/frontmatter 排版迁入核心；app 实现 `TextEngine/MediaProvider/Localizer/PaintBackend` 适配；`md_base` 改薄门面；保留 W2/W3 双路径截图、行为、200KB/1MB 性能门禁全绿；核心无 `preview`/cpui。同时补 `LaidDoc` 几何等价断言、源位置映射、`<picture>` 亮暗源轴。
2. M3：收口图片/徽标/HTML 混排入口（删 `layout_paragraph_with_images`/`layout_mixed_paragraph`/`layout_html` 平行分组；图片全分类 + 统一占位 + 真实 ArcMD/cc-haha 样例）；M4（W4/W5）：编辑收编在核心上接入 + 删旧 `preview`/`md_base` 残片 + 结构守卫固化 + 同步架构/AGENTS。
3. 其它后端域（[03 清单](../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)，按 ADR-0016/standards 11）：P1 `aimio-workspace`（扫描/树/面包屑/路径 1,171 行）、P2 `aimio-editor`（源码编辑器 model/layout/highlight 1,190 行）、P3 扩展现有 translate/config/update、P4 `aimio-gallery`/`aimio-platform`（可先模块）；优先级/开工由所有者排期。
4. 待所有者实机走查：W3 的 A6/A7；backlog 可立即动的小项：并行偶发失败测试 `thumbnail_image_area_still_clicks_open_the_document`、设置页返回入口宽度自适应、远程图/data URL 后台解码、Phase-1 §10 卸载核验；Phase-8 剩余待所有者安排。

## 已确认口径（红线，不重议）

- 解析/渲染/排版唯一基座：阅读/翻译/编辑/缩略图只是覆盖层；不另起排版；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene` 不直接读 `parse` AST（只经 `document`/`RichDoc`）；禁止 app 按语法分支与平行 layout 入口。
- **ADR-0016 硬原则**：app 零纯逻辑（UI 只留绘制适配/交互覆盖层/瞬态界面状态/平台界面适配），所有 UI 无关能力归后端分组并暴露唯一公开入口；但不在 core 塞非 Markdown 领域逻辑。
- 编辑激活 = 整页所有块同时处于编辑态；编辑真源保留 `RichDoc`（ADR-0013）；显示符号是全局设置参数（默认隐藏，设置 › 外观）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送；安装版在所有者验收合格后主动构建。
- Phase-12 新功能/修复先查 [02 覆盖矩阵](../docs/design/specs/phase-12/02-syntax-coverage-matrix.md) 分组并补等价测试；`aimio-md`/`aimio-richtext` 旧 crate 仅为迁移期门面，不再在其上新增；最终删除门面（调用方改经 `aimio-markdown`）。
- 旧 `DocMeta.definitions` 只存 URL 字符串（不含 title）；引用式链接/图片 title 在语义层暂为 None（M1 未扩字段）。想补需改 `document/meta` 与调用方并评估旧测试。

## 关键证据 / 注意

- 测试命令（PowerShell）：`cargo test --workspace --locked`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。M1 新测试：`cargo test -p aimio-markdown`（`--test semantic_normalize` / `--test dependency_guard`）；依赖核对 `cargo tree -p aimio-markdown`。
- 2026-12-21 命中（已入 P-047 补充）：**未定义**引用式图片 `![alt][missing]` 在 markdown-rs 解析期就退化为 `Text` 字面量，不产生 `ImageReference`，`import` 路径测不到 `UnresolvedRef`；该分支测法为构造模型层 `BlockKind::Image{source:"![alt][missing]"}` + 空 `DocMeta`（`semantic_normalize::missing_image_reference_is_unresolved_slot`）。
- 2026-12-21 命中：GFM 自动链接在 HTML `<a href="https://x">https://x</a>` 内会被 mdast 再解析成 Link（link mark 嵌在 HtmlLink 帧内），行内归一 `sync_mark_link` 需检测已有同目标链接帧、不叠第二层 `Link`，否则自动链接 4 写法不等价。
- 2026-12-21 命中：`crates/aimio-markdown/src/document/` 内源码由 `crate::` 批量改为 `crate::document::`、`aimio_md::` 改为 `crate::parse::`；`document` 的 `model` 是私有模块，跨模块只能从 `crate::document::{...}` 公开重导出取类型；`semantic`/`scene` 导入时注意（`crate::document::model::` 不可见）。
- 2026-12-21 命中：`semantic/html/` 是 app `preview/html/{parse,build,align}` 的**独立迁入拷贝**（旧路径冻结未改）；改旧预览或改核心 HTML 解析时两边需同步/等 M2 切换后再删旧，避免两份长期漂移。
- 2026-12-21 命中：`semantic_normalize` 等价断言默认比较整个 `SemanticBlock`（不含原文范围/BlockId/语法形态）；M1 语义模型故意不存这些字段，M2 若加源范围请挂 `LaidDoc` 或提供忽略元数据的等价比较。
- 2026-12-21 命中：旧 crate 门面 glob 重导出（`pub use aimio_markdown::document::*;`）会导出 `pub mod callout/clipboard/convert/flow/meta/rules/search`；新增 `document` 公共模块会自动出现在 `aimio-richtext` 门面，删除门面时调用方核对 `aimio_markdown::document::…` 路径。
- 收尾后自测合格可主动 commit（不推送）；安装版构建须所有者验收合格后主动执行。
