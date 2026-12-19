# Phase-10 阶段报告：所见即所得编辑器（W0~W7）

- 状态：所有者已验收通过（2026-12-19，W0~W7）
- 日期：2026-12-19
- 关联：[Phase-10 方案](../../plans/phase-10-wysiwyg-editor.md) ·
  [设计稿](00-wysiwyg-editor.md) · [ADR-0013](../../adr/ADR-0013-rich-document-model-wysiwyg.md) ·
  [roadmap](../../roadmap/00-roadmap.md) · [CHANGELOG](../../../../CHANGELOG.md)
- 何时读：验收 Phase-10、接手 W5 之后工作、核对 A1~A10 与性能/已知边界之前

> 证据分级遵循根 `AGENTS.md`：`passed` / `failed` / `skipped` / `not run` 不混用。本报告的
> “passed”均指离屏 Harness / 单测 / 脚本证据；真实窗口交互与视觉目测属“所有者实机验收 = not run”。

## 1. 交付概览（W0~W5）

| 批次 | 结论 | 主要产物 |
|---|---|---|
| W0 | passed | `crates/aimio-richtext` 往返原型；`examples/wysiwyg_lab` cpui 原型（改 cpui 前先验）；200KB 原型 p95 0.46/0.56ms |
| W1 | passed | 模型/导入/导出/源区间补丁/事务/快照撤销/不变量/fuzz；未改顶层块字节保留 |
| W2 | passed | 锁按钮/更多菜单/翻译互斥；解锁编辑页基础块、输入/撤销/IME/剪贴板/保存；tests 5 测 |
| W3 | passed | 任务框、段尾/空段回车、跨块退格合并、多行粘贴、格式快捷键/右键菜单/链接面板、拖选自动滚动；规则 6 + Harness 8 测 |
| W4 | passed | 表格编辑/Tab·Enter/行列对齐、代码高亮/语言面板、公式/Mermaid/HTML 源码框+预览、行内胶囊、编辑页目录；规则 5 + Harness 6 测 |
| W5 | passed（自动化） | 表格网格/列对齐、独占图片位图叠加绘制、视觉对齐、512KB 降级、200KB/1MB 基准、无障碍复核、tests_w5 4 测、本报告 |
| W6 | passed（自动化） | 编辑页逐块排版对齐预览：表格智能列宽/行等高/网格、块外间距、行内样式/行盒基线/同源折行、代码卡行号+pill、callout/引用/列表/脚注/frontmatter 对齐；新增 `display_meta`/`boxes`/`layout_code`/`paint_code`/`paint_table` 与 `tests_align` 4 测 |
| W7 | passed（自动化） | 独占图片块改可编辑 Markdown 源码框（`BlockKind::Image { source }`）+ 下方图片预览/题注；行内 `<kbd>/<sub>/<sup>` 同预览样式；Mermaid 失败 `⚠` 行；核对嵌套列表/引用/callout/表格/代码与失败回退；`tests/image_source` 2 测 + `tests_align` inline HTML 断言 |

W5 新增/改动文件：

- `crates/aimio-app/src/richtext/`：`image.rs`（图片状态/缓存/几何/叠加/占位/画布绘制）、
  `table_layout.rs`（表格行等高与行分组 `ys`）、`layout_estimate.rs`（大文档估算 + 512KB 阈值）、
  `layout.rs`/`layout_inline.rs`/`geometry.rs`/`paint.rs`/`display.rs`/`mod.rs`/`command.rs`/`bridge.rs`、
  `tests_w5.rs`。
- `crates/aimio-app/src/paint_layer.rs`（`custom_area` 位图分发，转场 + 编辑页图片）、`app.rs`、`boot.rs`
  （离屏 `wysiwyg` 页）、`examples/perf.rs`、`examples/shot.rs`（未改，复用 `wysiwyg` 页）。
- `crates/aimio-i18n/locales/{zh-CN,en-US}/editor.ftl`：`richtext-image-failed`、`richtext-image-remote`。
- `xtask/src/main.rs`（samples 增 1MB `large.md`）、`xtask/src/selfcheck.rs`（`--perf` 增 1MB 降级步骤）。
- 未新增外部依赖、未改 `third_party/cpui`、未改 `aimio-richtext` 逻辑规则。

W6（排版对齐）新增/改动文件：

- `crates/aimio-app/src/richtext/`：新增 `display_meta.rs`（脚注编号/回链、引用定义、callout/frontmatter
  元信息）、`boxes.rs`（表格/callout/引用几何盒）、`layout_code.rs`（代码卡+源码框/预览布局）、
  `paint_code.rs`、`paint_table.rs`、`tests_align.rs`；重写 `display.rs`（顶层/嵌套元信息）、
  `layout_inline.rs`（样式 spans/行盒基线/同源折行/对象测量）、`table_layout.rs`（智能列宽/等高/块间距/
  引用与 callout 几何）、`layout.rs`/`layout_estimate.rs`/`image.rs`/`paint.rs`/`geometry.rs`/`input.rs`；
  `mod.rs` 登记新模块与表格/callout/引用几何字段。
- `crates/aimio-app/src/preview/`：仅导出复用接口（`callout::{parse_callout_head,default_title,icon}`、
  `md_list::ordered_label`、`inline_text::wrap_styled`），未改预览渲染行为。
- 未新增外部依赖、未改 `third_party/cpui`、未改 `aimio-richtext` 逻辑规则。

W7（图片源码化与剩余块对齐）新增/改动文件：

- `crates/aimio-richtext/src/{model,import,export,invariants}.rs`：新增 `BlockKind::Image { source }`
  独占图片源码块（单图片段落导入→源块；导出原文；源字符串编辑沿用 `set_source_block`/撤销；空源拒绝）；
  `tests/image_source.rs` 2 测。行内图片对象不变。
- `crates/aimio-app/src/richtext/`：新增 `inline_html.rs`（`<kbd>/<sub>/<sup>` 标签计数与隐藏）；
  `display_meta.rs` 解析图片源码为预览 `(url, alt)`（含引用图）；`display.rs` `SourceKind::Image`；
  `layout_code.rs` 源码卡 + 图片预览几何/题注；`paint.rs` 源码文本+预览绘制与行内 HTML 键帽/上下标；
  `layout_inline.rs` 样式 spans 补 `hidden`/`border`；Mermaid 失败 `⚠` 行（`preview/mermaid` 导出
  `error_message`/`layout`）；`tests_w5.rs` 图片测试改为源码框编辑+预览断言、`tests_align.rs` 增 inline
  HTML 断言（5 测）。
- 未新增外部依赖、未改 `third_party/cpui`。

## 2. 门禁证据（2026-12-19，release + debug）

| 命令 | 结果 | 证据等级 |
|---|---|---|
| `cargo fmt --all -- --check` | passed | 通过 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | passed | 通过 |
| `cargo test --workspace --locked` | passed | 全 workspace（`aimio-richtext` 新增 `tests/image_source` 2 测；`tests_w5` 4 测 + `tests_align` 5 测；已知并行 flake P-049 与 `layout::translation_refills_translated_text` 偶发超时均已单测复跑通过） |
| `cargo xtask selfcheck --perf --shots` | passed | 五连门禁 + 200KB/1MB 编辑页基准 + 宫格帧耗 + 9 页 shot 全 PASS |
| `scripts/check-size` | passed（提醒：briefs 66>30；tmp 临时产物） | 通过 |
| `scripts/check-secrets` | passed（225 文件） | 通过 |
| 安装版构建（`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss`） | passed | `dist/aimio-md-0.1.0-setup.exe`（7,062,479 B，W7 候选；沿用版本号 0.1.0） |
| 所有者实机验收（安装版） | **passed** | 2026-12-19 所有者确认“可以了”（W7 候选已构建） |

## 3. 性能实测（W7，release，`examples/perf.rs`，1300×820，亮色，`document_fonts`）

- 口径：`open` = 打开→解锁编辑页期间最大单帧耗时（含后台解析落地、`from_source` 导入与首屏排版，
  一次性）；`steady` = 稳态 40 帧；`scroll` = 窗口中部 `(700,420)` 40 次滚轮（+42/−18）；`type` = 40 次
  单字输入，均含 UI 帧；预算 = 16.7ms（p95）。
- 样本：200KB = `tmp/samples/long.md`（205,578 B，104,006 字符）；1MB = `tmp/samples/large.md`
  （1,027,900 B，520,038 字符，5×long 拼接）。

| 基准 | open | steady p95 | scroll p95 (max) | type p95 (max) | 判定 |
|---|---|---|---|---|---|
| `document`（200KB） | 12.1 ms | 1.7 ms | — | — | PASS（既有） |
| `preview`（200KB） | 12.1 ms | 1.7 ms | — | — | PASS（既有） |
| **`wysiwyg_200k`**（W7 复测） | **152.7 ms** | **1.41 ms** | **2.55 ms (3.48)** | **9.23 ms (13.79)** | **PASS**（p95 ≤ 16.7ms） |
| `wysiwyg_1m`（heavy 降级，W7 复测） | **2238.1 ms** | 10.63 ms | **11.96 ms (20.67)** | 54.25 ms (68.72) | **PASS**（打开 ≤4s、滚动 p95 ≤50ms“不卡死”） |

- 降级阈值（W5 定）：文档 `source.len() >= 512KB`（`layout_estimate::HEAVY_DOC_BYTES`）。离屏块用
  `estimate_layout` 估算高度占位（`spans/lines` 为空），视口 ± 一屏与光标块真实排版；滚入视口后重排并
  保留真实缓存。估算/真实缓存以 `CachedLayout.estimated` 区分，避免每帧估算↔真实振荡。
- 已知边界（如实记录）：1MB 重文档的**单字输入 p95 54.3ms** 未达 16.7ms（每键 `rebuild` 全量展示项 +
  `RichEditor` 整文档同步 + 首帧导入约 2.2s）；W5 降级只承诺“可打开、可滚动不卡死”。进一步做块级增量
  `rebuild`/投影同步记 backlog。1MB 稳态帧 ~10.6ms 来自每帧 O(块数) 的布局缓存查询/表格等高扫描。
- 1MB 打开 2.2s 主要在 UI 线程 `RichEditor::from_source`（重复解析源文本 + 导入）；若需更快可复用后台
  `source_doc` 或后台导入（未做，登记边界）。
- 200KB `type` 9.2ms 预算余量有限；主要成本为每键 `rebuild()` 全量克隆展示项与 `synced_text` 同步。

## 4. A1~A10 逐条验收

| 项 | 结果 | 证据 | 说明/偏差 |
|---|---|---|---|
| A1 默认锁住与阅读页 | **passed**（离屏） | 既有预览/译文测试全过；W2 `lock_button_switches_modes_and_gates_translation`；W5 亮暗 `preview`/`wysiwyg` shot 自查；任务勾选锁住失效（`links` 测试） | 真实窗口翻译/复制/链接点击待所有者实机 |
| A2 顶栏与入口 | **passed**（离屏） | W2 锁按钮/菜单测试；`cargo test --workspace` 既有源码/分栏/设置默认布局测试全过 | 键盘 Tab/Enter 由 Harness 断言 + 实机复核 |
| A3 锁与翻译互斥 | **passed**（离屏） | W2 门控测试（翻译中禁解锁提示、解锁禁翻译/译文关闭、锁回恢复、dirty 保持） | — |
| A4 文件保真 | **passed** | `aimio-richtext` roundtrip/edit/structure/w4/fuzz 全过；W2 保存写盘且邻块不变；W4 frontmatter/脚注/定义保真 | 外部修改/另存为/恢复原文沿用既有测试 |
| A5 核心块编辑 | **failed（部分未达）** | 已通过：段落/标题/列表项/任务框/引用/callout/代码/表格编辑，输入/删除/回车拆分合并/退格跨块合并、撤销重做、IME、复制剪切、多行粘贴、跨块选区/双击三击/拖选自动滚动、任务框一步撤销（tests 5 + tests_w3 8 + tests_w4 6）；W5 表格网格/对齐/列命中 | **未实施（W3 顺延）**：列表续行/缩进/退出、引用/callout 续段、块类型转换、空选区 pending marks；块类型转换/列表缩进在验收条目字面未达成，需所有者裁决接受为已知边界或另立任务 |
| A6 格式与查找 | **failed（部分未达）** | 已通过：五格式快捷键 + 右键菜单 + 链接面板（tests_w3）；源码布局查找沿用既有测试；解锁编辑页选区翻译禁用（W2） | **未实施（W3 顺延）**：编辑页查找/替换（作用于模型可见文本、全部替换一步撤销） |
| A7 复杂块 | **passed（口径偏差）** | W4/W5：代码高亮+语言面板；表格单元格编辑/Tab·Enter/行列增删/对齐（视觉生效）；块公式/Mermaid/HTML 源码框+预览；frontmatter/脚注/定义保真；表格/代码/图片/行内对象编辑面板。W7：独占图片块为可编辑 Markdown 源码框+下方预览/题注；Mermaid 失败 `⚠` 行 | 行内公式实现为**胶囊 + 右键 TeX 面板**（可编辑），非验收条目字面的“光标进入变源码胶囊”；HTML 预览为同解析口径纯文本（样式渲染顺延） |
| A8 双轨切换 | **passed**（离屏） | W2 源码/分栏回锁住、外部改写重导入清历史；W3/W4 投影同步；既有未保存切换/关闭确认测试 | 实机切换手感待目测 |
| A9 视觉与排版 | **passed**（离屏 shot + 布局断言） | W2 列宽/边距断言；W5 表格同行共享行顶/图片位图像素断言/页首尾一致；**W6 逐块对齐**：表格智能列宽+行等高垂直居中+圆角外框/表头/网格线、块外间距 `block_spacing`、行内代码/高亮/删除线/链接色与行盒基线、同源 `wrap_styled` 折行、代码卡行号+pill、callout 卡片/引用竖线、列表层级/任务框、脚注上标编号+`↩` 回链、frontmatter 摘要；**W7**：独占图片源码框+预览、行内 HTML `<kbd>/<sub>/<sup>` 键帽/上下标同预览样式、Mermaid 失败 `⚠` 行；`tests_align` 5 测 + `image_source` 2 测；AGENTS.md、sample.md、综合样本亮暗 `wysiwyg`/`preview` 对照 | 有意差异：行内其他 HTML/行内公式/图片为原子胶囊；HTML 块为源码框+纯文本预览；宽表 >5 列无横向滚动裁切（延伸出正文列）；图片无阴影；frontmatter 仅摘要行不展开；Math 失败仅源码卡 |
| A10 性能与门禁 | **passed（自动化）** | 见 §2/§3：200KB 全部 p95 ≤ 16.7ms；1MB 降级可打开/可滚动；全部门禁通过 | **所有者实机验收 = passed**（2026-12-19 所有者确认）；1MB 输入 54.3ms 记边界；安装版 `0.1.0` 已构建候选 |

## 5. 已知边界与顺延（未静默降级）

1. **编辑页查找/替换（A6）**：未实施，复用 Phase-9 查找条与富模型可见文本匹配/全部替换一步撤销仍待做。
2. **列表续行/缩进/退出、引用/callout 续段、块类型转换、空选区 pending marks（A5）**：W3 顺延未实施。
3. **行内公式编辑形态（A7）**：胶囊 + 右键 TeX 面板，而非“光标进入变源码胶囊”；如所有者要求字面形态另立任务。
4. **HTML 块预览**：源码框 + 同解析口径纯文本预览（非样式渲染）；行内其他 HTML 仍为原子胶囊（`<kbd>/<sub>/<sup>` 已对齐）。
5. **图片**：独占图片块为可编辑 Markdown 源码框 + 下方 `md_image` 预览（位图/矢量/占位卡+alt 题注）；行内图片/引用图仍为胶囊（右键 alt/url 面板）；远程图片预览不加载（占位提示）；图片块无拖拽缩放/裁剪/阴影、GIF 取首帧（不播放）。
6. **表格**：编辑页已对齐智能列宽/行高/垂直居中/圆角外框/表头/网格线；>5 列按最小列宽延伸但编辑页无横向
   滚动裁切；无合并格/列宽拖拽/底色。
7. **大文档**：1MB 输入 54.3ms（W5 45.8ms/W6 56.5ms 波动）、打开 2.2s（UI 线程导入）；块级增量 `rebuild` 与后台导入登记为后续优化。
8. **目录**：编辑页目录高亮跟随光标所在标题（非滚动位置）。
9. **无障碍**：canvas `MultilineTextInput` + aria label/value；大文档 value 截断 64KB 前缀；完整读屏编辑
   语义（块导航/朗读器编辑交互）不作硬验收。

## 6. 所有者实机验收清单（2026-12-19 所有者确认“可以了”）

1. 启动默认锁住阅读页（亮/暗）与预览一致；翻译视图/逐段对照可用；任务框只读。
2. 顶栏锁按钮 hover/点击/键盘可达；更多菜单源码/分栏入口；解锁→编辑页与锁住↔解锁无明显跳动。
3. 真实 IME 中文输入/候选窗定位；鼠标拖选/双击/三击/滚轮/滚动条；右键菜单与链接/图片/公式/语言面板。
4. 编辑页独占图片（本地 PNG/JPG、SVG、GIF 首帧）显示与题注；表格对齐/宽表展示；代码卡/列表/引用/标题观感。
5. 200KB/1MB 大文档（可通过样本文档生成）打开/滚动/输入手感；保存后与原文件对比（未编辑块字节不变）。
6. A5/A6 顺延项是否接受为 Phase-10 已知边界或另开任务补齐。
