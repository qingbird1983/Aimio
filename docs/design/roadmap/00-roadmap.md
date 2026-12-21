# 路线图：总览

- 状态：维护中（唯一进度看板）
- 日期：2026-12-21
- 关联：[ADR 索引](../adr/README.md) · [standards/08](../standards/08-ai-collaboration.md) · [CHANGELOG](../../../CHANGELOG.md)
- 何时读：接手工作、领任务、查待办 / 轻量决策 / 活跃风险时——本表是唯一进度看板

## 看板规则（防流水账，2026-12-15 立规）

1. **看板只回答两件事**：要实现什么 + 完成情况（结论 / 去向）。不记实现过程、文件或函数清单、
   参数与数值细节、命令输出、截图、逐项自测与验收复盘。
2. **流水账唯一去处**：`CHANGELOG.md`（用户可见进展）；过程交接在 `.agents/CONTEXT.md`；
   设计/实测证据在 `docs/design/specs/` 与 git 历史。看板不复制它们。
3. **已完成项一句话**：保留日期与关键遗留去向；细节不复述。
4. **状态取值**：`未开始` / `进行中` / `✅ 完成(日期 + 一句结论)` /
   `❌ 未过验收(原因 + 去向)` / `⏳ 顺延(触发条件)` / `🚫 不做(理由)`。
5. **Backlog 按状态分类**：未实现 / 部分实现 / 顺延·阻塞 / 不做；每条只写「要做什么 + 现状/触发
   条件」；实现完成即移出 backlog（转任务看板一行结论或 CHANGELOG）。

## 1. 任务看板

### 1.1 当前里程碑（`v0.1.0` / Unreleased）

**进行中**

| 范围 | 要实现什么 | 状态 / 一句话结论 |
|---|---|---|
| Phase-12 统一 Markdown 排版基座 | 解析/渲染/排版唯一基座；阅读、翻译回填、编辑、缩略图卡片只做基座上的覆盖层，整页全块编辑态，彻底消除两套排版漂移 | 进行中（2026-12-20；核心 M0~M4 ✅ 2026-12-21；M4d 所有者验收通过 2026-12-21 并构建安装版 `dist/aimio-md-0.1.0-setup.exe`（0.1.0 未升）；待 P1~P4 排期）：W0 审计/基线/探针通过（[审计](../specs/phase-12/w0-audit.md)）；W1 内核+影子对比（高度/top 全绿、性能达标）+绘制/交互环节迁入已入库（[W1 记录](../specs/phase-12/w1-kernel.md)）；W2 阅读页切换基座完成（双路径截图门禁 ≤10px 已知边界、覆盖层行为/横滚/远程图/无障碍回归与集成兼容通过，[W2 记录](../specs/phase-12/w2-reading.md)）；W3 翻译视图与缩略图卡片切换基座完成（对照/仅译文逐行 `RichDoc→LaidDoc` + 阅读覆盖层、双路径截图门禁与交互回归通过；缩略图走同一 `LayoutCache`/`paint_doc` + 静态图片层/无障碍叶、双路径截图门禁通过；补齐链接 hover 下划线/胶囊逐按钮 hover 底色；[W3 记录](../specs/phase-12/w3-translate-thumb.md)）；2026-12-21 架构修订（先设计后改）：所有者确认 Markdown 后端收归总分组/总后端 crate `aimio-markdown`（内含 `parse` 原 `aimio-md`、`document` 原 `aimio-richtext` 及 semantic/render/media/typeset/scene 类）+ 分层/分类覆盖，app 内其它可独立后端盘点见 [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md)；见 [ADR-0015](../adr/ADR-0015-independent-markdown-core.md) / [后端分层设计](../specs/phase-12/01-md-backend-layering.md) / [语法覆盖矩阵](../specs/phase-12/02-syntax-coverage-matrix.md)（M0 2026-12-21 所有者评审通过；**M1 ✅ 完成**：新增 `crates/aimio-markdown/` 骨架，`parse/`（原 aimio-md）与 `document/`（原 aimio-richtext）全量迁入、旧 crate 改重导出门面，L1 `semantic/` 语义归一（块族/行内节点/等价写法/HTML 纯解析/图片分类与媒体状态）、`scene/` 自有几何与场景类型、`ports.rs` 端口 trait、依赖守卫与 22 条等价矩阵测试；app/translate 未改、旧测试全过、零用户行为变化；记录见 [01 §10](../specs/phase-12/01-md-backend-layering.md)）；**M2 进行中（拆三子批，见 [01 §11](../specs/phase-12/01-md-backend-layering.md)）：M2a ✅ 2026-12-21 完成**——L2 阅读偏好范围/排版规格/调色板/语法高亮词法迁 `aimio-markdown::render` 单一真源（自有 `scene::Color`），app `preview/{typography,document_theme,diagram_theme,highlight}` 仅做 cpui 映射/门面，`CalloutKind` 统一；双路径截图/行为/性能门禁全过、核心零 cpui/零 app；**M2b ✅ 2026-12-21 完成**：L3 唯一 `InlineFlow`/`BlockFlow`/各块族/缓存/窗口化迁 `aimio-markdown::typeset`（`wrap_styled`/HTML 解析构树/表格列宽等纯函数一并迁入，旧预览重导出），`TextEngine`/`MediaProvider`（图片解码/TeX/Mermaid 布局）/`Localizer` 端口适配，`md_base` 变薄门面（7 文件）；核心依赖仅 `markdown`+纯 Unicode 两包、双路径截图零差异、shadow 0 mismatch、性能同量级（记录见 [01 §11](../specs/phase-12/01-md-backend-layering.md)）；**M2c ✅ 2026-12-21 完成**：L4 `scene::build`（`DrawOp`/`HitRegion`/`A11yNode`+场景资产表 `AssetId`）与 `query/` 迁核心，app `PaintBackend`（`CpuiPaint`）统一绘制含图片/GIF/SVG 元素，阅读/译文/缩略覆盖层消费 `Scene`/`query`，删除 `md_base/query.rs`/`reading_base/image_layer.rs`/`preview/md_image/item_static.rs`，app `tests/structure_guard.rs` 固化；核心依赖不变、三组双路径截图/交互/shadow 0 mismatch 全过（记录见 [01 §11](../specs/phase-12/01-md-backend-layering.md)）。**M3 ✅ 2026-12-21 完成**：删除 `layout_paragraph_with_images`/`layout_mixed_paragraph`/`layout_html`/`typeset::html` 独立入口，L3 改消费 L1 `FlatInline`/`LayoutGroup` 投影并只剩唯一段落/HTML 图片流/块图/统一表格策略；`semantic::html` 唯一解析/`HtmlCache`；`LaidBlock.media_requests → Scene.media_requests`、app `remote_wanted` 派生；空 alt 图片无障碍名统一；核心 `m3_image_pipeline` 6 条 + app `readme_badges` 1 条（ArcMD/cc-haha 离线夹具）+ 守卫 8+3 条；截图/shadow 0 mismatch/perf/check-size/check-secrets 全绿。**M4a ✅ 2026-12-21**：核心 `editing=true` 编辑显示态源码框 + 预览（Math/HTML/Image/Frontmatter 折叠与展开/Mermaid 代码卡，`semantic/source.rs::LayoutBlock.edit_source`、`typeset/source_box.rs`、`semantic::html::preview_text`、`scene::IconName::ChevronUp`、核心 `m4_edit_display` 6 条；app 编辑路径未改、行为不变）；**M4b ✅ 2026-12-21**：核心顶层 `edit/`（展示投影/叶布局与绘制项/表格与几何盒/图片视觉/`scene::build`，零 UI 经端口）承载唯一编辑排版；app `richtext/` 删 14 个自算模块（约 3,974 行）改消费核心 `EditLayout`/`edit::scene::build`，只保留交互覆盖层/媒体适配/几何薄适配，app 结构守卫扩至 4 条，核心 `m4b_edit_layout` 4 条 + app `richtext::` 61 条 + 全量测试/截图/shadow/性能/fmt/clippy/check-size/check-secrets 全绿。**M4c-1 ✅ 2026-12-21**：显示 Markdown 标记开关（`Config.show_markup` 默认关 + 设置›外观/i18n + 核心 `edit::markup` 标题前缀与行内样式/链接规范标记以次要色插入 `BlockLayout.display_text`，`StyleSpan.model` 与展示范围分离，光标/命中/行尾/选区/查找高亮按模型偏移映射，缓存键 `mark_visibility`；阅读/翻译/缩略图固定隐藏；核心 `m4c_show_markup` 3 条 + app 设置/编辑端 3 条，全量测试/截图门禁/perf 全绿）。**M4c-2 ✅ 2026-12-21**：旧预览回退清理（W5）与守卫固化（删 `base_reading.enabled`/旧 `preview/{md_view,md_window,md_extra,md_inline,md_list,table,callout,code,html,inline_text}` 与旧 `math/inline*`/`shadow_tests`/`tests_baseline`，阅读/译文/缩略入口无条件走基座，`preview/` 只留共享支撑；app `structure_guard` 5 条 + 核心 `dependency_guard` 7 条；全量门禁全绿；[M4c 阶段报告](../specs/phase-12/m4c-report.md)）。另按 [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md)「app 零纯逻辑、所有 UI 无关能力归后端分组并暴露入口」与 [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md) 逐域下沉其它后端（P1 `aimio-workspace`、P2 `aimio-editor`、P3 扩展现有 translate/config/update、P4 `aimio-gallery`/`aimio-platform`）；[合同](../plans/phase-12-unified-markdown-base.md) / [设计稿](../specs/phase-12/00-unified-markdown-base.md) / [ADR-0014](../adr/ADR-0014-unified-markdown-base.md)（部分被取代） / [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) **M4d 修订 ✅ 2026-12-21**：编辑显示层统一基座（[ADR-0017](../adr/ADR-0017-editor-display-uses-base.md)）：删除核心 `edit/` 与 app `richtext/` 自造排版/绘制/场景/几何；编辑页与预览共用 `typeset`/`scene`/`md_base::paint_ops`/`paint_media`（图片/网络图/徽标按预览渲染，不再隐藏成源码）；仅公式/Mermaid 保留源码+渲染同显；第一轮基础文本类编辑 + 公式图表源码框，属性块只读后期重设计；核心 `query::caret` 可编辑判定/导航；见 [M4d 报告](../specs/phase-12/m4d-report.md)。 |
| Phase-8 侧栏分组与右栏强绑定 | 主页/资料库内置分组、自研侧栏树、分组↔右栏强绑定与入口显隐 | 进行中（2026-12-17 首切片已由所有者验收通过；剩余布局视觉精修、50k 性能实测、阶段报告，待所有者安排；只读模式与权限门禁按裁决延后至知识库阶段；[方案](../plans/phase-8-sidebar-sections.md) / [设计稿](../specs/phase-8/00-sidebar-sections.md) / [ADR-0010](../adr/ADR-0010-sidebar-sections-and-custom-tree.md)） |
| Phase-13 统一基座上的编辑页体验回归 | 在基座 `typeset`/`scene`/`query` 上恢复 M4d 移除的编辑能力并重设计属性块编辑（不造第二套排版） | 进行中（2026-12-21 所有者确认开工；[方案](../plans/phase-13-editor-experience-restore.md) / [设计稿](../specs/phase-13/00-editor-experience.md)；Q-172、M1a/Q-173、M1b/Q-174、M1c/Q-175 已验收（安装版已重建）；M2 属性块编辑重设计：[01 设计稿](../specs/phase-13/01-attribute-block-editing.md)，Q-176/M2a 已验收（安装版已重建）；Q-177/M2b 已验收（安装版按所有者要求暂未重建）；图片类编辑暂全部跳过，Q-178/M2c 暂缓另开版；M3 细节与回归进行中） |
| Q-173 M1a 显示 Markdown 标记开关 + 编辑页查找/替换 | 核心行内合成标记（`MarkVisibility::Shown`，Synthetic 标记与偏移映射）+ 设置开关；编辑页查找/替换（复用模型 search 与共享查找条、高亮、跳转滚动、替换当前/全部一步撤销） | ✅ 2026-12-21 所有者验收通过：核心 `m1a_show_markup` 2 条 + app `richtext::tests::m1a` 4 条 + 设置开关 1 条；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,053,596 B，0.1.0 未升）；边界见 [设计稿 §2.1](../specs/phase-13/00-editor-experience.md) |
| Q-172 编辑页两个基础问题修复 | IME 预编辑在基座排版中临时占位（光标后文字/折行随预编辑让位）；预览↔编辑切换按视口顶内容锚点恢复滚动位置（不跳回文首） | ✅ 2026-12-21 所有者验收通过：`richtext::tests::regressions` 2 条回归；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,053,596 B，0.1.0 未升）；经验见 [P-054](../../../.agents/pitfalls/P-054-editor-preedit-and-mode-scroll-anchor.md) |
| Q-174 M1b 链接面板与行内对象浮层 | 编辑页 `Ctrl+K` 链接面板（新建/回显/修改/移除/引用转内联/拒绝）；行内公式、图片/引用图就地编辑浮层（基座 `Scene.hits` 锚点 + `query` 几何定位，经 `RichEditor` 事务） | ✅ 2026-12-21 所有者验收通过：核心 `m1b_inline_hits` 3 条 + app `richtext::tests::m1b` 3 条；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,085,526 B，0.1.0 未升）；边界见 [设计稿 §3](../specs/phase-13/00-editor-experience.md) |
| Q-176 M2a 属性块编辑：代码块 + 表格 | 统一编辑页交互态（UiState/悬停/复制反馈/横滚）；代码块全量编辑/输入结构规则/语言胶囊+复制+折行操作；表格单元格编辑（含空单元格占位锚点）/Tab·Enter·上下同列/硬换行/不跨格退格/右键行列·对齐/宽表横滚 | ✅ 2026-12-22 所有者验收通过：核心 `m2_code_table` 3 条 + app `richtext::tests::m2a` 3 条；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,138,566 B，0.1.0 未升，对应 `8d4dc93`）；记录与边界见 [设计稿 §4](../specs/phase-13/01-attribute-block-editing.md) |
| Q-177 M2b 属性块编辑：callout/源块 | callout 类型与标题面板 + 正文编辑；frontmatter 折叠摘要↔展开源码框；HTML/Raw 源码框编辑（含图 HTML 保持图片预览、不开放编辑）；脚注正文编辑 | ✅ 2026-12-22 所有者验收通过：核心 `m2_containers` 3 条 + app `richtext::tests::m2b` 3 条；提交 `37f7bf6` + 图片保持预览修复 `abacd8d`；图片类编辑暂全部跳过（Q-178 暂缓另开版）；安装版按所有者要求暂未重建；记录与边界见 [设计稿 §4.3](../specs/phase-13/01-attribute-block-editing.md) |
| Q-179 M3 交互细节与回归 | 块输入规则/跨叶格式与 pending/Markdown·纯文本·源码框剪贴板 Harness 回归；悬停操作胶囊与无障碍名/复制反馈超时复核；性能（200KB/1MB）与亮暗编辑页对照 | 实现完成，待所有者验收（2026-12-22：核心 `m3_editing_flow` 2 条 + app `richtext::tests::m3` 3 条；顺带修空段落编辑态锚点行、大代码块编辑重排优化 `wysiwyg_code` type p95 30.48→12.89ms；记录见 [设计稿 §6.3](../specs/phase-13/00-editor-experience.md)） |
| Q-178 M2c 属性块编辑：图片类（暂缓 · 另开版） | 所有者 2026-12-22：图片类编辑（本地/网络、Markdown 独占与 HTML 图片）暂全部跳过，编辑页保持原图片渲染不退化源码；单独实现要求后期另开版（原草案见 [设计稿 §3.4](../specs/phase-13/01-attribute-block-editing.md)） | 暂缓，另开版排期 |
| Q-175 M1c 选区浮动工具栏 / 右键菜单 / 斜杠命令 | 三套入口共用命令层：选区工具栏（五项格式 + 链接 + 块转换下拉、激活态/翻转/不夺焦）；右键菜单（编辑/格式/链接/转换为·插入/代码语言与复制/对象编辑）；斜杠 `/` 命令（过滤/键盘/清理一步事务） | ✅ 2026-12-22 所有者验收通过：核心 `m1c_menu_state` 2 条 + app `richtext::tests::m1c` 3 条；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,127,530 B，0.1.0 未升）；记录与边界见 [设计稿 §4](../specs/phase-13/00-editor-experience.md) |
| Q-164 修复审计 25 | ✅ 2026-12-19 验收通过：审计 25 全部 15 项修复并补回归测试（隐藏编辑页快捷键门控、跨叶选区、嵌套块 ID/API、剪贴板对象与空行、GFM 自动链接、表格单元格多行粘贴拒绝、源码尾随换行、图片视口加载与缓存、大代码块 span 性能与 perf 基准、选区翻译门控、扫描移除工作区、图片题注折行、Lean、README）；验收后重建安装版（0.1.0 未升）；[调研](../research/25-ponytail-audit-2026-12-19.md) |

**已完成 / 已验收**（一句话结论；细节见 CHANGELOG、设计稿与 git 历史）

| 范围 | 状态 / 一句话结论 |
|---|---|
| Q-171 修复审计 27 | ✅ 2026-12-21 所有者验收通过：20 条修复 18 条并补回归（Must 4 + Should 10 + Nice 4；⑱ math 行内 CJK Tok 合并与审计修法折行冲突转 backlog；⑳ 中门面退役依赖项随退役批次收）；fuzz 新算子另修 3 个确定性失真（outdent 子列表/转换/粘贴产物与相邻列表合并）；时间种子 fuzz 转 `#[ignore]` 探测器，「空行 + 缩进子列表」roundtrip 长尾登记 backlog；门禁 test 865 + clippy/fmt/size/secrets/selfcheck 全绿；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,036,313 B，0.1.0 未升）；[调研](../research/27-ponytail-audit-2026-12-21.md) |
| Q-170 cpui 0.4.3 升级 | ✅ 2026-12-21 所有者实机验收通过（未发现差异）：`third_party/cpui/` 快照 0.4.0→0.4.3（0 本地补丁），同步 `Cargo.lock`/来源与依赖登记，全门禁 + 9 页离屏自检通过；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,034,598 B，0.1.0 未升）；[调研](../research/26-cpui-0.4.3-upgrade-evaluation.md) |
| Q-169 窗口缩放宫格内存累积修复 | ✅ 2026-12-21 所有者验收通过：`LayoutCache` 在宽度/缩放变化时清理旧宽度块缓存、公式/图表布局与本地图片解码缓存（远端图保留）；缩放峰值 871 MB → 17.8 MB；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,006,318 B，0.1.0 未升） |
| Q-168 窗口控制悬停滞后修复 | ✅ 2026-12-21 所有者验收通过：新增 `hover_shown`/`hover_commit`（悬停变化请求补帧），修复窗口最小/最大/关闭及同类自绘悬停错位/停留；回归 `tests/window_controls.rs` |
| Q-167 宫格布局过渡阻尼/刚度调整 | ✅ 2026-12-21 所有者验收通过：布局过渡参数由 `k=300/c=40` 先调 `c=30`，再整体提速一倍 `k=1200/c=60`（`ui/motion/layout.rs::LayoutSpec`，阻尼比不变；k 是刚度，时间尺度 ∝ 1/√k） |
| Q-166 宫格内存归还与峰值收敛 | ✅ 2026-12-21 所有者验收通过（回主页内存降到启动主页状态）：`ThumbDoc` 去重复源码/AST + 缩略预算估算校准；离开宫格 2.5s 后一次性回收 Windows 工作集（不改 `third_party/cpui`）；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,006,683 B，0.1.0 未升）；[方案](../plans/q-166-gallery-memory-release.md) |
| Q-165 图片 / 徽标识别与圆角 | ✅ 2026-12-20 所有者验收通过：远程图 URL 编码（emoji 徽章 400）、SVG rgba/8 位 hex/圆角 rect/未知色不整图失败、预览与编辑页矢量图圆角、HTML 表格单元格图片（px/% 宽、列宽份额与下限）、滚动图片解码宽度稳定（两遍 pass 同 key，不再反复加载中）；验收后重建安装版（0.1.0 未升）；遗留 `<image>` 内嵌 logo 留待后续示例适配 |
| Phase-11 所见即所得编辑器完善（写作闭环 + 交互体验） | ✅ 2026-12-20 所有者验收通过（W0~W5）：结构编辑/块转换/输入规则/pending/查找替换/页面查找条/选区浮动工具栏/斜杠菜单/宽表横向滚动与同列方向键/单元格 `<br>`/Markdown·TSV 剪贴板/公式浮层/图片与引用图面板/代码块 pill·复制/callout 面板/ frontmatter 展开源码框/自绘 chrome 可访问按钮；`aimio-app` lib 421 passed，`xtask selfcheck --perf --shots` 全 PASS；200KB steady/scroll/type p95 1.56/3.90/9.98ms（预算内，略高于 Phase-10 基线已在报告登记），1MB heavy 打开 2.26s/滚动 21.2ms；亮暗截图与无障碍复核完成；验收后构建 `dist/aimio-md-0.1.0-setup.exe`（7,213,816 B，0.1.0 未升）；[阶段报告](../specs/phase-11/report.md) / [方案](../plans/phase-11-wysiwyg-writing-flow.md) / [设计稿](../specs/phase-11/00-wysiwyg-writing-flow.md) |
| Phase-10 所见即所得编辑器 | ✅ 2026-12-19 所有者验收通过（W0~W7）：富文档模型与 Markdown 往返编解码、锁/编辑两态、编辑页逐块排版对齐预览（表格智能列宽/块间距/行盒基线/同源折行）、图片源码框+预览、行内 `<kbd>/<sub>/<sup>` 键帽上下标；200KB 稳态 p95 1.41ms/滚动 2.55ms/输入 9.23ms；已知边界与 A5/A6 顺延见 [报告](../specs/phase-10/report.md)；[方案](../plans/phase-10-wysiwyg-editor.md) / [设计稿](../specs/phase-10/00-wysiwyg-editor.md) / [ADR-0013](../adr/ADR-0013-rich-document-model-wysiwyg.md) |
| Q-162 顶栏/视图模式冻结口径与分隔线 | ✅ 2026-12-18 验收通过：分栏/源码冻结页宽四档、源码冻结翻译按钮与快捷键、查找/替换快捷键按编辑器可见门控；源码/分栏顶栏底发丝线（预览不加）；验收后重建安装版（0.1.0 未升） |
| Q-163 修复审计 23 | ✅ 2026-12-18 验收通过：审计 23 全部 13 项修复并补回归测试（图片缓存同帧多图/远程超预算、大小写路径迁移、扫描深度上限、行内文本选区、首帧规范化零 IO、宫格任务预算无 stat、Mermaid 节点上限、重定向解析、菜单撤销重做跟随、Lean 清理）；验收后重建安装版（0.1.0 未升）；[调研](../research/23-ponytail-audit-2026-12-18.md) |
| Q-161 cpui 官方优先对齐 + 自研收敛 | ✅ 2026-12-18 验收通过：W2 文件对话框 `rfd` + W3 部分、P1~P5 全部落地（NavRow/Segmented、自绘按钮与图标、应用层菜单、行内富文本、编辑器共享命令与右键菜单）；快照补丁归零、合入本地 `main`；W3 剩余与 W4/W5 未启动，按需另立；[调研](../research/22-cpui-official-alignment.md) / [方案](../plans/q-161-cpui-official-alignment.md) / [系统方案](../plans/q-161-ui-core-and-self-built-controls.md) / [ADR-0012](../adr/ADR-0012-file-dialogs-via-rfd.md) |
| Q-160 cpui 0.4.0 升级验证 | ✅ 2026-12-18 合入本地 `main`（未推送）：`third_party/cpui` 0.4.0 与 crates.io 逐文件一致（0 补丁）；[调研](../research/21-cpui-0.4-upgrade-evaluation.md) / [快照来源](../../../third_party/cpui/AIMIO-MD-SNAPSHOT.md) |
| Q-159 审计 20 修复 | ✅ 2026-12-18 验收通过：20 项全修并补齐回归测试；[调研](../research/20-ponytail-audit-2026-12-18.md) |
| Phase-9 自研源码编辑器 | ✅ 2026-12-18 验收通过（W0~W4）；[报告](../specs/phase-9/report.md) / [方案](../plans/phase-9-source-editor.md) / [ADR-0011](../adr/ADR-0011-self-built-source-editor.md) |
| Q-158 模型目录懒加载 + 缩略图按目录按需加载 | ✅ 2026-12-18 验收通过（内存显著下降）；[方案](../plans/q-158-gallery-thumb-on-demand.md) |
| Q-157 顶栏移除重复「添加文件夹」按钮 | ✅ 2026-12-18 验收通过（入口仅在侧栏「资料库」行尾 `+`） |
| Q-156 设置页「显示」分区与格式筛选 | ✅ 2026-12-18 验收通过；[方案](../plans/q-156-section-display-filter.md) |
| Q-155 首个可安装版本、`.md` 关联与外部打开 | ✅ 2026-12-18 验收通过；[方案](../plans/q-155-installer-and-external-open.md) |
| Q-154 图片按显示尺寸解码与缓存释放 | ✅ 2026-12-17 验收通过；[调研](../research/19-memory-image-audit-2026-12-17.md) / [方案](../plans/q-154-image-memory.md) |
| Q-142~Q-153 渲染 / 交互 / 审计批次 | ✅ 2026-12-16~17 逐项验收或完成：Mermaid 正交圆角连线、脚注/任务框/高亮/列表标记、页面转场、缩略图运行时与预取、审计 16/18 与 Lean、AI 自测体系 |
| Phase-7 宫格卡片矢量缩略图 | ✅ 2026-12-16 验收通过；[报告](../specs/phase-7/report.md) / [方案](../plans/phase-7-gallery-vector-thumbnails.md) / [ADR-0009](../adr/ADR-0009-gallery-vector-thumbnails.md) |
| Phase-6 Markdown 阅读体验精修 | ✅ 2026-12-16 验收通过（W0~W5 + A1~A8）；[报告](../specs/phase-6/report.md) |
| Phase-5 i18n 与主题官方机制对齐 | ✅ 2026-12-16 验收通过；[报告](../specs/phase-5/report.md) |
| Phase-4 阅读区布局与滚动体系 | ✅ 2026-12-16 验收通过（滚轮滑行手感顺延，见 §3.3） |
| Q-122~Q-141 审计 15 修复 | ✅ 2026-12-16 20 项全修 |
| Q-118~Q-121 审计 13 修复 | ✅ 2026-12-15 四批全修（高亮语言表死变体由 Q-153 关闭） |
| Phase-3 Markdown 能力升级 | ✅ 2026-12-15 A1~A9 全部通过；[报告](../specs/phase-3/report.md) |
| Phase-2 动效标准库与布局过渡 | ✅ 2026-12-15 A1~A9 全部通过；[方案](../plans/phase-2-motion-kit.md) |
| Phase-1 UI 精修重做 | ✅ 2026-12-15 验收通过（§10 卸载式清理待补验，见 §3.1） |
| Q-079~Q-114 早期批次 | ✅ 2026-12-13~15 逐项验收：宫格精修、审计 08/10、交互细节、i18n/API 债务 |
| 治理对齐 / M0~M6 基础版 | ✅ 2026-12-12 治理 T2 装机；M0~M6 初版 UI 未过验收，逻辑层保留并由 Phase-1 重做接替 |

### 1.2 已发布里程碑摘要

- 无（项目尚未发布任何版本；`dist/aimio-md-0.1.0-setup.exe` 为当前 0.1.0 安装版构建）。

## 2. 工作单元：双轨（判定标准，详见 [standards/08 §2](../standards/08-ai-collaboration.md)）

**判定**：满足任一 → 必须 **Phase**（架构级变更 / 高风险 / 新依赖引入 / 跨阶段影响）；其余所有者
指派任务 → 默认 **Q**。

### 2.1 Phase 轨（重流程）

1. **文档定稿**：phase 合同（`plans/phase-N-短主题.md`）与设计稿（`specs/`）定稿；满足 ADR 门槛
   的取舍写 ADR（[adr/README.md](../adr/README.md)）。
2. **实现**：遵守 `standards/02`、`05`、`06` 与「产品流程先行」（[standards/08 §3](../standards/08-ai-collaboration.md)）。
3. **验收**：逐条执行验收场景，结果写入《阶段进度报告》（`specs/phase-N/report.md`）；UI 交付过
   [standards/10](../standards/10-ui-delivery.md) 走查。
4. **收尾**：进度报告（含体量核对与 [standards/09](../standards/09-standards-review.md) 规范复查）→
   更新本看板 → CHANGELOG 里程碑条目 → tag（须授权）。

### 2.2 Q 轨（快迭代，轻流程）

- **建单**：在 §1.1 建行即任务单（一句话目标 + 交付形态 + 自验方式）；设计有变更先改文档再改码。
- **结单**：状态格只写「✅ 日期（一句结论 / 遗留去向）」，不复述过程；收获进 CHANGELOG，教训进 pitfalls。
- **每轮开工步骤 0 = 债务清点**：过一遍 §3 Backlog + CONTEXT 未决 + 上轮移交，逐条裁决本轮收或移交去向。
- **收尾**：重写 CONTEXT、沉淀 pitfalls/skills、跑 `bash scripts/check-size` 与 `bash scripts/check-secrets`。

## 3. Backlog（现役待办唯一通道；按实现状态分类，升格架构级立项先写 ADR）

> 只保留尚未实现的条目。**暂缓 ≠ 否决**：所有者说"以后再说"记 `⏳ 顺延`（附触发条件）；
> 仅明确否决才记 `🚫 不做`（附理由）。完成即移出本表。

### 3.1 未实现（待办）

| 领域 | 条目（要做什么） | 现状 / 触发条件 |
|---|---|---|
| 视图 | **设置改为独立窗口**（原版口径，自绘顶栏） | 当前仍是主区页面；涉多窗口架构，须所有者先批准、写 ADR 后动代码 |
| 编辑器 | **roundtrip 长尾：特定编辑态后「空行 + 缩进子列表」导出↔重导入失真** | Q-171 fuzz 探测器发现：编辑事务可产出无法被 Markdown 保真表达的树形（如空文本 ListItem 带段落子），导出缩进与 parse 列表续块规则交互后重导入语义漂移（变代码块/合并/丢边界）；已修掉三个确定性变体（outdent/convert/paste 相邻列表合并），剩余长尾为既有边界；触发条件：parse 列表续块规则对齐 CommonMark 内容列时一并立项（动解析核心，须先设计） |
| 排版 | **行内公式段落 CJK Tok 合并与全角挤压对齐**（审计 27·18） | ⏳ 审计修法（连续 CJK 合并一个 Tok）与折行机制冲突：折行以 Tok 为断点，合并整段会让长中文段不可折、折行点偏离预览（违反 ADR-0017 一比一）；需定「合并测量 + 保断点」或「预览 wrap 对齐」方案后再做 |
| 宫格 | 卡片拖拽、列表视图、40+ 卡压测 | 未实现 |
| 宫格 | 语言代码固定卡片样式（按文件后缀识别品牌卡） | 未实现；所有者备注后期做（当前未开放其他格式显示）；先复用 Phase-7 占位卡结构 |
| 视图 | **多格式内容查看与显示**（`.txt` / 图片 / `.pdf` 等） | 未实现；对应查看器落地时接入格式注册表、扫描与设置「显示」选项（新格式默认不自动勾选） |
| 设置 | **显示格式选择器升级为弹窗分类列表**（文档类/图片类/代码类） | 未实现；开放第二个格式时升级；当前仅 `.md` 保持直接勾选 |
| 宫格 | **我的项目 / 其它仓库分组**（仓库简介 / Git / 代码） | 未开始；Phase-8 仅预留分组与表面插槽；届时另立 ADR |
| 视图 | **知识库分组** | 未开始；落地时一并启用权限门禁与资料库只读 |
| 视图 | **用户自定义分组** | 未开始；需先定分组定义/顺序/配置迁移，另出设计稿 |
| 视图 | **主页收藏**（收藏列表 + 入口） | 未开始；当前主页仅欢迎区 + 最近打开 |
| 视图 | **资料库概览页内容**（统计/活跃度/最近打开/阅读翻译统计） | 未实现；须先定数据源/持久化/隐私边界 |
| 设置 | 设置页返回入口宽度自适应 | 当前固定 256（未随窗宽/侧栏自适应） |
| 性能 | **远程图与 data URL 后台解码** | 未实现：Q-154 只覆盖本地位图；远程下载/磁盘命中后的解码与 data URL 仍在 UI 线程同步 |
| 图片 | **非本地/动图 lightbox 高清补解码** | 未实现：Q-154 lightbox 高清只对本地路径位图生效；远程/data URL/GIF 放大可能发虚 |
| 权限 | **两仓库类分组的权限与 Git 管理** | 未开始；Phase-8 仅预留权限扩展位，不预埋 Git 能力 |
| 治理 | i18n 宏级 CI 消费检查（未消费 key 自动发现） | 未实现；先于远端 CI 评估静态检查方案 |
| 测试 | `thumbnail_image_area_still_clicks_open_the_document` 并行偶发失败 | 待查：`cargo test --workspace --locked` 偶发失败、单跑通过；查并行共享状态/竞态（2026-12-18 记录） |
| 代码卫生 | 全仓重复代码 / 长函数与死状态清理（静态扫描） | 未开始；2026-12-18 检查发现：`workspace/panes.rs` 与 `translate/translate_view.rs` 滚动跳跃状态机/缓存 take-restore 重复；`mermaid/{class,er}.rs` 与 `mermaid/parse/{class,er}.rs` 布局/解析重复；`aimio-translate/free/{google,microsoft}.rs` provider 样板重复；`examples/perf*.rs` 采样重复；`too_many_lines` 64 处（`mermaid/sequence.rs` 512 行、`flow/graph.rs` 416 行等）、`cognitive_complexity` 10 处；`redundant_clone` 71 处提示；`math/inline_source::tokenize` 仅测试使用、`ConfigV1.version` 未读、`rail_*` 配置仅测试引用。建议分批 Q 任务提取共享 helper 并在评估后再删字段 |
| 清理 | Phase-1 §10 卸载式清理核验（安装/卸载残留） | 未验证：安装版已落地（Q-155），待安排实机卸载/重装核验 |

### 3.2 部分实现（已有基础，缺后续）

| 领域 | 条目（要做什么） | 现状 / 缺口 |
|---|---|---|
| 宫格 | 快照管线精修（预取策略 / 多页快照 / 缩放过场动效） | 初版已交付（首屏单页 + 哈希缓存）；精修未做 |
| 宫格 | 转场三向一致（Switch 硬切） | Enter/Exit 有离屏快照；树行 press 不可达，Switch 降级硬切 |
| 视图 | 侧栏分组与自研树行（Phase-8） | 首切片已验收；剩余见 §1.1（布局精修/键盘无障碍/展开动画/50k 实测/报告） |
| 性能 | 窗口化滚动锚定 | 2026-12-18 已固定折行宽度并消除表格/代码高度回填振荡；剩余：核心 `typeset` 离屏块估算对 HTML/表格/图片粗估，编辑/跳转时的锚定未做 |
| 发布 | 应用内更新 UI（检查/提示/下载入口） | `aimio-update` 逻辑层与代理检测已就位；自动检查开关暂隐藏，更新 UI 与更新源地址未接（Q-098） |

### 3.3 顺延 / 阻塞

| 领域 | 条目（要做什么） | 触发条件 / 说明 |
|---|---|---|
| 编辑器 | 所见即所得高阶交互：块拖拽排序、多选块、块手柄、属性面板 | ⏳ 顺延：Phase-11 范围外（2026-12-19 所有者确认）；实际需要时再立项 |
| 编辑器 | 所见即所得属性块编辑重设计（代码块/表格/callout/图片/HTML/frontmatter/脚注） | ⏳ 顺延：M4d 第一轮属性块只读；后续基于基座 `Scene` 命中 + `query` 几何 + `RichDoc` 事务重新设计编辑交互，不得再制编辑器专用排版层（[ADR-0017](../adr/ADR-0017-editor-display-uses-base.md)） |
| 编辑器 | 编辑页高级能力恢复：显示 Markdown 标记开关、查找替换、链接面板、右键菜单、斜杠命令、选区工具栏、表格横滚、代码/表格悬停按钮、图片 lightbox | ⏳ 顺延：M4d 随自造层删除暂移除；在基座 `typeset`/`scene`/`query` 上按需恢复（标记显示可在 `typeset` inline 以 `ModelMap::Synthetic` 实现并恢复设置入口；`Config.show_markup` 字段暂留） |
| 编辑器 | 公式/图表编辑显示态细化（保留现有源码+渲染同显） | ⏳ 顺延：M4d 暂保留现有 MathBlock/Mermaid 源码框+渲染；后续再细化嵌套源码框/编辑体验或更贴近预览 |
| 编辑器 | 表格增强：合并单元格、列宽拖拽写回、底色、表格区域粘贴铺开 | ⏳ 顺延：GFM 无法表达，需先定非 GFM 表现法并写 ADR（Phase-11 只做宽表横滚/同列方向键/单元格硬换行） |
| 编辑器 | 系统富 HTML 剪贴板双向（复制/粘贴富文本） | ⏳ 顺延：cpui 只暴露纯文本剪贴板，需平台层或上游能力；Phase-11 已完成 Markdown/TSV 文本层闭环 |
| 编辑器 | 所见即所得内容增强：行内定界符自动转换/自动配对/智能标点、图片宽度拖拽缩放与独立题注、HTML 块样式预览、编辑页远程图加载/GIF 播放、脚注/Definition/Raw 可视化编辑、嵌套容器内斜杠与块转换 | ⏳ 顺延：Phase-11 范围外（2026-12-19 所有者确认）；实际需要时再评 |
| 编辑器 | 1MB 编辑页性能优化：块级增量 `rebuild`、导入复用后台 `source_doc`、每帧 O(n) 布局/表格扫描 | ⏳ 顺延：W5 实测 1MB 打开 2.2s/输入 p95 45.8ms（可滚动不卡死已达标）；Phase-11（2026-12-19）再次确认单独立项；常编辑大文档时再做 |
| 设置 | 模型配置 / 添加模型商面板大尺寸重构 | ⏳ 顺延：面板已精修且满足需要，2026-12-18 所有者裁决暂不重构；有需要再立项，备选见 [Q-161 方案](../plans/q-161-cpui-official-alignment.md) §3 |
| 架构 | 迁移期门面 crate `crates/aimio-md`/`crates/aimio-richtext` 退役删除（实现已在 `aimio-markdown::{parse,document}`） | ⏳ 顺延：所有者 2026-12-21 确认当前先保留（`aimio-app` 约 10/41 文件、`aimio-translate`/`xtask` 仍用旧 crate 名；门面自带 102 条集成测试：`crates/aimio-md/tests/parse.rs` 20 + `crates/aimio-richtext/tests/*` 82）；触发条件：调用方改经 `aimio_markdown::{parse,document}` 且测试迁入核心或确认退役后，删除两目录/workspace 依赖并同步 README/AGENTS；根 `aimio-md/` 是 exe 薄壳（包名 `aimio`），不在删除范围 |
| 编辑器 | 源码编辑器增强：列表/引用续行、自动配对、查找增强（正则/大小写/全词/计数）、软折行开关 | ⏳ 顺延：2026-12-18 Phase-9 grilling 所有者未选；实际需要时再立项 |
| 编辑器 | 超 1MB 大文件输入帧耗优化（layout 增量重排） | ⏳ 顺延：Phase-9 实测 1.27MB 输入 p95 9.5ms 达标；文档常超 1MB 且连续输入时再做 |
| 视图 | 每个工作区独立的滚动容器 | ⏳ 顺延：工作区多到一棵树滚动不够用时实现 |
| 权限 | 分组权限能力集与资料库只读模式（含导出译文限制） | ⏳ 顺延：所有者 2026-12-17 决定只读暂不生效、导出译文不限制，等知识库阶段一起落地；设计见 [Q-156 方案 §6](../plans/q-156-section-display-filter.md) |
| 视图 | 源码页滚动条贴页边 | ⏳ 顺延：cpui TextInput 没有内部 padding 接口；需上游支持或自绘编辑器（Phase-4 W2 结论） |
| 阅读 | 正文滚轮滑行手感（更长惯性/滑行） | ⏳ 顺延：应用层 offset 已连续；cpui 内置 wheel glide 约 125ms、无惯性尾，需上游可调或自绘滚动（Phase-4 实机反馈） |
| 渲染 | 嵌套有序列表第二层起字母编号 | ⏳ 顺延：需要对齐原版 gpui-kit 行为时再评估（当前保留数字编号） |
| 动效 | 读取 Windows 系统「减少动画」偏好（`SPI_GETCLIENTAREAANIMATION`） | ⏳ 顺延：Phase-2 应用内 `reduce_motion` 开关已验收，触发后再评估系统偏好 |
| 渲染 | Mermaid 其余图类型（gantt / mindmap / journey / timeline / gitGraph 等） | ⏳ 顺延：Phase-6 只扩 classDiagram/stateDiagram-v2/erDiagram，其余回退源码；实际文档出现时再评 |
| 渲染 | 表格复制 Markdown 源格式 | ⏳ 顺延：Phase-6 只做 TSV（所有者 Q4 未选源码格式） |
| 渲染 | 代码块交通灯与折叠/高度控件 | ⏳ 顺延：ArcMD 编辑态能力；本仓预览无对应交互，需要时再评 |
| 排版 | 阅读偏好扩展（整页缩放 / 纸张预设 / `style.json` 自定义热加载 / 字体族切换 / 列宽连续滑杆） | ⏳ 顺延：Phase-6 只做正文字号/行距滑杆与窄档 680 列宽 |
| 发布 | Q-098 修 CI 可构建性与更新通道（CI 改 windows + cpui 获取方式；更新源强制校验） | ⏳ 顺延：cpui 获取方式已定（[ADR-0007](../adr/ADR-0007-cpui-dependency-for-remote.md)：推送前 vendor 快照，长期切 crates.io）；仍依赖远端仓库 / 发布地址确认 |
| 治理 | `.github/workflows/ci.yml` 触发策略确认 | ⏳ 顺延：远端仓库就绪后按治理规范 CI 口径配置（本地门禁先行） |

### 3.4 不做（明确排除）

| 领域 | 条目 | 理由 |
|---|---|---|
| 性能 | 原版 GPUI FPS HUD 不复刻 | cpui 无 frame trace，应用层只能测帧间隔；性能改用离屏基准 + 预览窗口化（所有者 2026-12-13 判定） |
| 缓存 | Q-076 旧缓存布局迁移 | 无发布版本与中间形态用户数据；历史散落文件由清理兼容（2026-12-13 决策） |

### 3.5 已知限制 / 外部约束（非本仓待办）

- cpui `ui.image` 在转场首帧不渲染（框架行为，等 cpui 升级窗口）；目录面板停靠布局需窗口宽 ≥1660；
  `models.dev` 首次无缓存为空（设计：不自动联网，设置页手动更新）。
- 本地工作区卫生：`briefs/` 数量超软上限（待所有者决定清理时机）；`tmp/` 已于 2026-12-18 清理；
  安装版构建后已清理仓库 `target/` 构建缓存（下次构建重新拉取/编译）。

## 4. 轻量决策日志（仅保留现行有效、未够 ADR 门槛的小决策）

> 架构级 / 难逆转决策统一在 **[ADR 索引](../adr/README.md)** 维护；早已落地的阶段范围细节在设计稿与
> CHANGELOG，不在本表复述。

| 日期 | 决策 | 理由 |
|---|---|---|
| 2026-12-12 | 离屏渲染采用 cpui-test Harness（[ADR-0002](../adr/ADR-0002-offscreen-via-cpui-test.md)）：shot 自检 + 宫格真快照管线 | cpui 官方测试 crate 无窗口渲染；接触面收在 aimio-app |
| 2026-12-12 | UI 交付先行设计文档、按 [standards/10](../standards/10-ui-delivery.md) 分级验收 | 复刻口径是逐项对照原版实物；教训入 [P-001](../../../.agents/pitfalls/P-001-复刻UI直用框架默认样式停在L0.md) |
| 2026-12-12 | 治理体系 T2 装机；编译门禁四件套 + check-size + check-secrets 作提交前置 | 「检查绿 ≠ 完成」立为硬规则 |
| 2026-12-13 | 宫格卡片视觉规格以 plinth 为像素基准，行为语义按原版；转场按 plinth 双向变换 | 所有者裁决「哪家好用哪家」 |
| 2026-12-13 | Q-076 旧缓存布局不做启动迁移 | 无发布前用户数据；历史散落文件由清缓存兼容 |
| 2026-12-15 | 看板防流水账规则（本页顶部） | 路线图不是详细流水账；过程证据归 CHANGELOG / 设计稿 / CONTEXT / git |
| 2026-12-15 | 渲染升级走自研/适配（[ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md)）；阅读纸面基准切为 ArcMD；体验增强五项（代码默认软折行、表格富文本+宽表横滚、图片 lightbox、高亮、GIF 播放） | 减少依赖、保留可改性；所有者在范围题选定并逐项规定 |
| 2026-12-15 | `reduce_motion` 用应用内可见开关（外观页），不读 Windows 系统偏好 | 补齐宫格弹簧不受 `theme.motion` 影响的缺口；系统偏好顺延 |
| 2026-12-15 | 删除无调用方的 `node_at` / `block_at` 等 API；将来按消费者加回 | 保持 API 最小、避免测试覆盖的孤立接口 |
| 2026-12-16 | i18n 自建 `aimio-i18n`（[ADR-0008](../adr/ADR-0008-i18n-crate-aligned-with-winc-plinth.md)，取代 ADR-0005）；主题走官方 `Appearance`（[ADR-0006](../adr/ADR-0006-theme-via-cpui-appearance.md)）；表格采用 Trove 智能列宽（≤5 列铺满、>5 列横滚） | 所有者确认；文案按区域拆 fluent 文件、新格式随查看能力扩展 |
| 2026-12-16 | AI 自测体系：自测义务入 [standards/07](../standards/07-testing.md) §6/§7，`tests/common` + `cargo xtask selfcheck` 收口；默认不启像素金图门禁 | AI 开发占主，降低测试门槛；金图维护成本高 |
| 2026-12-18 | 验收后主动构建安装版（`cargo build --release` → ISCC → `dist/aimio-md-{版本}-setup.exe`）；默认不升版本号 | 所有者要求；写入根 `AGENTS.md` 与 [standards/05](../standards/05-git-workflow.md) §3 |
| 2026-12-18 | cpui 0.4.0 快照保持上游原样（0 补丁），定制走应用层自研；后续升级 = 替换快照 + 门禁 | 原补丁需求已由应用层组件承接，快照可随上游更新 |
| 2026-12-18 | 阅读折行/表格/代码宽度使用 `ReadingStyle.content_width`，不依赖 `ui.available_width()` 首 pass | cpui 新声明容器首 pass 回退窗口宽，窗口化高度回填会振荡（跳页/到底回弹） |
| 2026-12-18 | 所见即所得编辑器采用富文档模型 + Markdown 往返编解码（[ADR-0013](../adr/ADR-0013-rich-document-model-wysiwyg.md)）；一把锁分阅读（可翻译）/编辑（禁翻译）两态，顶栏布局分段改锁按钮，源码/分栏移入更多菜单（源码编辑器保留给源码/分栏） | 所有者 grilling 两轮确认，偏好 ArcMD 式真·所见即所得；锁住阅读复用现有预览/译文管线，编辑页新富模型排版层；Phase-10 先过 W0 往返保真 spike |
| 2026-12-19 | Phase-11 所见即所得编辑器完善按「写作闭环 + 轻量体验」立项：补 Phase-10 A5/A6（结构编辑、块转换与块级输入规则含全角、pending marks 与键入继承、编辑页查找/替换）、链接/行内公式就地编辑与统一对象入口、选区浮动工具栏 + 斜杠命令 + 右键菜单补全、表格基础修复（宽表横滚/同列方向键/硬换行）、Markdown/TSV 剪贴板、代码块/callout/frontmatter 手感；不做行内定界符自动转换/自动配对、块拖拽/多选/属性面板、非 GFM 表格属性、系统富 HTML 剪贴板、HTML 样式预览、图片缩放、1MB 性能优化（顺延 backlog）；沿用 ADR-0013 模型/保真/锁两态，无新依赖、不改 cpui | 2026-12-19 grilling 一轮所有者按推荐确认；日常写作闭环缺口优先，高风险/非 GFM 项单独立项避免混做（[方案](../plans/phase-11-wysiwyg-writing-flow.md) / [设计稿](../specs/phase-11/00-wysiwyg-writing-flow.md)） |
| 2026-12-21 | Markdown 后端收归总分组/总后端 crate `aimio-markdown`：内部类 `parse`（原 `aimio-md`）、`document`（原 `aimio-richtext`）、`semantic`/`render`/`media`/`typeset`/`scene`/`query`/`ports`，按「语义归一→渲染样式→排版几何→出口场景」分层，UI 只消费绘制/命中/无障碍指令与查询；语法按域分组 + 正交属性分类（图片细分本地/远程/data/位图/SVG/GIF/链接/徽标链/表格单元/占位状态等），新增覆盖只在对应分组与唯一层补并补等价测试；app 内其它可独立后端盘点见阶段清单（工作区/文件、源代码/富文本编辑器、媒体、翻译/探测无头编排，先 P1 `aimio-workspace`、P2 `aimio-editor`）；部分取代 ADR-0014 的 `md_base` 留在 app/不新增 crate/cpui 只在 app 表述 | 所有者 2026-12-21 复盘徽标两次补丁（`f4aa767`/`8234d26`）：同一语义多表示、同规则多入口、UI 出口分散，根因是核心锁在 app 内与分类不成体系；所有者进一步明确按 `aimio-markdown` 总分组把 `aimio-md` 当基座内一类，并询问 app 中其它无 UI 逻辑；静态扫描确认约 2,361 行今日即可零 UI（工作区扫描/树/文件路径 + 源码编辑器核心）及约 3,000~4,500 行混合候选（[ADR-0015](../adr/ADR-0015-independent-markdown-core.md) / [分层设计](../specs/phase-12/01-md-backend-layering.md) / [覆盖矩阵](../specs/phase-12/02-syntax-coverage-matrix.md) / [app 后端清单](../specs/phase-12/03-app-backend-extraction-inventory.md)） |
| 2026-12-21 | **UI 层零纯逻辑**：`aimio-app` 只留 UI/适配/瞬态界面状态/编排；所有与 UI 无关的解析、领域模型/状态机、算法、fs/网络/进程/缓存/调度、校验/归一、文档排版几何/命中、第二份业务数据全部归后端分组并暴露唯一公开入口（命令/查询/事件/类型），调用方向 app→后端、后端零 cpui/零 app；按域分组（`aimio-markdown`、`aimio-workspace`、`aimio-editor`、扩展现有 `aimio-translate`/`aimio-config`/`aimio-update`、`aimio-gallery`/`aimio-platform` 可先模块），不为每文件造 crate；混合文件先拆接缝、新能力先开后端入口再接 UI | 所有者 2026-12-21：app 里做的越多界面越复杂、出入口越无逻辑可循，就会补东漏西；所有 UI 无关纯逻辑能力都应做成后端核心并暴露入口，层级分明、谁调用谁有迹可循；[ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) 补充 ADR-0015，入口草案与全量清单见 [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md) |
| 2026-12-21 | **编辑页显示层统一走基座渲染**（[ADR-0017](../adr/ADR-0017-editor-display-uses-base.md)）：删除编辑专用 `edit/` 与 app 自造排版/绘制/几何/场景；仅公式/Mermaid 保留源码+渲染同显；第一轮基础文本类编辑、属性块只读后期重设计 | 所有者 2026-12-21 指出编辑页视觉与预览漂移（自造外围框/列表偏移/图片被隐藏成源码框）是方法错误：基座显示什么样编辑页就应一比一，编辑器只提供编辑能力 |
| 2026-12-21 | cpui 0.4.3 升级（Q-170）：按调研 26 直接替换 `third_party/cpui/` 快照（0 本地补丁），同步 `Cargo.lock`/来源与依赖登记 | 所有者确认升级；公开 API 只增不改，临时副本全门禁通过；待实机验收后重建安装版（[调研](../research/26-cpui-0.4.3-upgrade-evaluation.md)） |

## 5. 风险登记簿（仅保留活跃风险）

| 风险 | 等级 | 对策 |
|---|---|---|
| cpui 0.x 迭代快、API 可能破坏（当前 path 快照 0.4.3、0 补丁） | 高 | 接触面收在 `aimio-app` 一层；升级 = 替换 `third_party/cpui` + 门禁 + 独立提交；关键用法以官方 doctest 为准并沉淀 pitfalls |
| 自绘画布宽度依赖 `available_width` 首 pass 回退（窗口化高度回填振荡） | 中 | 2026-12-18 已发生并修复（跳页/到底回弹）；折行/表格宽度显式用 `content_width`，新增画布先评估窗口化回填稳定性；回归在 `workspace/panes_tests.rs` |
| 长文档窗口化高度粗估（HTML/表格/图片） | 中 | 内容哈希缓存 + 后台线程 + `ui.waker()`；编辑/跳转锚定优化在 §3.2；长文档 perf 基准守卫 16.7ms |
| 自研源码编辑器维护面（输入法/选区/撤销/虚拟滚动/性能） | 中 | 模型/排版/着色纯逻辑单测 + Harness 行为测试 + 性能基准；范围外功能顺延 backlog |
| 所见即所得：富模型↔Markdown 往返保真/覆盖与编辑层复杂度 | 高 | ADR-0013：顶层块原字节保留 + 编辑块规范化序列化；W0 语料往返门先行；块级缓存/窗口化；Harness/布局/性能基准；不通过先报所有者再调整 |
| 统一排版基座迁移（触及阅读/翻译/编辑/缩略图核心路径） | 高 | ADR-0014/ADR-0017：W0 覆盖度审计 + 垂直切片探针 → W1 影子对比（逐块几何差为零）→ W2~W4 分批切换 + 内部开关回退；旧路径只接受致命修复；W5/M4c-2 ✅ 2026-12-21 已删除第二套排版与旧预览回退；M4d ✅ 2026-12-21 删除编辑专用 `edit/` 自造排版层、编辑显示统一基座并固化结构守卫（见 [M4c 报告](../specs/phase-12/m4c-report.md) / [M4d 报告](../specs/phase-12/m4d-report.md)） |
| 所见即所得新交互（浮动工具栏/斜杠菜单/公式浮层/表格横滚/查找高亮）依赖 cpui 浮层、裁剪与输入能力 | 中 | W3/W4 前核对 cpui 官方能力并优先现成机制（popover/floating_panel/overlay_for/menu_system）；不成立先报所有者再定退化方案并登记边界；每批 Harness + 200KB perf 回归 |
| 自研覆盖度与质量（高亮/TeX/Mermaid/SVG 子集） | 中 | 设计稿定子集边界、子集外回退、样本覆盖、按批适配并测试；扩展按 backlog |
| cpui 能力缺口影响复刻保真度 | 中 | [ADR-0001](../adr/ADR-0001-cpui-replatform.md) 登记降级形态与收敛条件；渲染升级参考 plinth（Winc 只读） |
| 许可合规（plinth Apache-2.0、Winc GPL-3.0 只读、KaTeX 字体 OFL） | 中 | 按 [standards/03](../standards/03-security.md) 登记声明文件；提交前人工复核来源与 check-secrets |
| 逻辑层与原版漂移（双仓并行演化） | 低 | 迁入即冻结；跨仓同步走显式 diff；漂移处登记 ADR |
