# aimio-markdown

Markdown 总后端（Phase-12 / ADR-0015）：零 UI、零 cpui、零 `aimio-app`。

## 模块

| 模块 | 职责 |
|---|---|
| `parse/` | CommonMark+GFM 解析 AST + 原文字节偏移 + 大纲 + 引用定义索引（依赖 `markdown`） |
| `document/` | `RichDoc` 文档模型、Markdown 往返/导入、编辑事务/撤销/结构编辑/搜索、`DocMeta`；`link::link_context` 为编辑页链接面板提供上下文查询（新建/已有链接回显/引用链接）；`activity::selection_activity` 供选区工具栏激活态；`convert::{can_convert_target, can_insert_block}` 为转换/插入菜单可用性规则（Phase-20 M2 起支持嵌套容器内局部转换/插入，`convert/nested.rs`）；`inline_rules::apply_input_assist` 为行内输入辅助（Phase-20 M1 / Q-199 / Q-200：定界符自动转换/智能标点/自动配对，单事务；`InputAssistHit.exit_marks` 让定界符转换后退出新格式，闭字符键入同类闭字符时跳过，`SmartRollback` 支持转换后紧接退格还原字面原文、空配对退格整对删除、Tab 跳出配对；`semantic::normalize_group(..., editing)` 与编辑态行内排版保留行尾空白让光标随空格前进）；`block_ops::{can_move_block, move_block, move_block_to, delete_block, block_markdown}` 为顶层块重排/删除事务与单块导出（Phase-20 M3，`Structure` 一步撤销、重排复用未改块原文切片）（零 UI） |
| `semantic/` | L1 语义归一（Phase-12 M1/M3）：`RichDoc + DocMeta → SemanticDoc`（块族/行内节点/链接/脚注/图片分类与媒体状态）与源位置投影 `source.rs`（`LayoutGroup`/`LayoutBlock`/`LayoutFamily` + `SourcedInline`/`InlineSource`）；`html/` 为唯一 HTML 解析/构树/`HtmlCache`（`parse.rs::TextNode` 解码实体时保留 raw 源片段，`tree::Piece.source` 供 HTML 表格单元格文字逐字映射整块 raw；`LayoutCell.image_tags` 带 HTML 表格图片 raw `<img>` 标签与偏移）；`html_bridge`/`inline_atoms`/`inline_build` 拆分为守 600 行 |
| `render/` | L2 渲染样式单一真源（Phase-12 M2a）：阅读偏好范围与阅读几何（`reading`：`ReadingGeometry`/`geometry`/`side_space` 在整块 pane 内左右对称分配，全宽/窄窗左右页边各 `PAGE_MARGIN_X = 38`（基础 24 + 滚动条 overlay 极限 12 + 保险 2 `SCROLLBAR_OVERLAY = 14`），不扣滚动条 / 不为滚动条单独让位）、排版规格（`typography`：`Typography`/`TYPOGRAPHY`/`from_reading`/`scaled`）、调色板（`colors`/`diagram`：`DocumentColors`/`SyntaxColors`/`DiagramColors`/`CalloutTone`，自有 `scene::Color`）、语法高亮词法/语言表（`highlight/`，迁自 app `preview/highlight`；语言表含 `MERMAID`/`LATEX`（十四轮，供源码框语法高亮）；`HighlightCache` 未命中时用最近一次结果做行级增量高亮：`incremental.rs` 只重算变化行并按行状态传播，编辑大代码块单行改动不重扫整块）；app 只做 cpui 颜色映射与 `ReadingStyle` 适配 |
| `typeset/` | L3 排版核心（Phase-12 M2b/M3/M4a）：唯一 `InlineFlow`/`BlockFlow` 与各块族（段落/标题/列表/表格/代码/公式/图表/HTML 展开/图片/frontmatter/脚注/引用/callout/源码回退）、块级缓存/局部重排/窗口化/离屏估算/横向滚动裁剪；消费 L1 `FlatInline`（`inline_flat.rs`）与 `LayoutGroup`，统一段落/HTML 图片流（`layout_flow.rs`/`images.rs`）、块图与 `LayoutTable{from_html}`（`blocks_table.rs`/`table_width.rs`）；`wrap` UAX#14 折行；代码块单行未折行走快路径（分片宽度复用、免二次 shaping 与 `push_inline` 克隆）；编辑态空段落补零宽锚点行（`blocks::layout_empty_paragraph`，可落光标且不被 `normalize_caret` 拉回文首）；`editing=true` 公式/Mermaid 保留源码+预览，纯文本 HTML 显示源码框（含图片 HTML 保持图片预览）、frontmatter 展开为摘要行+源码框（`source_box.rs::layout_editable_source`；其余块族走阅读唯一排版）；表格复制图标（纯图标）统一贴表格右缘放在表右上边外（`blocks_table.rs`：24 宽占右侧 38 页边的内侧 24，外侧 14 留给滚动条 overlay 与保险；HTML 表块级源码钮在 `media_card.rs` 同列正下方堆叠），HTML 表格单元格图片带可编辑 `<img>` 标签源码槽、单元格文字 `PlacePath::Text` 逐字映射整块 raw（`LaidLine.html_table`，`source_card || html_table` 行可落光标；`<br>` 合成空格占 `SourcePiece { offset: None }`、`push_text` 补缺额保 text/source 等长，`layout_flow` 对 `html_table` 跨行 span 逐段覆盖判断）；`LaidDoc::chrome_overhang(column)` 给出块级 chrome 右缘超出内容列的最大值（app 编辑/阅读按 `min(side_space)` 扩宽绘制画布，表外图标不被列宽 canvas 裁剪）；入口 `LayoutCache::layout(doc, &LayoutEnv, viewport, &UiState)`；零 UI，测量/媒体/文案只经端口；`LaidBlock.media_requests` 输出未就绪/失败媒体需求；行内公式/图片 `Item` 携带 `anchor: Option<DocPos>`（源 `InlineSource::Anchor`，块级/HTML/表格为 `None`） |
| `scene/` | L4 设备无关自有类型与场景生成（Phase-12 M2c/M3）：几何/颜色/字体规格与度量/`Corners`/`IconName`/`DrawOp`（Text/Rect/Circle/Vector/Icon/Image/Math/Diagram/Clip）/`HitRegion`/`HitPayload`/`A11yNode`/`Scene`（含 `assets` 资产表与 `media_requests` 合并，`DrawOp` 只带 `AssetId`）；`build(laid, viewport, ui, localizer) -> Scene`；零 UI，场景生成把块外观/命中/无障碍一次映射；带锚点的行内公式/图片占位生成 `HitPayload::InlineObject { pos }`，图片 `ImageLightbox` 携带 `anchor`（编辑页对象命中） |
| `query/` | L4 纯查询（Phase-12 M2c/M4d）：`mod.rs` 命中/光标/选区矩形/选区文本/词与叶范围/链接·任务命中/块定位/交互块悬停/大纲 tops/跳转几何/命中区查询；`caret.rs` 编辑光标查询（可编辑判定/选区范围/点击命中/左右上下/Home/End/导航/光标框，只消费 `RichDoc` + `LaidDoc` 几何，不排版）；几何自有类型、测量经 `TextEngine` |
| `ports.rs` | 端口 trait 与媒体句柄：`TextEngine`（`FontSpec`/`FontMetrics`）、`MediaProvider`（图片加载/错误文案、公式盒布局、Mermaid 布局）、`Localizer`（`text`/`text_with`）、`PaintBackend`、`MediaHandle`（场景资产表内部载体）；由 app 适配实现 |

Phase-28 起 `media::image::viewer` 提供图片只读查看的纯几何（`MIN_SCALE`/`MAX_SCALE`/`FIT_MARGIN`、`fit_scale`/`clamp_scale`/`wheel_scale`/`zoom_around`/`clamp_pan`/`image_rect`，含单测），零 UI。

说明：M2b/M2c/M3 中 TeX 解析/布局与 Mermaid 解析/布局引擎、图片解码/SVG/GIF/远程下载仍留 app 经 `MediaProvider` 端口调用（核心只做块族几何/占位/回退/媒体需求登记）；`MediaHandle` 只作为 `Scene.assets` 资产表内部载体，`DrawOp`/`HitRegion` 仅暴露 `AssetId`，由 app `PaintBackend`（`md_base::CpuiPaint`）还原绘制；`LaidBlock.media_requests → Scene.media_requests`，app `remote_wanted` 从核心结果派生。核心图像无障碍名统一 `image_a11y_name`（空 alt → 源 URL → `"image"`）。

## 迁移期门面（已退役）

原 `crates/aimio-md` / `crates/aimio-richtext` 迁移期门面已迁入本 crate 的 `parse`/`document` 并删除；
调用方统一使用 `aimio_markdown::{parse, document}`（`dependency_guard` 固化两目录不得重建）。

## 测试

```bash
cargo test -p aimio-markdown
```

- `tests/semantic_normalize.rs`：等价写法矩阵（样式/代码/键帽/上下标、链接/自动链接/标题、图片 6+ 写法/链接包图/徽标/表格单元/HTML 图片、对齐/换行/列表/表格/callout/frontmatter/脚注/公式/未知标签等 22 条）。
- `tests/typeset_flow.rs`：L3 独立端口测试（mock `TextEngine`/`MediaProvider`/`Localizer` 验证行内折行与模型映射、混合块族、缓存命中/宽度重排、窗口化离屏估算与滚动重排）。
- `tests/scene_query_flow.rs`：L4 独立端口测试（mock 端口验证 `Scene` 的 `DrawOp`/`HitRegion`/`A11yNode`/资产表 `AssetId` 与本地化、光标/选区/词叶查询、大纲/估算跳转/交互块悬停）。
- `tests/m3_image_pipeline.rs`：M3 媒体统一策略（图片来源/格式/尺寸轴/亮暗 `<picture>`；Markdown/HTML/链接包图等价几何；段落混合图片统一流/换行/占位；统一占位与空 alt 无障碍名；表格单元 Px/GFM 图片；`Scene.media_requests` 合并与缩放）。
- `tests/m1b_inline_hits.rs`：M1b 行内对象锚点与 `Scene.hits`（公式/行内图片/引用图占位/独占图片块无锚点/表格与块公式不产生对象命中）、`link_context` 新建/回显/引用/拒绝分支、`RichEditor::set_inline_math` 一步撤销。
- `tests/m1c_menu_state.rs`：M1c 选区格式/链接活动态（全选/混合/跨叶/对象与空白忽略）与块转换/插入可用性查询。
- `tests/m2_code_table.rs`：M2a 代码块/表格作用域与操作命中、空单元格 `Anchor` 占位与表格导航事务、横向滚动平移查询几何。
- `tests/m2_containers.rs`：M2b callout 头部命中/正文与头事务、frontmatter 展开源码框与空源拒绝、纯文本 HTML 源码框编辑、含图片 HTML 保持预览且不可编辑、脚注正文编辑。
- `tests/m3_editing_flow.rs`：M3 空段落编辑态锚点行（caret/normalize/hit/阅读态无锚点）与代码块单行快路径（行盒/文本项/叶框/超宽折行回退）。
- `tests/phase20_input_assist.rs`：Phase-20 M1 行内输入辅助（定界符转换/智能标点/自动配对、边界与代码块排除、整组撤销与 `type_text` 原语义）；Q-199/Q-200 退出与回退（转换后退出格式与嵌套保留外层、闭字符跳过、Tab 跳出配对、空配对整对删除、转换后紧接退格还原字面）。`tests/editing_trailing_space.rs`：编辑态行尾空白（段落/代码块/表格/源码框/行内公式/软折行光标随空格前进，阅读态不计宽）。
- `tests/phase20_m2.rs`：Phase-20 M2 嵌套容器内转换/插入矩阵（列表/引用/callout/脚注、控目标保留、嵌套表格拒绝）与 Definition 编辑态源码框（阅读隐藏、源码事务、空源拒绝）。
- `tests/phase20_m3.rs`：Phase-20 M3 顶层块移动/删除/复制 Markdown（上下与跨多块重排、边界、选区随块与跨块折叠、删除邻块起点/空文档撤销、单块导出与嵌套拒绝、重排字节保真）。
- `tests/m4_edit_display.rs`：M4d 编辑显示态（`editing=true` 下 Math/Mermaid 保留源码+预览，M2b 起 HTML 为源码框、frontmatter 展开为源码框；图片与阅读一致；`query::caret` 可编辑范围/基础导航/选区范围）。
- `tests/dependency_guard.rs`：零 UI 依赖守卫（manifest 无 cpui/aimio-app、源码无 `cpui::`/`aimio_app`/`crate::preview|workspace|translate`、`semantic`/`render`/`typeset`/`scene`/`query`/`ports` 不读 `crate::parse`、`typeset` 禁读源形态 `RawHtml`/`OBJECT_CHAR`/`InlineObject`/`BlockKind`/`HtmlBlock`/`.runs`/`RichText`、`semantic` 不依赖上层、`parse`/`document` 单向下行），共 6 条；另以 `cargo tree -p aimio-markdown` 复核无 cpui/aimio-app 传递依赖。app 侧 `crates/aimio-app/tests/structure_guard.rs` 5 条守卫覆盖层只消费 `Scene`/`query`、旧图片布局/`typeset::html` 与旧预览模块/回退符号不得回潮（M4c-2）、以及编辑页 `richtext/` 只保留编辑覆盖层（M4d 删除核心 `edit/` 与旧自算 layout/paint/几何模块；`richtext` 必须经 `md_base::scene`/`paint_ops`/`paint_media`/`query`，禁止 `EditLayout`/`DisplayBlock`/自造排版符号与 `source_box` 非 Math/Mermaid 源码框回潮）。
- crate 内单测：`render::{reading,typography,typography_tests,colors,highlight}`（clamp/规格/调色板/21 类语法色/词法高亮；`highlight::incremental` 增量与全量逐行等价、变更行/跨行状态传播/增删行/语言切换）、`semantic/html::{parse,build_tests}`（片段解析/构树随实现迁入）、`semantic::image`、`scene` 等。
- 原 `aimio-md`/`aimio-richtext` 单元与集成测试源码已迁入并在本 crate 运行；原门面 `tests/*.rs` 已改经 `aimio_markdown::{parse,document}` 入口迁入。

详见 `docs/design/specs/phase-12/01-md-backend-layering.md`、`02-syntax-coverage-matrix.md`、`m4c-report.md`、`m4d-report.md`、ADR-0015/0016/0017。
