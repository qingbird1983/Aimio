# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Phase-10 W5 自动化验收通过**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-163 已验收。
- **Phase-10 W0~W5 自动化通过，待所有者实机验收**（roadmap §1.1）：
  - W0~W4：`aimio-richtext`（模型/编解码/事务/快照撤销/不变量/fuzz/表格/源码框）+ 解锁编辑页
    （锁/两态、基础块、结构编辑/格式/右键菜单、表格/代码高亮/公式·Mermaid·HTML 源码框+预览、目录）。
  - **W5**：表格网格按行分组 `ys` + 列对齐 `Line.x`（绘制/光标/命中同步）+ `TableSpec`；任务框/
    圆点层级/代码卡标题栏/页首尾与预览对齐；独占段落图片位图叠加绘制（`custom_area`+`App::paint`）；
    512KB 降级（离屏块估算、视口±一屏/光标块真实排版）；200KB/1MB 编辑页基准；无障碍复核；
    `tests_w5` 4 测；阶段报告 `docs/design/specs/phase-10/report.md`（A1~A10 逐条）。
- `crates/aimio-app/src/richtext/`（已登记 02-app-modules / `aimio-app/AGENTS` / 根 AGENTS）：
  - `mod.rs`（会话/渲染/目录定位/叠加层调用）、`bridge.rs`（锁/同步/离屏解锁）、`preview.rs`（公式/
    Mermaid 缓存）、`display.rs`（展示项/ImageMeta/TableCell/源码框）、`layout.rs`（块布局/缓存/大文档
    降级判断）、`layout_inline.rs`（折行/对象胶囊/表格行对齐 `align_lines`/空行保护）、
    `layout_estimate.rs`（512KB 阈值估算）、`table_layout.rs`（表格行等高 + 网格 ys）、`geometry.rs`
    （命中/光标/表格按 x 选列）、`image.rs`（图片状态/几何/叠加/占位/画布绘制）、`paint.rs`（自绘/
    预览/网格/标记/光标）、`input.rs`、`navigate.rs`、`command.rs`（链接/语言/图片/公式面板 + aria）、
    `menu.rs`（右键菜单）、`tests.rs` 5 + `tests_w3.rs` 8 + `tests_w4.rs` 6 + `tests_w5.rs` 4 测。
- 根入口新增 `paint_layer.rs`（`custom_area` 位图分发：转场 + 编辑页图片，`App::paint` 委托）。
- `crates/aimio-app/examples/perf.rs`：新增解锁编辑页基准（`wysiwyg` / 200KB=`wysiwyg_200k` /
  1MB=`wysiwyg_1m` heavy）；`boot::offscreen` 支持 `wysiwyg` 页（文档就绪自动解锁，可作 shot 截图）。
- `xtask`：`samples` 增 1MB `large.md`（5×long）；`selfcheck --perf` 增编辑页 200KB 与 1MB 两步。
- `aimio-i18n`：`editor.ftl` 增 `richtext-image-failed`、`richtext-image-remote`（zh/en）。
- 文档已同步：设计稿 §6/§8/§11（500 行上限）、roadmap Phase-10 行 + backlog、CHANGELOG、报告
  `specs/phase-10/report.md`、02-app-modules、aimio-app/AGENTS、pitfalls P-051/P-052。

## W5 实测结果（2026-12-19，release，1300×820 亮色）

- `cargo test --workspace --locked`：全绿（含 `aimio-richtext` roundtrip 10/edit 14/structure 6/w4 5/fuzz 4；
  `aimio-app` lib 380 含 richtext tests 23；xtask 7）。已知并行 flake P-049（剪贴板）偶发，单线程可复现定位。
- `cargo xtask selfcheck --perf --shots`：全 PASS（fmt/clippy/check/test/check-size/check-secrets +
  perf + 9 页 shot）。
- 编辑页性能（`examples/perf.rs`）：
  - 200KB `tmp/samples/long.md`（205,578B）：open 149.6ms、稳态 p95 1.16ms、滚动 p95 2.24ms、输入
    p95 9.52ms（预算 16.7ms PASS）。
  - 1MB `tmp/samples/large.md`（1,027,900B）：open 2180.7ms、稳态 7.41ms、滚动 p95 14.64ms（heavy
    口径 ≤50ms PASS）、输入 p95 45.75ms（未达 16.7ms，记边界）。
- 视觉自查（`tmp/shots/w5/` 临时，未入库）：亮/暗编辑页与锁住预览对照——标题/正文/列表/任务框/圆点/
  表格/代码卡/页首尾位置对齐；独占 SVG/PNG 位图/远程占位与题注正确；行内对象保持胶囊。

## 验收缺口与已知边界（详见 report §4/§5）

- **A5 部分未达**：列表续行/缩进/退出、引用/callout 续段、块类型转换、空选区 pending marks 未实施
  （W3 顺延，roadmap §3.3 已登记）。
- **A6 部分未达**：编辑页查找/替换（模型可见文本、全部替换一步撤销）未实施（W3 顺延）。
- **A7 口径偏差**：行内公式为胶囊 + 右键 TeX 面板（可编辑），非“光标进入变源码胶囊”；HTML 预览为
  纯文本（样式渲染顺延）。
- **图片**：引用式图片 `ImageRef` 保留胶囊；远程图片编辑页占位不加载；GIF 取首帧不播放；无拖拽缩放。
- **表格**：编辑页列宽均分、无外框圆角/宽表横滚（预览权重列宽/横滚）；无合并格/底色。
- **1MB**：打开 2.2s（UI 线程重复解析+导入），输入 p95 45.8ms（每键全量 rebuild/同步）；优化记 backlog。
- 目录高亮跟随光标标题而非滚动位置；完整读屏编辑语义不作硬验收（canvas role/label/value；≥256KB
  value 截断 64KB 前缀）。
- 剪贴板只在菜单将打开那帧读一次缓存（P-049）；列表 source 范围含块后换行（P-050）；表格网格/命中
  （P-051）；降级缓存戳与 Harness 滚动坐标（P-052）。

## 下一步（新会话从这里开工）

1. **所有者实机验收 Phase-10 / W5**（清单见 report §6）：真实 IME/候选窗、鼠标拖选/滚轮/右键菜单、
   图片/表格/代码观感、锁↔解锁切换、200KB/1MB 大文档手感、保存保真；裁决 A5/A6 缺口是否接受为已知边界
   或另立任务。
2. 验收合格后如有修改：重跑 `cargo xtask selfcheck --perf --shots`；按惯例如需更新安装版（W5 已构建
   候选 `dist/aimio-md-0.1.0-setup.exe`，未升版本号）。
3. 后续 backlog：编辑页查找/替换、列表续行缩进/引用续段/块类型转换、行内公式光标进入形态、1MB 优化、
   HTML 样式预览、目录滚动跟踪、统一预览与编辑排版层（roadmap §3.3）。

## 门禁命令

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`
- `cargo xtask selfcheck --perf --shots`
- `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。
