# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Phase-10 W7 验收通过（所有者确认）**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-163 已验收。
- **Phase-10 W0~W7 已由所有者 2026-12-19 验收通过**（roadmap §1.1 已移入“已完成 / 已验收”）；
  剩余活跃项为 Phase-8 侧栏分组与右栏强绑定（见 roadmap §1.1）。安装版候选
  `dist/aimio-md-0.1.0-setup.exe`（7,062,479 B，0.1.0 未升）；提交 `0aa7076`（W7）。
  - W0~W6：模型/编解码/事务/撤销/fuzz + 编辑页基础/结构/复杂块/性能 + 逐块排版对齐（见 report）。
  - **W7（本轮）**：
    - **独占图片块 → 可编辑 Markdown 源码框 + 下方预览**：`aimio-richtext` 新增
      `BlockKind::Image { source }`（导入仅含单 Image/ImageRef 的段落→源块；导出原文；源字符串编辑沿用
      `set_source_block`/快照撤销；空源拒绝；行内图片对象不变）。编辑页 `DisplayKind::Source(SourceKind::Image)`：
      fallback 卡片（与公式源码框同规格）+ 下方 `md_image` 预览（位图叠加/SVG 矢量/占位卡 + alt 题注，
      预览与卡片间隔 8z；块外间距仍 16z/18z）；输入/选区/撤销走既有 source 路径；`display_meta`
      从源码解析 `(url, alt)`（含引用图定义）。行内图片仍胶囊（右键 alt/url 面板）。
    - **行内 HTML 对齐**：`inline_html.rs` 识别 `<kbd>/<sub>/<sup>` 开闭标签；编辑页隐藏标签对象（零宽，
      模型保留可往返），后续文本按预览样式渲染：kbd 0.84em/500 字重/inline_text/code_header_fill
      底 + code_border 1px + 圆角 4.5z + pad 3.5z；sub/sup 0.72em/基线偏移 +0.18/-0.35em。
      `StyleSpan` 增 `hidden`/`border`；测量/折行/绘制/命中跳过 hidden。
    - **剩余块核对**：综合样本（嵌套列表/有序层级/任务、多段与嵌套引用、callout 内列表/代码、表格内
      行内样式、代码多行折行、Mermaid 有效/无效、Math 失败、脚注/分隔线）亮暗 `wysiwyg`/`preview`
      对照一致；Mermaid 失败预览补 `⚠ 错误` 行（`preview/mermaid` 导出 `error_message`/`layout`）。
- `crates/aimio-app/src/richtext/` 模块：
  - 既有：`mod.rs`、`bridge.rs`、`preview.rs`、`display.rs`、`display_meta.rs`、`boxes.rs`、
    `layout.rs`、`layout_inline.rs`、`inline_html.rs`（新）、`layout_code.rs`、`layout_estimate.rs`、
    `table_layout.rs`、`geometry.rs`、`image.rs`、`paint.rs`、`paint_code.rs`、`paint_table.rs`、
    `input.rs`、`navigate.rs`、`command.rs`、`menu.rs`。
  - 测试：`tests.rs` 5 + `tests_w3.rs` 8 + `tests_w4.rs` 6 + `tests_w5.rs` 4（图片测改写）+ `tests_align.rs` 5。
- `aimio-richtext`：`BlockKind::Image { source }`（model/import/export/invariants）；
  `tests/image_source.rs` 2 测。
- 文档已同步：设计稿 §4.1 模型 + §6.2 图片行 + §11 W6 边界/W7 行（≤500 行）、report（W7 行/文件/
  A7/A9/边界/复测）、roadmap（W7 行）、CHANGELOG、02-app-modules、本卡。

## W7 自动化证据（2026-12-19）

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`：通过。
- `cargo test --workspace --locked -- --test-threads=1`：全绿（aimio-richtext image_source 2 测通过；
  richtext 28 含 tests_align 5；已知并行 flake P-049 剪贴板）。
- `cargo xtask selfcheck --perf --shots`：PASS（fmt/clippy/test/check-size/check-secrets + perf + 9 页 shot）。
- 视觉自查（`tmp/shots/align/` 临时，未入库）：sample.md 行内 `<sub>/<sup>/<kbd>` 与预览一致；
  part-foot.md 独占图片为源码框+图片预览/题注；综合样本列表/引用/callout/代码/表格/Mermaid 失败行对齐。
- 性能：200KB（long.md）与 1MB（large.md）W7 复测数字见 `report.md` §3（编辑页预算 16.7ms；1MB 输入
  仍记边界）。

## 验收缺口与已知边界

- 行内其他 HTML（非 kbd/sub/sup）仍原子胶囊；行内公式/图片胶囊保留（行内图片为用户确认选择）。
- HTML 块为源码框 + 纯文本预览（非样式渲染）。
- 宽表 >5 列按最小列宽延伸但无横向滚动裁切；图片预览无阴影；frontmatter 仅摘要行不展开；Math 失败仅源码卡。
- A5（列表续行/缩进/退出、引用/callout 续段、块类型转换、空选区 pending marks）与 A6（编辑页查找/替换）
  仍为 W3 顺延缺口；A7 行内公式胶囊 + 右键 TeX 面板口径偏差。
- 1MB 打开/输入耗时与 P-051（表格网格/命中）/P-052（降级缓存戳）沿用。

## 下一步（新会话从这里开工）

1. **新任务从 backlog / roadmap §3.3 领**（Phase-10 已验收结案）：
   HTML 块样式预览、宽表横向滚动、frontmatter 展开、行内公式“光标进入”、编辑页查找/替换、
   列表续行缩进/引用续段/块类型转换、1MB 优化、统一预览与编辑排版层；或 Phase-8 剩余项。
2. 后续若改动编辑页：重跑 `cargo xtask selfcheck --perf --shots`；按需重建安装版（沿用 0.1.0）。
3. 用户已实机验收的交付请勿回退：独占图片源码框+预览、行内 `<kbd>/<sub>/<sup>`、W6 排版对齐。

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
