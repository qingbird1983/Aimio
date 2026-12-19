# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Phase-10 W6 编辑页逐块排版对齐预览**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-163 已验收。
- **Phase-10 W0~W6 自动化通过，待所有者实机验收**（roadmap §1.1 新增 W6 行）：
  - W0~W5：`aimio-richtext` 模型/编解码/事务/撤销/fuzz + 编辑页基础/结构/复杂块/视觉与性能（见 report）。
  - **W6（本轮）**：编辑页逐块排版与预览自研渲染同口径对齐：
    - 布局基础：`BlockLayout.height` 改自身高度，块外间距按 `preview::md_extra::block_spacing`
      相邻取 max（标题规格表/表格 22z/callout 16z·24z/图片 16z·18z/其余 block_gap）。
    - 表格：`compute_metrics` 复用 `preview::table::layout_widths` 内容量权重列宽（≤5 列铺满、
      >5 列每列最小列宽）；行等高垂直居中、圆角外框/表头整行底色/行列 1px 线；`boxes.rs` 几何盒。
    - 行内：`layout_inline.rs` 同源样式 spans（粗体 700/表头 500/标题 400、行内代码 mono 0.875em+pad4z+
      fill、高亮 bg、删除线 x-height、链接色无下划线）、行盒基线 `baseline_in`/字形框、折行改调
      `preview::inline_text::wrap_styled`、pad-aware 测量/命中/对象上标（脚注编号 0.72em/-0.35em）。
    - 块种：代码卡 `layout_code.rs`/`paint_code.rs`（36z 标题栏+语言 pill+行号列≥2 源行+高亮折行+圆角外框）、
      源码框 `render_fallback` 卡片+公式/Mermaid/HTML 预览、callout 卡片 tone 底色/边框/图标/间距、
      普通引用竖线贯穿容器、列表层级圆点/编号/任务框/已完成删除线、脚注定义 `1↩↩` 与上标引用、
      frontmatter 摘要行（chevron+缩进 40z+body 字号 caption 色）、分隔线 25z。
  - 未新增外部依赖、未改 cpui、未改 `aimio-richtext` 规则、预览仅导出复用接口（行为不变）。
- `crates/aimio-app/src/richtext/` 模块：
  - 既有：`mod.rs`、`bridge.rs`、`preview.rs`、`display.rs`、`layout.rs`、`layout_inline.rs`、
    `layout_estimate.rs`、`table_layout.rs`、`geometry.rs`、`image.rs`、`paint.rs`、`input.rs`、
    `navigate.rs`、`command.rs`、`menu.rs`。
  - 本轮新增：`display_meta.rs`（脚注编号/回链、引用定义、callout/frontmatter 元信息）、`boxes.rs`、
    `layout_code.rs`、`paint_code.rs`、`paint_table.rs`、`tests_align.rs`（4 测）。
  - 测试：`tests.rs` 5 + `tests_w3.rs` 8 + `tests_w4.rs` 6 + `tests_w5.rs` 4 + `tests_align.rs` 4（richtext 27）。
- 文档已同步：设计稿 §11（500 行上限内压 W5 并补 W6+边界）、report（§1 W6 行/文件、§2、§3 复测、§4 A9/A10、
  §5 边界）、roadmap（进行中 W6 行 + 统一渲染 backlog 注）、CHANGELOG、02-app-modules、本卡。

## W6 自动化证据（2026-12-19）

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`：通过。
- `cargo test --workspace --locked -- --test-threads=1`：全绿（richtext 27 含 `tests_align` 4；
  已知并行 flake P-049 剪贴板）。
- `cargo xtask selfcheck --perf --shots`：PASS（fmt/clippy/test/check-size/check-secrets + perf + 9 页 shot）。
- 编辑页性能（release，1300×820）：200KB `wysiwyg_200k` open 154.5ms、稳态 p95 1.44ms、滚动 p95 3.11ms、
  输入 p95 9.83ms（预算 16.7ms PASS）；1MB `wysiwyg_1m` heavy open 2312ms、稳态 11.36ms、滚动 p95 13.13ms
  （≤50ms PASS）、输入 p95 56.48ms（未达 16.7ms，记边界）。
- 视觉自查（`tmp/shots/align/` 临时，未入库）：AGENTS.md 与 sample.md 亮/暗 `wysiwyg`/`preview` 对照——
  标题/段落/行内 marks/表格（智能列宽/行高/外框/表头）/代码卡/pill/行号/公式预览/callout 五种 tone/
  引用/列表/任务/frontmatter/脚注上标与回链像素级接近；代码卡区域与预览一致。

## 验收缺口与已知边界

- **W6 有意差异**：行内 HTML（`<kbd>/<sub>/<sup>`）与行内公式/图片仍原子胶囊；HTML 块为源码框+纯文本预览
  （非样式渲染）；宽表 >5 列按最小列宽延伸但无横向滚动裁切；图片块无阴影；frontmatter 仅摘要行不展开；
  Mermaid/Math 失败提示近似。
- **A5 部分未达**：列表续行/缩进/退出、引用/callout 续段、块类型转换、空选区 pending marks 未实施（W3 顺延）。
- **A6 部分未达**：编辑页查找/替换（模型可见文本、全部替换一步撤销）未实施（W3 顺延）。
- **A7 口径偏差**：行内公式为胶囊 + 右键 TeX 面板（可编辑）；HTML 预览纯文本。
- **图片**：远程图片编辑页占位不加载；GIF 取首帧；无拖拽缩放。
- **1MB**：打开 2.3s/输入 56.5ms 波动，优化记 backlog；P-051（表格网格/命中）/P-052（降级缓存戳）沿用。

## 下一步（新会话从这里开工）

1. **所有者实机验收 Phase-10 / W6 排版对齐**：对照 `AGENTS.md` 与 `tmp/samples/sample.md` 检查各块观感、
   滚动/输入/IME/右键菜单/面板/保存保真，裁决已知边界。
2. 验收后有修改：重跑 `cargo xtask selfcheck --perf --shots`；必要时重建安装版（沿用 0.1.0 版本号）。
3. 后续 backlog：编辑页查找/替换、列表续行缩进/引用续段/块类型转换、行内公式“光标进入”、1MB 优化、
   行内 HTML 样式、宽表横滚、HTML 样式预览、统一预览与编辑排版层（roadmap §3.3）。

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
