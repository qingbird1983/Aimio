# Phase-10 阶段报告：所见即所得编辑器（W0~W5）

- 状态：自动化验收通过；所有者实机验收待办（2026-12-19）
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

## 2. 门禁证据（2026-12-19，release + debug）

| 命令 | 结果 | 证据等级 |
|---|---|---|
| `cargo fmt --all -- --check` | passed | 通过 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | passed | 通过 |
| `cargo test --workspace --locked` | passed | 全 workspace（含 `tests_w5` 4 测；已知并行 flake P-049 未阻断） |
| `cargo xtask selfcheck --perf --shots` | passed | 五连门禁 + 200KB/1MB 编辑页基准 + 宫格帧耗 + 9 页 shot 全 PASS |
| `scripts/check-size` | passed（提醒：briefs 66>30；tmp 临时产物） | 通过 |
| `scripts/check-secrets` | passed（222 文件） | 通过 |
| 安装版构建（`cargo build --release -p aimio --locked` → `ISCC installer\aimio-md.iss`） | passed | `dist/aimio-md-0.1.0-setup.exe`（7,035,348 B；沿用版本号 0.1.0） |
| 所有者实机验收（安装版） | **not run** | 待所有者目测/操作（见 §6） |

## 3. 性能实测（W5，release，`examples/perf.rs`，1300×820，亮色，`document_fonts`）

- 口径：`open` = 打开→解锁编辑页期间最大单帧耗时（含后台解析落地、`from_source` 导入与首屏排版，
  一次性）；`steady` = 稳态 40 帧；`scroll` = 窗口中部 `(700,420)` 40 次滚轮（+42/−18）；`type` = 40 次
  单字输入，均含 UI 帧；预算 = 16.7ms（p95）。
- 样本：200KB = `tmp/samples/long.md`（205,578 B，104,006 字符）；1MB = `tmp/samples/large.md`
  （1,027,900 B，520,038 字符，5×long 拼接）。

| 基准 | open | steady p95 | scroll p95 (max) | type p95 (max) | 判定 |
|---|---|---|---|---|---|
| `document`（200KB） | 11.9 ms | 1.7 ms | — | — | PASS（既有） |
| `preview`（200KB） | 12.0 ms | 1.8 ms | — | — | PASS（既有） |
| **`wysiwyg_200k`** | **149.6 ms** | **1.16 ms** | **2.24 ms (2.67)** | **9.52 ms (12.32)** | **PASS**（p95 ≤ 16.7ms） |
| `wysiwyg_1m`（heavy 降级） | **2180.7 ms** | 7.41 ms | **14.64 ms (21.45)** | 45.75 ms (56.86) | **PASS**（打开 ≤4s、滚动 p95 ≤50ms“不卡死”） |

- 降级阈值（W5 定）：文档 `source.len() >= 512KB`（`layout_estimate::HEAVY_DOC_BYTES`）。离屏块用
  `estimate_layout` 估算高度占位（`spans/lines` 为空），视口 ± 一屏与光标块真实排版；滚入视口后重排并
  保留真实缓存。估算/真实缓存以 `CachedLayout.estimated` 区分，避免每帧估算↔真实振荡。
- 已知边界（如实记录）：1MB 重文档的**单字输入 p95 45.8ms** 未达 16.7ms（每键 `rebuild` 全量展示项 +
  `RichEditor` 整文档同步 + 首帧导入约 2.2s）；W5 降级只承诺“可打开、可滚动不卡死”。进一步做块级增量
  `rebuild`/投影同步记 backlog。1MB 稳态帧 ~7.4ms 来自每帧 O(块数) 的布局缓存查询/表格等高扫描。
- 1MB 打开 2.2s 主要在 UI 线程 `RichEditor::from_source`（重复解析源文本 + 导入）；若需更快可复用后台
  `source_doc` 或后台导入（未做，登记边界）。
- 200KB `type` 9.5ms 预算余量有限；主要成本为每键 `rebuild()` 全量克隆展示项与 `synced_text` 同步。

## 4. A1~A10 逐条验收

| 项 | 结果 | 证据 | 说明/偏差 |
|---|---|---|---|
| A1 默认锁住与阅读页 | **passed**（离屏） | 既有预览/译文测试全过；W2 `lock_button_switches_modes_and_gates_translation`；W5 亮暗 `preview`/`wysiwyg` shot 自查；任务勾选锁住失效（`links` 测试） | 真实窗口翻译/复制/链接点击待所有者实机 |
| A2 顶栏与入口 | **passed**（离屏） | W2 锁按钮/菜单测试；`cargo test --workspace` 既有源码/分栏/设置默认布局测试全过 | 键盘 Tab/Enter 由 Harness 断言 + 实机复核 |
| A3 锁与翻译互斥 | **passed**（离屏） | W2 门控测试（翻译中禁解锁提示、解锁禁翻译/译文关闭、锁回恢复、dirty 保持） | — |
| A4 文件保真 | **passed** | `aimio-richtext` roundtrip/edit/structure/w4/fuzz 全过；W2 保存写盘且邻块不变；W4 frontmatter/脚注/定义保真 | 外部修改/另存为/恢复原文沿用既有测试 |
| A5 核心块编辑 | **failed（部分未达）** | 已通过：段落/标题/列表项/任务框/引用/callout/代码/表格编辑，输入/删除/回车拆分合并/退格跨块合并、撤销重做、IME、复制剪切、多行粘贴、跨块选区/双击三击/拖选自动滚动、任务框一步撤销（tests 5 + tests_w3 8 + tests_w4 6）；W5 表格网格/对齐/列命中 | **未实施（W3 顺延）**：列表续行/缩进/退出、引用/callout 续段、块类型转换、空选区 pending marks；块类型转换/列表缩进在验收条目字面未达成，需所有者裁决接受为已知边界或另立任务 |
| A6 格式与查找 | **failed（部分未达）** | 已通过：五格式快捷键 + 右键菜单 + 链接面板（tests_w3）；源码布局查找沿用既有测试；解锁编辑页选区翻译禁用（W2） | **未实施（W3 顺延）**：编辑页查找/替换（作用于模型可见文本、全部替换一步撤销） |
| A7 复杂块 | **passed（口径偏差）** | W4/W5：代码高亮+语言面板；表格单元格编辑/Tab·Enter/行列增删/对齐（视觉生效）；块公式/Mermaid/HTML 源码框+预览；frontmatter/脚注/定义保真；表格/代码/图片/行内对象编辑面板 | 行内公式实现为**胶囊 + 右键 TeX 面板**（可编辑），非验收条目字面的“光标进入变源码胶囊”；HTML 预览为同解析口径纯文本（样式渲染顺延） |
| A8 双轨切换 | **passed**（离屏） | W2 源码/分栏回锁住、外部改写重导入清历史；W3/W4 投影同步；既有未保存切换/关闭确认测试 | 实机切换手感待目测 |
| A9 视觉与排版 | **passed**（离屏 shot + 布局断言） | W2 列宽/边距断言；W5：表格同行共享行顶/行高/列对齐 `Line.x`、图片 120×60 位图帧缓冲像素断言、页首/页尾复用 `typo.page`（锁住↔解锁内容起点一致）、亮暗编辑页/预览截图对照；L2 空/错/禁用/只读沿用 W2 | 有意差异：表格列宽编辑页均分（预览权重列宽/宽表横滚）；代码卡简化（无行号/复制按钮/阴影）；行内 HTML 原子保留；锁住↔解锁滚动位置/目录高亮细节待实机 |
| A10 性能与门禁 | **passed（自动化）** | 见 §2/§3：200KB 全部 p95 ≤ 16.7ms；1MB 降级可打开/可滚动；全部门禁通过 | **所有者实机验收 = not run**；1MB 输入 45.8ms 记边界；安装版待构建后由所有者验收 |

## 5. 已知边界与顺延（未静默降级）

1. **编辑页查找/替换（A6）**：未实施，复用 Phase-9 查找条与富模型可见文本匹配/全部替换一步撤销仍待做。
2. **列表续行/缩进/退出、引用/callout 续段、块类型转换、空选区 pending marks（A5）**：W3 顺延未实施。
3. **行内公式编辑形态（A7）**：胶囊 + 右键 TeX 面板，而非“光标进入变源码胶囊”；如所有者要求字面形态另立任务。
4. **HTML 预览**：同解析口径纯文本预览（非样式渲染）。
5. **图片**：仅独占段落图片（`InlineObject::Image`）位图/矢量绘制；引用式图片 `ImageRef` 保留胶囊；远程
   图片编辑页不加载（占位提示）；图片块无拖拽缩放/裁剪；GIF 取首帧（不播放）；`alt/url` 通过右键面板修改。
6. **表格**：编辑页等宽列、无外框圆角/横向滚动（宽表压缩列宽）；`TableSpec` 内边距/行高/表头字重/对齐已对齐。
7. **大文档**：1MB 输入 45.8ms、打开 2.2s（UI 线程导入）；块级增量 `rebuild` 与后台导入登记为后续优化。
8. **目录**：编辑页目录高亮跟随光标所在标题（非滚动位置）。
9. **无障碍**：canvas `MultilineTextInput` + aria label/value；大文档 value 截断 64KB 前缀；完整读屏编辑
   语义（块导航/朗读器编辑交互）不作硬验收。

## 6. 待所有者实机验收清单（安装版）

1. 启动默认锁住阅读页（亮/暗）与预览一致；翻译视图/逐段对照可用；任务框只读。
2. 顶栏锁按钮 hover/点击/键盘可达；更多菜单源码/分栏入口；解锁→编辑页与锁住↔解锁无明显跳动。
3. 真实 IME 中文输入/候选窗定位；鼠标拖选/双击/三击/滚轮/滚动条；右键菜单与链接/图片/公式/语言面板。
4. 编辑页独占图片（本地 PNG/JPG、SVG、GIF 首帧）显示与题注；表格对齐/宽表展示；代码卡/列表/引用/标题观感。
5. 200KB/1MB 大文档（可通过样本文档生成）打开/滚动/输入手感；保存后与原文件对比（未编辑块字节不变）。
6. A5/A6 顺延项是否接受为 Phase-10 已知边界或另开任务补齐。
