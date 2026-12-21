# aimio-markdown

Markdown 总后端（Phase-12 / ADR-0015）：零 UI、零 cpui、零 `aimio-app`。

## 模块

| 模块 | 职责 |
|---|---|
| `parse/` | 原 `aimio-md`：CommonMark+GFM 解析 AST + 原文字节偏移 + 大纲 + 引用定义索引（依赖 `markdown`） |
| `document/` | 原 `aimio-richtext`：`RichDoc` 文档模型、Markdown 往返/导入、编辑事务/撤销/结构编辑/搜索、`DocMeta` |
| `semantic/` | L1 语义归一（Phase-12 M1/M3）：`RichDoc + DocMeta → SemanticDoc`（块族/行内节点/链接/脚注/图片分类与媒体状态）与源位置投影 `source.rs`（`LayoutGroup`/`LayoutBlock`/`LayoutFamily` + `SourcedInline`/`InlineSource`）；`html/` 为唯一 HTML 解析/构树/`HtmlCache`；`html_bridge`/`inline_atoms`/`inline_build` 拆分为守 600 行 |
| `render/` | L2 渲染样式单一真源（Phase-12 M2a）：阅读偏好范围（`reading`）、排版规格（`typography`：`Typography`/`TYPOGRAPHY`/`from_reading`/`scaled`）、调色板（`colors`/`diagram`：`DocumentColors`/`SyntaxColors`/`DiagramColors`/`CalloutTone`，自有 `scene::Color`）、语法高亮词法/语言表（`highlight/`，迁自 app `preview/highlight`）；app 只做 cpui 颜色映射与 `ReadingStyle` 适配 |
| `typeset/` | L3 排版核心（Phase-12 M2b/M3/M4a）：唯一 `InlineFlow`/`BlockFlow` 与各块族（段落/标题/列表/表格/代码/公式/图表/HTML 展开/图片/frontmatter/脚注/引用/callout/源码回退）、块级缓存/局部重排/窗口化/离屏估算/横向滚动裁剪；消费 L1 `FlatInline`（`inline_flat.rs`）与 `LayoutGroup`，统一段落/HTML 图片流（`layout_flow.rs`/`images.rs`）、块图与 `LayoutTable{from_html}`（`blocks_table.rs`/`table_width.rs`）；`wrap` UAX#14 折行；`editing=true` 源码框+预览（`source_box.rs`：Math/HTML/Image/Frontmatter/Mermaid）；入口 `LayoutCache::layout(doc, &LayoutEnv, viewport, &UiState)`；零 UI，测量/媒体/文案只经端口；`LaidBlock.media_requests` 输出未就绪/失败媒体需求 |
| `edit/` | 编辑显示态排版核心（Phase-12 M4b/M4c-1）：展示投影 `DisplayBlock`/`DisplayKind`/`Marker`/`SourceKind`/`MarkupPiece`/`collect_display`；`EditLayout` 整篇编辑排版状态（`blocks`/`cache`/`ys`/`content_h`/`tables`/`callouts`/`quote_bars`/`images`）与 `EditLayout::ensure`（叶缓存、复制态/图片态/展开态/标记显隐失效、大文档估算与滚入重排）；叶布局与绘制项（代码卡 pill/复制按钮/行号、列表/任务/脚注/引用/callout/分隔线、公式/Mermaid 预览、图片占位/Ready）；`markup.rs` 编辑显示标记投影（`MarkVisibility::Shown` 时标题 `#` 前缀与行内样式/链接规范标记以次要色插入 `BlockLayout.display_text`，模型↔展示偏移映射，`StyleSpan.model` 保留模型范围；隐藏态恒等）；表格与几何盒（列宽/行等高/对齐/共享行顶/宽表横滚、`TableBox`/`CalloutBox`/`QuoteBar`）；`edit::geometry`（光标/命中/选区/任务/当前单元格，按模型偏移进出）；`edit::scene::build` 输出 `Scene`+资产表（选区/查找高亮在文本之下）。零 UI，测量/媒体/文案只经端口 |
| `scene/` | L4 设备无关自有类型与场景生成（Phase-12 M2c/M3）：几何/颜色/字体规格与度量/`Corners`/`IconName`/`DrawOp`（Text/Rect/Circle/Vector/Icon/Image/Math/Diagram/Clip）/`HitRegion`/`HitPayload`/`A11yNode`/`Scene`（含 `assets` 资产表与 `media_requests` 合并，`DrawOp` 只带 `AssetId`）；`build(laid, viewport, ui, localizer) -> Scene`；零 UI，场景生成把块外观/命中/无障碍一次映射 |
| `query/` | L4 纯查询（Phase-12 M2c）：命中/光标/选区矩形/选区文本/词与叶范围/链接·任务命中/块定位/交互块悬停/大纲 tops/跳转几何/命中区查询；几何自有类型、测量经 `TextEngine` |
| `ports.rs` | 端口 trait 与媒体句柄：`TextEngine`（`FontSpec`/`FontMetrics`）、`MediaProvider`（图片加载/错误文案、公式盒布局、Mermaid 布局）、`Localizer`（`text`/`text_with`）、`PaintBackend`、`MediaHandle`（场景资产表内部载体）；由 app 适配实现 |

说明：M2b/M2c/M3 中 TeX 解析/布局与 Mermaid 解析/布局引擎、图片解码/SVG/GIF/远程下载仍留 app 经 `MediaProvider` 端口调用（核心只做块族几何/占位/回退/媒体需求登记）；`MediaHandle` 只作为 `Scene.assets` 资产表内部载体，`DrawOp`/`HitRegion` 仅暴露 `AssetId`，由 app `PaintBackend`（`md_base::CpuiPaint`）还原绘制；`LaidBlock.media_requests → Scene.media_requests`，app `remote_wanted` 从核心结果派生。核心图像无障碍名统一 `image_a11y_name`（空 alt → 源 URL → `"image"`）。

## 迁移期门面

原 `crates/aimio-md` → 重导出 `aimio-markdown::parse`；原 `crates/aimio-richtext` → 重导出
`aimio-markdown::document`。迁移完成后旧门面由 `aimio-markdown` 内删除（ADR-0015）。

## 测试

```bash
cargo test -p aimio-markdown
```

- `tests/semantic_normalize.rs`：等价写法矩阵（样式/代码/键帽/上下标、链接/自动链接/标题、图片 6+ 写法/链接包图/徽标/表格单元/HTML 图片、对齐/换行/列表/表格/callout/frontmatter/脚注/公式/未知标签等 22 条）。
- `tests/typeset_flow.rs`：L3 独立端口测试（mock `TextEngine`/`MediaProvider`/`Localizer` 验证行内折行与模型映射、混合块族、缓存命中/宽度重排、窗口化离屏估算与滚动重排）。
- `tests/scene_query_flow.rs`：L4 独立端口测试（mock 端口验证 `Scene` 的 `DrawOp`/`HitRegion`/`A11yNode`/资产表 `AssetId` 与本地化、光标/选区/词叶查询、大纲/估算跳转/交互块悬停）。
- `tests/m3_image_pipeline.rs`：M3 媒体统一策略（图片来源/格式/尺寸轴/亮暗 `<picture>`；Markdown/HTML/链接包图等价几何；段落混合图片统一流/换行/占位；统一占位与空 alt 无障碍名；表格单元 Px/GFM 图片；`Scene.media_requests` 合并与缩放）。
- `tests/m4_edit_display.rs`：M4a 核心编辑显示态（`editing=true` 下 Math/HTML/Image 源码框+预览、远程与失败占位、frontmatter 折叠摘要与展开源码框、Mermaid 代码卡+图表预览/错误行；阅读态路径不变）。
- `tests/m4b_edit_layout.rs`：M4b 核心编辑排版/几何/场景（列表/任务/引用竖线/callout 高度/脚注/分隔线；代码卡 pill/复制按钮/行号与 copied 反馈失效；表格列宽/行等高/共享行顶/对齐/宽表横滚 offset clamp；源码框/图片占位↔Ready/Mermaid 预览/选区与查找高亮在文本下/场景资产可还原）。
- `tests/m4c_show_markup.rs`：M4c-1 显示 Markdown 标记（隐藏默认与模型文本不变；`Shown` 标题/行内样式/链接规范标记以次要色插入展示文本、`StyleSpan.model` 保留模型范围；光标/命中/行首尾/选区与查找高亮模型↔展示映射；开关切换缓存重排与关闭恢复）。
- `tests/dependency_guard.rs`：零 UI 依赖守卫（manifest 无 cpui/aimio-app、源码无 `cpui::`/`aimio_app`/`crate::preview|workspace|translate`、`semantic`/`render`/`typeset`/`scene`/`query`/`ports`/`edit` 不读 `crate::parse`、`edit` 禁读 AST 且所有下层禁引 `crate::edit`、`typeset` 禁读源形态 `RawHtml`/`OBJECT_CHAR`/`InlineObject`/`BlockKind`/`HtmlBlock`/`.runs`/`RichText`、`semantic` 不依赖上层、`parse`/`document` 单向下行），共 7 条；另以 `cargo tree -p aimio-markdown` 复核无 cpui/aimio-app 传递依赖。app 侧 `crates/aimio-app/tests/structure_guard.rs` 5 条守卫覆盖层只消费 `Scene`/`query`/`edit`、旧图片布局/`typeset::html` 与旧预览模块/回退符号不得回潮（M4c-2 删除 `base_reading.enabled`/旧 `preview` 渲染外壳）、以及编辑页 `richtext/` 只保留交互覆盖层（旧自算 layout/paint/几何模块与符号不得回潮，必须经核心 `EditLayout`/`edit::scene::build`/`edit::geometry`/`MediaProvider`）。
- crate 内单测：`render::{reading,typography,typography_tests,colors,highlight}`（clamp/规格/调色板/21 类语法色/词法高亮）、`semantic/html::{parse,build_tests}`（片段解析/构树随实现迁入）、`semantic::image`、`scene` 等。
- 原 `aimio-md`/`aimio-richtext` 单元与集成测试源码已迁入并在本 crate 运行；旧 crate 集成测试经门面保留全绿。

详见 `docs/design/specs/phase-12/01-md-backend-layering.md`、`02-syntax-coverage-matrix.md`、`m4c-report.md`、ADR-0015/0016。
