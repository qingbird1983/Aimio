# Phase-11 阶段报告：所见即所得编辑器完善（W0~W5）

- 状态：所有者已验收通过（2026-12-20，W0~W5）；安装版 `dist/aimio-md-0.1.0-setup.exe` 已构建
- 日期：2026-12-19（自检）/ 2026-12-20（验收与安装版）
- 关联：[Phase-11 方案](../../plans/phase-11-wysiwyg-writing-flow.md) ·
  [设计稿（上）](00-wysiwyg-writing-flow.md) · [设计稿（下）](01-ui-interaction.md) ·
  [ADR-0013](../../adr/ADR-0013-rich-document-model-wysiwyg.md) ·
  [roadmap](../../roadmap/00-roadmap.md) · [CHANGELOG](../../../../CHANGELOG.md)
- 何时读：验收 Phase-11、接手后续迭代、核对 A1~A10、性能数字、亮暗截图与已知边界之前

> 证据分级遵循根 `AGENTS.md`：`passed` / `failed` / `skipped` / `not run` 不混用。本报告的
> `passed` 均指离屏 Harness / 单测 / 脚本 / 截图证据；真实窗口交互由所有者实机验收（2026-12-20 passed，
> 见 §6）；安装版已构建并经所有者验收。

## 1. 交付概览（W0~W5）

| 批次 | 结果 | 主要产物与证据 |
|---|---|---|
| W0 模型规则与事务 | passed | `aimio-richtext` 新增 `flow`/`convert`/`rules`/`search`/`clipboard`/`callout`，扩展 `paste`/`source`/`edit`/`history`/`import`/`inline`；`tests/phase11_structure` 20 题、`phase11_search` 6 题、`phase11_paste` 5 题、`phase11_clipboard` 5 题，fuzz 扩至 21 类操作；附 `phase11_w0` 往返/不变量证据 |
| W1 结构编辑/转换/pending/链接 | passed | `input.rs` 接 `flow`+`rules`（全角/两段撤销）、`command.rs`/`link_panel.rs` 三字段链接面板与失败 toast、`menu.rs`/`menu_groups.rs` 转换/插入分组与粘贴为纯文本、`shell/shortcuts_defs.rs` 块转换快捷键默认留空可录制；`tests_phase11` 3 题 + `tests_phase11_ui` 3 题 + `shortcuts_tests` |
| W2 编辑页查找/替换 | passed | `richtext/find.rs`（按 revision 重算、10,000 上限、命中高亮/跳转/替换当前/全部替换一步撤销）、共享查找条外壳 `render_find_bar`、源码查找改调 `aimio_richtext::search::find_ranges`；`tests_phase11_find` 4 题 |
| W3 浮动工具栏/斜杠/表格 | passed | `toolbar.rs`（选区浮条 + 激活态 + 转换下拉 + Esc 收起）、`slash.rs`（17 项中英拼音过滤 + 清理一步撤销）、`popup.rs`、`table_scroll.rs`（宽表每表偏移/滚动条拖动/滚轮/Shift+滚轮/clamp/裁剪）、`paint_inline.rs`（表格视口字形截断）、`navigate.rs` 同列方向键/Shift 跨格/越界、单元格 `<br>` 探针；`tests_phase11_w3` 4 题 + `tests_phase11_w3_table` 4 题 |
| W4 剪贴板与复杂块 | passed | `clipboard.rs`（`selection_markdown` 复制/剪切、结构化 Markdown/TSV 粘贴回退/纯文本/源码框粘贴）、`inline_panels.rs`（公式锚定浮层实时预览 + 图片/引用图三字段面板）、`callout_panel.rs`（5 类+无分段控件/标题/清除/引用转提示块）、`chrome.rs`（chrome 命中/对象胶囊矩形/frontmatter 展开折叠）、`display_stamp.rs`、代码块 pill/复制按钮/复制菜单、frontmatter 展开源码框（空 raw 拒绝）与非法 YAML 原样保留；`tests_phase11_w4` 4 题 + `tests_phase11_w4_blocks` 2 题 |
| W5 收尾与验收 | passed | 全量门禁 + `xtask selfcheck --perf --shots` 通过；亮/暗全页截图（含编辑页 wysiwyg）生成并自查；无障碍复核并补自绘控件透明可访问按钮 `chrome_ui.rs`（代码 pill/复制、callout 头、frontmatter 展开/折叠、行内对象胶囊）+ 公式预览 `Role::Image` 标签；`tests_phase11_w5` 1 题；修复 `tests/code_block.rs` 后台解析竞态（`common::wait_until`）；本报告；所有者实机验收通过并构建安装版（2026-12-20） |

W5 新增/改动文件：

- `crates/aimio-app/src/richtext/chrome_ui.rs`（新增，透明非聚焦 `Role::Button` overlay，aria label + tooltip：
  语言 pill、复制代码/已复制代码、callout 头、frontmatter 展开/折叠、行内公式/图片/引用图胶囊；按可见块范围
  收集，避免每帧全量扫描）；`chrome.rs` / `input.rs` / `mod.rs` 接同一动作并移除画布内重复命中分支；
  `inline_panels.rs` 公式预览 canvas 增加 `Role::Image` + 标签；`tests_phase11_w5.rs`（新增）。
- `crates/aimio-app/tests/code_block.rs`：4 题改用 `common::wait_until` 等预览解析落地（修复后台解析竞态
  导致的偶发失败）；`crates/aimio-i18n/locales/{zh-CN,en-US}/editor.ftl` 补 4 个可访问/预览文案键
  （`richtext-code-copied`、`richtext-frontmatter-expand/fold`、`richtext-inline-math-preview`）。
- 文档：`docs/design/specs/phase-11/report.md`（本报告）、`01-ui-interaction.md §9`、`roadmap`、`CHANGELOG.md`、
  `docs/architecture/02-app-modules.md`、`crates/aimio-app/AGENTS.md`、`crates/aimio-richtext/README.md`、
  `.agents/CONTEXT.md`。
- 未新增外部依赖、未改 `third_party/cpui` 快照、未改 `BlockKind`/`RichDoc`/`Marks` 形状；未升版本号（0.1.0）。

## 2. 门禁证据（2026-12-19，release + debug）

| 命令 | 结果 | 证据等级 |
|---|---|---|
| `cargo fmt --all -- --check` | passed | 通过 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | passed | 通过（先清空本机 `RUSTC_WRAPPER` 以避开 sccache 包装） |
| `cargo test --workspace --locked` | passed | 全 workspace；`aimio-app` lib **421 passed**（含 W3 8 / W4 6 / W5 1 新增），`aimio-richtext`、`aimio-i18n`、`aimio-md`、`aimio-config`、`aimio-translate`、`aimio-update`、`xtask` 全绿；`tests/code_block` 4 题竞态修复后多次通过 |
| `cargo xtask selfcheck --perf --shots` | passed | 五连门禁（fmt/clippy/check/test/check-size/check-secrets）+ 200KB/1MB/wysiwyg_code 性能 + 宫格帧耗 + 9 页标准自检图全 PASS |
| `bash scripts/check-size` | passed（2 项软提醒） | briefs 68 > 30、tmp 临时产物 > 20（本地目录由所有者自管） |
| `bash scripts/check-secrets` | passed | 230 文件 × 8+2 模式 |
| 亮暗截图（W5 额外） | passed（离屏自查） | `tmp/shots/selfcheck/` 9 页亮色；`tmp/shots/w5/{light,dark}/` 9 页对应暗色 + `wysiwyg.png`（sample）与 `wysiwyg-w5.png`（含 frontmatter/callout/代码/宽表/行内胶囊）亮暗 |
| 安装版构建（release + ISCC） | passed（2026-12-20） | `cargo build --release -p aimio --locked`（2m00s）→ `ISCC.exe installer\aimio-md.iss`（3.97s）→ `dist/aimio-md-0.1.0-setup.exe` **7,213,816 B**；exe `ProductVersion`/`FileVersion` = 0.1.0（未升版） |
| 所有者实机验收 | passed（2026-12-20） | 所有者回复“OK 验收通过”（清单见 §6） |

## 3. 性能实测（W5，release，`examples/perf.rs`，1300×820，亮色，`document_fonts`）

- 口径：`open` = 打开→解锁编辑页期间最大单帧耗时（一次性）；`steady` = 稳态 40 帧；`scroll` = 窗口中部
  `(700,420)` 40 次滚轮；`type` = 40 次单字输入；预算 = 16.7ms（p95）；1MB heavy 口径 = 打开 ≤4s、滚动
  p95 ≤50ms、输入仅记录。
- 样本：200KB = `tmp/samples/long.md`（205,578 B，104,006 字符）；1MB = `tmp/samples/large.md`
  （1,027,900 B，520,038 字符，5×long 拼接）。

| 基准 | open | steady p95 | scroll p95 (max) | type p95 (max) | 判定 |
|---|---|---|---|---|---|
| `document`（200KB） | 12.4 ms | 1.7 ms | — | — | PASS（既有） |
| `preview`（200KB） | 12.1 ms | 1.2 ms | — | — | PASS（既有） |
| **`wysiwyg_200k`**（W5 最终自检） | **150.8 ms** | **1.56 ms** | **3.90 ms (4.00)** | **9.98 ms (14.45)** | **PASS**（p95 ≤ 16.7ms） |
| `wysiwyg_code`（85KB/1200 行） | 25.9 ms | 0.47 ms | 2.38 ms (2.58) | 9.19 ms (9.33) | PASS（p95 ≤ 16.7ms） |
| `wysiwyg_1m`（heavy 降级） | **2260.1 ms** | 12.63 ms | **21.23 ms (22.65)** | 53.56 ms (73.33) | **PASS**（打开 ≤4s、滚动 p95 ≤50ms） |
| `gallery`（1400×900） | — | 1.9 ms | — | — | PASS |

- 对照 Phase-10 W7 基线（200KB steady 1.41 / scroll 2.55 / type 9.23 ms）：W5 最终自检三项均 ≤16.7ms
  预算，但 p95 仍略高于 Phase-10 记录（+0.15 / +1.35 / +0.75 ms）；多次独立复跑区间为 steady
  1.56~2.33 ms、scroll 3.53~4.55 ms、type 9.98~12.26 ms（存在机器噪声，W5 末次最低）。主要新增成本来自
  Phase-11 命令层同步/浮层/自绘 chrome 可访问按钮与表格视口绘制。**如实登记：若“不回归”按逐项 ≤ Phase-10
  基线字面判定，则存在小幅偏差；按预算口径（p95 ≤16.7ms）全部 PASS。**
- 1MB 降级：打开 2.26s（≤4s）、滚动 p95 21.2ms（≤50ms）满足“可打开/可滚动不卡死”；输入 p95 53.6ms
  （max 73.3ms；W4 记录阶段 75.0ms、Phase-10 54.3ms，heavy 口径不要求 16.7ms）仍为已知边界：每键全量
  `rebuild` + `RichEditor` 整文档同步；块级增量 rebuild / 后台导入留待后续优化。
- 200KB type p95 9.98ms（max 14.45ms）余量有限，主要成本仍为每键 `rebuild()` 全量展示项克隆与
  `synced_text` 同步；`chrome_ui::collect` 已按视口 `ys.partition_point` 限定可见块，未引入全量扫描。

## 4. A1~A10 逐条验收

| 项 | 结果 | 证据 | 说明/偏差 |
|---|---|---|---|
| A1 结构编辑 | **passed**（离屏） | `aimio-richtext` `flow` 单测/矩阵（列表续行/拆分/空项退出/Tab/反缩进/项首退格/引用与 callout 续段/代码块 Enter 缩进与多行 Tab/硬换行）+ `tests_phase11` 结构路由 + `tests_phase11_w3_table` 单元格 `<br>` 往返/编辑页两行/行高；roundtrip/fuzz 未改块字节保留 | 单元格 `<br>` 在锁定阅读预览渲染为空格（W3 探针边界，编辑页/模型正常） |
| A2 块创建与转换 | **passed**（离屏） | `convert` 矩阵/多块一步撤销/列表容器切换解散；`tests_phase11` 块级输入规则（含全角与两段撤销/排除上下文）；`menu_groups` 右键转换/插入；斜杠菜单转换/插入一步撤销；快捷键默认留空可录制 | Windows AltGr 冲突使 7 个块转换快捷键默认未绑定（右键菜单/斜杠可达，设置页可录制） |
| A3 pending marks 与格式 | **passed**（离屏） | `tests_phase11::pending_marks_lifecycle_ime_and_cross_leaf_format` + 格式快捷键/右键菜单/链接面板测试；IME 提交、连续键入/退格、点击/方向键/Esc/撤销清除；跨叶格式失败 toast | — |
| A4 查找/替换 | **passed**（离屏） | `tests_phase11_find` 4 题：Ctrl+F/H、可见文本匹配/跳过行内对象与源码框、代码块与表格单元格、10,000 上限 `+`、命中高亮像素、Enter/Shift+Enter 跳转、替换当前/全部替换一步撤销/中文/无命中 toast；源码查找回归全绿 | 查找条为顶部/底部行式外壳（非浮层），路径计数受 10,000 上限截断 |
| A5 浮动工具栏与斜杠 | **passed**（离屏） | `tests_phase11_w3` 4 题：浮条位置/clamp/翻转、点击不丢焦点、转换下拉、激活态像素、Esc 收起、源码框隐藏；17 项斜杠触发/中英拼音过滤/上下键/Enter/Tab/Esc/点击/清理一步撤销/空白/滚动/上下文门控；右键菜单含转换/插入/粘贴为纯文本 | 浮条悬浮会遮挡选区上方正文（标准浮层行为）；转换下拉 12 项在极矮窗口无内部滚动；斜杠仅顶层文本块触发 |
| A6 链接与行内对象 | **passed**（离屏） | `tests_phase11_ui` 3 题（新建/回显/修改/移除/Ref 转 Inline/跨叶拒绝 toast）；`tests_phase11_w4` 公式浮层点击胶囊/对象选区 Enter/实时预览/Ctrl+A 应用/Esc 取消，图片 alt/url/title 与引用图标识/label/alt 三字段面板；右键入口保留 | 行内公式为原子对象，不进源码胶囊；公式浮层外点取消仅实现遮罩，Harness 覆盖 Esc |
| A7 表格 | **passed**（离屏，口径边界） | `tests_phase11_w3_table` 4 题：宽表偏移 clamp/横向与 Shift+滚轮/滚动条拖动/命中与光标偏移/视口外背景像素；同列 ↑↓/Shift 跨格/首尾越界；方向键自动滚动表格；单元格 `<br>` 往返/编辑页 2 行/行高；既有 `tests_w4`/`tests_w5` Tab/Enter/行列增删/对齐/单元格编辑零回归 | 单元格 `<br>` 在锁定阅读预览显示为空格而非换行（登记边界，不阻塞）；合并单元格/列宽拖拽/底色不做 |
| A8 剪贴板与粘贴 | **passed**（离屏） | W0 `phase11_clipboard` 5 题 + `phase11_paste` 5 题；`tests_phase11_w4` 复制整篇 Markdown（marks/标题）、结构化列表/TSV/普通回退/纯文本/代码与公式源码框粘贴；`tests_regression` 选区复制行内对象与块间空行回归 | 复制输出 Markdown 是有意行为（外部纯文本会看到标记）；粘贴为纯文本可恢复字面 |
| A9 复杂块手感 | **passed**（离屏 + 亮暗 shot） | `tests_phase11_w4` 代码 pill/复制按钮/复制菜单（1.2s 已复制切换）、callout 面板编辑/清除/引用转换、frontmatter 展开编辑/折叠；亮暗 `wysiwyg` 截图自查（frontmatter 摘要箭头、callout 卡片、代码卡 pill/复制图标/行号高亮、行内胶囊、宽表底部滚动条）；空/错误态：公式无效错误行、未知语言回退、源框空 raw 拒绝、无匹配斜杠行 | 空 frontmatter raw 删除静默保持原值；非法 YAML 仅原样保留不显示校验错误 |
| A10 门禁与性能 | **passed（自动化 + 所有者在机验收）** | 见 §2/§3/§6：fmt/clippy/test/check-size/check-secrets/`xtask selfcheck --perf --shots` 全 PASS；200KB 三项 p95 ≤16.7ms；`wysiwyg_code` 通过；1MB heavy 口径通过；亮暗截图与无障碍复核完成；所有者实机验收通过（2026-12-20）并构建 `dist/aimio-md-0.1.0-setup.exe`（7,213,816 B） | 200KB p95 略高于 Phase-10 基线数值（预算内）；1MB 输入 ~54ms 为 heavy 边界 |

## 5. 亮暗截图与无障碍复核

- 截图：`cargo xtask selfcheck --shots` 生成 `tmp/shots/selfcheck/*.png`（9 页亮色）；W5 另生成
  `tmp/shots/w5/light|dark/`（9 页对应暗色 + `wysiwyg.png` 用 `tmp/samples/sample.md`；`wysiwyg-w5.png`
  用 `tmp/shots/w5/w5-mini.md` 集中展示 frontmatter 摘要、callout、代码卡 pill/复制按钮/行号语法色、行内
  公式/图片胶囊、6 列宽表底部横向滚动条）。逐张查看：亮/暗 token 对比正常，无截断/重叠/溢出正文列，
  封面/侧栏/顶栏/设置页暗色一致。
- 无障碍复核结果：
  - 编辑器画布：`Role::MultilineTextInput`，aria label `richtext-editor-label`，aria value 为同步投影文本
    （>256KB 截断 64KB 前缀）；滚动/输入/单元格/块均由单画布承载（非逐块无障碍节点，沿用 Phase-10 边界）。
  - 浮层/面板：选区浮动工具栏按钮 `Role::Button` + aria label + tooltip、转换下拉与斜杠候选项
    `Role::MenuItem`；链接/语言/图片/引用图/公式输入 `Role::TextInput` + aria label + 占位提示；callout
    类型为应用层分段 `Role::RadioGroup` + `RadioButton`；公式实时预览 `Role::Image`（本次补）。
  - 自绘 chrome（本次补）：代码块语言 pill、复制代码/已复制代码、callout 头、frontmatter 展开/折叠、行内
    公式/图片/引用图胶囊均叠透明非聚焦 `Role::Button` + aria label + tooltip，点击动作与画布路径一致；
    `tests_phase11_w5` 验证角色/名称及按钮点击（含复制后标签切换与 1.4s 回退、展开→折叠、面板打开）。
  - 已知边界：以上透明按钮为非聚焦 canvas（屏幕阅读器可读名称/角色，但不等同原生键盘 Tab 焦点控件）；
    代码复制/语言、callout/ frontmatter 入口主要以鼠标或右键菜单触达；行内对象可用方向键选中后 Enter；
    表格横向滚动条为鼠标拖动/滚轮，无独立 ScrollBar 节点（键盘方向键/Tab 自动滚入可见列）；完整读屏编辑
    语义（逐块朗读/表格单元格导航）不作本轮硬验收，沿 Phase-10 口径记为后续可选增强。

## 6. 所有者实机验收与安装版（2026-12-20 passed）

所有者已按下列清单实机验收并回复“OK 验收通过”（2026-12-20）；验收后构建安装版：

- 命令：`cargo build --release -p aimio --locked`（2m00s，清 `RUSTC_WRAPPER`）→
  `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe installer\aimio-md.iss`（3.97s）。
- 产物：`dist/aimio-md-0.1.0-setup.exe`，7,213,816 B；`target/release/aimio-md.exe` 版本资源
  `ProductVersion` / `FileVersion` = 0.1.0（未升版本号）。
- 验收覆盖：综合样本文档编辑页亮/暗外观（标题/段落/列表/任务/引用/callout/代码卡/宽表/行内公式图片胶囊）、
  宽表横向滚动条与滚轮/方向键、选区浮动工具栏、斜杠菜单、转换下拉、行内公式浮层/图片与引用图面板、
  复制 Markdown 与纯文本粘贴、代码块 pill/复制按钮、callout 头编辑与引用转换、frontmatter 展开/折叠等。
