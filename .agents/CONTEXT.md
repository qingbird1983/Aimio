# 会话交接接口

> 模板文件：每轮会话末尾**重写**，不追加式累加（不超过 150 行，规则见 `.agents/README.md`）。

- 更新：2026-12-20 · 会话主题：**Q-165 验收通过 + 安装版构建** · 分支 `main`。

## 当前状态（以 roadmap 为准）

- 治理级别：T2（标准）· 模板版本：v2.1；Phase-1~11、Q-154~Q-165 已闭环；当前版本 0.1.0 未升版。
- **Q-165 已由所有者验收通过（2026-12-20）**，提交于本地 `main`（未推送）：
  - `e47cab8`：远程图 URL 非 ASCII/空格/不安全字符百分号编码（修 shields.io emoji 徽章 HTTP 400）；
    SVG 颜色支持 4/8 位 hex alpha、`rgba()`/`rgb()` 现代语法与更多命名色，未知颜色忽略不再整图失败；
    `<rect rx/ry>` 圆角轮廓；预览 SVG 与编辑页矢量图包裹圆角裁剪容器（`image_corner_radius` 短边 20% 封顶）。
  - `4abe481`：HTML `<table>` 单元格内 `<img>`/`<picture>`/链接包裹图片按块渲染（px/% 宽、图文上下排、
    `<td width="%">` 份额与 `<th width="px">`/图片固定宽下限）；`render_html_table` 拆至
    `preview/html/table.rs`（mod.rs 439 行）。
  - `b622d73`：修复滚动图片反复"加载中"——cpui 粗测 pass 的 `available_width` 为整窗宽导致同一图按
    两套 `max_px` 解码、挤爆 16MiB 缓存；`stable_content_width` 按正文列宽封顶、表格图片经
    `ImageOptions.available`/`img::render_image_in` 按单元格内宽显式求值；`md_image` 测试拆到
    `mod_tests.rs` 守 600 行。
  - 验收后已构建安装版：`cargo build --release -p aimio --locked`（3m40s）→
    `ISCC.exe installer\aimio-md.iss`（3.67s，ISCC 路径见 `local/paths.md` 的 Inno Setup 6 行）→
    `dist/aimio-md-0.1.0-setup.exe`（**7,223,028 B**，exe 版本 0.1.0，未升版）。
- 下一步待所有者指定范围（backlog 见 roadmap）；除非被要求，不推送、不升版本号。

## 关键交付与证据（Q-165）

- 测试：`aimio-update` `encode_url_percent_encodes_non_ascii_space_and_unsafe_characters`；
  `aimio-app` 单测 `rgba_and_eight_digit_hex_colors_parse_without_failing_the_doc`、
  `rounded_rect_rx_ry_samples_corner_arcs`、`html_table_cells_keep_images_widths_and_text`、
  `decode_width_is_stable_across_measure_and_final_passes`；Harness 集成测试
  `svg_image_canvas_is_clipped_to_rounded_corners`、`editor_vector_image_renders_in_rounded_overlay`、
  `html_table_cell_images_render_with_declared_widths`（`tests/diagrams_images.rs`）。
- 全量门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D
  warnings`、`cargo test --workspace --locked`（`aimio-app` lib **425 passed**）全通过；
  `scripts/check-size`、`scripts/check-secrets` 通过（本机用 Git Bash 执行：
  `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`）。
- 滚动复现（实测 cc-haha README.md，1.5 倍缩放 Harness）：修复前滚动一轮缓存 miss 98 次/淘汰 79 条，
  修复后 miss 15 次（唯一本地图片数）/ 0 淘汰、无 loading 重现。
- 样张（tmp 不入库）：`tmp/shots/cc-haha-tables3.png`（功能预览/赞助商/打赏表格）、
  `tmp/shots/cc-haha-after1.png`、`tmp/shots/media-after.png`（徽章/星图）。

## 已知边界与待核对项

- SVG 子集仍忽略：`<image>`（shields social 徽章内嵌 data-URL logo 无图标）、`clipPath`/`mask`/
  `filter`、`textLength`、字重；emoji 字形依赖本机字体；lightbox 未加圆角；其他文档新特性待后续示例适配。
- HTML 表格：单元格内图文固定"图在前、文在后"；不支持嵌套 table、colspan/rowspan、`<col width>`。
- 无障碍：编辑区为单 canvas `MultilineTextInput`；自绘 chrome 透明按钮提供 Role::Button/aria/
  tooltip 但非 Tab 焦点控件。
- Phase-11 遗留：200KB steady/scroll/type p95 1.56/3.90/9.98ms 略高于 Phase-10 基线但预算内；
  1MB heavy 输入 p95 ~54~65ms 为已知边界；单元格 `<br>` 在锁定阅读预览渲染为空格；见
  `docs/design/specs/phase-11/report.md`。

## 工作习惯提醒

1. 开工先读本文件与 roadmap；改代码前读对应区域 AGENTS/README 与官方文档。
2. 闭环节奏：每批改完跑 fmt/clippy/test/check-size/check-secrets；大改重跑 `xtask selfcheck --perf --shots`。
3. 提交授权边界：自测合格后主动 commit；推送/分支/PR/发布须所有者明确要求；安装版经所有者验收合格后
   主动构建（默认不升版本号）。
