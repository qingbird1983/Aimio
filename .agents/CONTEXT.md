# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Phase-10 W4 表格、复杂块与图片通过**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-163 已验收。
- **Phase-10 W0~W4 已通过**（roadmap §1.1）：`aimio-richtext` 逻辑层 + `aimio-app` 解锁编辑页具备
  首屏编辑、W3 结构/格式/粘贴/拖选自动滚动、W4 表格单元格编辑与行列/对齐、代码高亮与语言面板、
  公式/Mermaid/HTML 源码框+预览、行内公式/图片胶囊及 alt/url·TeX 面板、编辑页目录层；W5 待开工。
- `crates/aimio-app/src/richtext/`（已登记 02-app-modules / `aimio-app/AGENTS` / 根 AGENTS）：
  - `mod.rs`（会话/渲染/目录定位）、`bridge.rs`、`command.rs`（链接/语言/图片/公式输入面板与快捷键
    分流）、`menu.rs`（编辑页右键菜单：格式/表格行列对齐/代码语言/行内对象）、`preview.rs`
    （公式/Mermaid 预览缓存）、`display.rs`（TableCell 扁平/源码框/代码语言/任务 id）、`layout.rs` +
    `layout_inline.rs`（表格等高/高亮 spans/源码框卡片与预览区/对象胶囊与 Break 折行）、`geometry.rs`、
    `paint.rs`（网格/高亮/预览/胶囊）、`input.rs`（源码框编辑/表格导航/粘贴/拖选滚动）、`navigate.rs`
    （表格 Tab/Enter）、`tests.rs` 5 测、`tests_w3.rs` 8 测、`tests_w4.rs` 6 测。
- `aimio-richtext`（W4 扩展）：新增 `table.rs`（`TableEdit` 行列/对齐）、`source.rs`（源码框替换/
  代码语言/行内图片与公式修改）；`model.rs` 源码字段访问；`edit.rs` `validate_pos` 接受源码框位置；
  `history.rs` façade 扩 `edit_table`/`edit_source_block`/`set_code_language`/`set_inline_image`/
  `set_inline_math`；测试 `tests/w4.rs` 5 测。
- `preview/`（W4 小改）：`math::draw_box`、`mermaid::{layout_preview, draw_layout_at}` + `paint::draw_at`、
  `html/preview_text.rs`（HTML 纯文本预览，html/mod.rs 拆分守 600 行）。
- `workspace/panes.rs`：解锁编辑页也显示目录层；`richtext/mod.rs` 按模型标题顺序定位（`outline_target`）
  并按光标所在标题跟踪 `outline_active`。
- i18n：`editor.ftl` 新增链接面板、代码语言、表格行列/对齐、行内图片/公式编辑键（zh-CN/en-US）。
- 文档已同步：设计稿 §11 W4 记录 + 状态行；roadmap；CHANGELOG；02-app-modules；aimio-app/AGENTS；
  aimio-richtext README。

## W4 实测结果（2026-12-19）

- `aimio-richtext`：roundtrip 10 + edit 14 + structure 6 + w4 5 + fuzz 4 测通过。
- `aimio-app`：lib 376 测（含 `richtext::tests` 5 + `tests_w3` 8 + `tests_w4` 6 Harness）+ 全部集成。
- 覆盖：表格单元格编辑/Tab·Shift+Tab/Enter 下行与末行插行/右键行列增删与列对齐；代码块词法高亮、
  语言标题与右键语言面板；公式/HTML 源码框可编辑 + 公式/Mermaid 矢量预览与 HTML 纯文本预览；行内
  公式/图片胶囊、硬换行分行、frontmatter/脚注/引用定义保真；右键图片 alt/url 与公式 TeX 面板（撤销）；
  编辑页目录列表/跳转/高亮。
- 门禁（提交前）：fmt/clippy/test/workspace/selfcheck --shots/check-size/check-secrets。

## 下一步（新会话从这里开工）

1. **W5 视觉精修、性能与验收**：
   - 与预览样式对齐（亮暗/标题/列表/代码/表格），锁住↔解锁视觉核对；可选改善 W4 边界：表格对齐
     视觉、HTML 样式预览、图片位图绘制（编辑页画布目前无 bitmap 绘制能力）。
   - 200KB 编辑/滚动性能基准（`wysiwyg`/`wysiwyg_200k`）+ 1MB 降级阈值；无障碍 role/label 复核；
   - 自检矩阵、阶段报告（`specs/phase-10/report.md`）；A1~A10 逐条；所有者实机验收与安装版。
2. 开工前按流程：读本卡 → roadmap §1.1 Phase-10 行 → phase-10 方案/设计稿/ADR-0013 → 门禁；
   commit 自测合格后主动执行；版本号默认不升。

## 已知边界（W4 顺延，不阻塞 W5 主线）

- 编辑页图片按 alt 胶囊显示并支持 alt/url 面板（真实位图内嵌画布绘制未做；锁住阅读页仍走现有
  `preview/md_image`）；HTML 预览为同解析口径纯文本；表格对齐仅模型/导出（视觉左对齐）。
- 编辑页目录按模型标题顺序定位，当前高亮跟随光标所在标题（非滚动位置）。
- 列表续行/缩进/退出、引用/callout 续段、块类型转换、空选区 pending marks、模型查找替换/全部替换、
  跨块拖选微调仍顺延。
- 空段仅编辑期占位（不写投影）；源码框/表格结构操作走 `EditKind::Structure`；行内对象编辑走
  `EditKind::Format`（不合并）。
- 剪贴板只在菜单将打开那帧读一次缓存（P-049）；列表顶层 source 含块后换行需保留分隔（P-050）。
- 布局缓存每帧仍遍历全部展示项与缓存（只重排改动块）；W5 基准调优阈值。

## 门禁命令

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`
- `cargo xtask selfcheck --shots`
- `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。
