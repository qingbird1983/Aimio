# 会话交接接口

> 模板文件：每轮会话末尾**重写**，不追加式累加（不超过 150 行，规则见 `.agents/README.md`）。

- 更新：2026-12-20 · 会话主题：**Q-165 图片 / 徽标识别与圆角（待所有者验收）** · 分支 `main`。

## 当前状态（以 roadmap 为准）

- 治理级别：T2（标准）· 模板版本：v2.1；Phase-1~11、Q-154~Q-164 已闭环；当前版本 0.1.0 未升版。
- Phase-11 已由所有者验收通过（2026-12-20），安装版 `dist/aimio-md-0.1.0-setup.exe`（7,213,816 B，
  0.1.0 未升）已构建；W0~W5 提交于本地 `main`（未推送）。
- **Q-165（本轮，AI 自测通过、待所有者验收）** —— 图片 / 徽标识别与圆角：
  - 远程图片 URL 发送前百分号编码非 ASCII / 空格 / 不安全字符（`aimio-update/src/remote_image.rs`
    `encode_url`，保留已有 `%XX`）→ 修复 shields.io emoji/中文徽章 HTTP 400。
  - SVG 子集：新增 `svg/color.rs`（`#RGB/#RGBA/#RRGGBB/#RRGGBBAA`、`rgb()/rgba()` 逗号/空白/百分比/
    斜杠 alpha、更多 CSS 命名色）；未知 paint 沿用继承值而非整图失败；`<rect rx/ry>` 圆角轮廓
    （`geom::rounded_rect_points`）。
  - 圆角：预览 SVG/徽章包裹 `rounded` + `overflow_hidden` 容器；编辑页矢量图改走叠加层圆角容器
    （`image.rs::overlay`，`paint_image` 不再画矢量，aria label 保留）；`image_corner_radius` =
    `min(8z, 短边 20%)`（小徽章不被裁成胶囊）；位图既有 8z 圆角不变；lightbox 不变。
  - HTML `<table>` 单元格图片：`<td>` 内 `<img>`/`<picture>`/链接包裹图片不再降级为 alt 文本，按块
    渲染（支持 px/% 宽度、图文上下排）；列宽支持 `<td width="%">` 份额与 `<th width="px">`/图片固定宽
    下限；`render_html_table` 拆到 `preview/html/table.rs`（mod 约 430 行）。cc-haha `README.md`
    功能预览/赞助商/打赏表格实测正常（`tmp/shots/cc-haha-tables2.png`）。
  - 实测 cc-haha `README.en.md`：全部 shields 徽章与 repostars 星图下载并渲染成功；样张见
    `tmp/shots/cc-haha-after1.png`、`tmp/shots/media-after.png`（tmp 不入库）。
  - 修复滚动图片反复"加载中"：cpui 粗测 pass 的 `available_width` 为整窗宽，与最终 pass（正文列宽/
    单元格内宽）不同 → 同一图两套 `max_px` 解码、大图挤爆 16MiB 缓存触发淘汰瀑布。现
    `stable_content_width` 按正文列宽封顶、表格图片经 `ImageOptions.available`/`img::render_image_in`
    按单元格内宽显式求值（`render_html_image` 增 `available` 参数），两遍 key 一致。用 Harness
    1.5 倍缩放复现：修复前滚动 miss 98 / 淘汰 79 条，修复后 miss 15（唯一本地图数）/ 0 淘汰。
  - 已知未做：shields social 徽章的 `<image>` 内嵌 data-URL logo 仍跳过（无图标）；emoji 字形依赖
    本机字体；lightbox 未加圆角；其他文档遇到的新 SVG 特性待后续示例逐个适配。

## 关键交付与证据（Q-165）

- 测试：`aimio-update` `encode_url_percent_encodes_non_ascii_space_and_unsafe_characters`；
  `aimio-app` SVG 单测 `rgba_and_eight_digit_hex_colors_parse_without_failing_the_doc`、
  `rounded_rect_rx_ry_samples_corner_arcs`、`html_table_cells_keep_images_widths_and_text`、
  `decode_width_is_stable_across_measure_and_final_passes`；Harness 集成测试
  `svg_image_canvas_is_clipped_to_rounded_corners`、`editor_vector_image_renders_in_rounded_overlay`、
  `html_table_cell_images_render_with_declared_widths`（`tests/diagrams_images.rs`，8 passed）。
- 全量门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D
  warnings`、`cargo test --workspace --locked` 全通过；`scripts/check-size`（仅 briefs/tmp 软提醒）
  与 `scripts/check-secrets` 通过（用 Git Bash 执行：`& 'C:\Program Files\Git\bin\bash.exe'
  scripts/check-size`，本机无 WSL bash）。
- 未重跑 `cargo xtask selfcheck --perf --shots`（本轮无性能敏感改动，已用 shot 样张自查图片渲染）。

## 已知边界与待核对项

- 无障碍：编辑区为单 canvas `MultilineTextInput`；自绘 chrome 透明按钮提供 Role::Button/aria/
  tooltip 但非 Tab 焦点控件；lightbox 保持原样。
- Phase-11 遗留：200KB steady/scroll/type p95 1.56/3.90/9.98ms 略高于 Phase-10 基线但预算内；
  1MB heavy 输入 p95 ~54~65ms 为已知边界；单元格 `<br>` 在锁定阅读预览渲染为空格；见
  `docs/design/specs/phase-11/report.md`。
- SVG 子集仍忽略：`<image>`、`clipPath`/`mask`/`filter`（shields 圆角靠 rect rx + 外层圆角补齐）、
  `textLength`、字形权重；未知 transform 仍报错（可后续放宽为忽略）。
- 待所有者验收 Q-165 后：更新 roadmap 状态为 ✅ 并构建安装版（默认不升版本号）。

## 工作习惯提醒

1. 开工先读本文件与 roadmap；改代码前读对应区域 AGENTS/README 与官方文档。
2. 闭环节奏：每批改完跑 fmt/clippy/test/check-size/check-secrets；大改重跑 `xtask selfcheck --perf --shots`。
3. 提交授权边界：自测合格后主动 commit；推送/分支/PR/发布须所有者明确要求；安装版经所有者验收合格后
   主动构建（默认不升版本号）。
