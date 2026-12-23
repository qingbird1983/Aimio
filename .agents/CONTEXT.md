# 会话交接接口

- 更新：2026-12-23 · 会话主题：**cpui 官方语法对齐全面排查（报告 32，待所有者确认后再重构）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-196 已验收**（提交 `20370b3` 显示修复 → `1096a9d` 缩略图性能）：
  - 图片扁平无阴影/无底色（移除 cpui 元素 `.shadow` 与自绘影层；visual-baseline 已同步）。
  - SVG 改 `resvg 0.49` 完整解码并后台光栅为 RGBA 位图，走 `SceneAsset::Raster` + 官方 `ui.image`；
    删除自研 SVG 子集、`svg_paint.rs`、`SceneAsset::Svg`/`ImageContent::Svg` 与直接 `roxmltree` 依赖；
    `docs/design/adr/ADR-0021-resvg-svg-rendering.md` / `docs/design/research/31-svg-rendering-gap.md` / `licenses/resvg/` / 依赖表已登记。安全：不读本地文件不联网，仅 data URL 位图。
  - 缩略图/拖宽性能：SVG 按显示宽度（`ScaleTo`）光栅 + 进程级 32MiB 内容哈希 LRU 缓存 + 宫格后台预取
    线程预热本地 SVG（512px）；不再在 UI 线程重复解析/光栅大 SVG。
  - 所有者实机验收通过（四项显示正确、宫格缩略图基本流畅）；安装版已重建
    `dist\aimio-md-0.1.0-setup.exe`（8,032,853 B，2026-12-23 20:30，0.1.0 未升）。
- 既有 Q-195 目录栏已验收（提交 `7c6b1d5` → `7d2e2c0`）。

## 证据 / 门禁

- 本轮：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、Git Bash 版 `scripts/check-size` / `scripts/check-secrets` 全通过
  （check-size 仅既有 briefs/tmp 两提醒）。
- `cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss` 成功（3m51s + 3.95s）。
- 实机截图：`tmp/shots/q196-readme.png`、`q196-readme-lower.png`、`q196-samples.png`、`q196-gallery-svg4.png`。

## 下一步

- **待所有者确认**：`docs/design/research/32-cpui-official-syntax-audit.md` §8 决策点（文件对话框回官方/保留 rfd；宫格卡片/侧栏树/目录面板/标题栏自绘外观去留；转场快照去留；模型对话框 `dialog` vs `sheet`；文档阅读区色板边界）。确认后按报告 §7 的 R1~R6 分阶段立项重构；本轮只出报告，未改任何代码。
- 其余按 roadmap §3 backlog 排期（报告 32 已登记 backlog）。
- 遗留边界（ADR-0021）：SVG 按显示宽度/2× 光栅（lightbox 3× 可能略糊）、`@media` 按亮色、CSS `@font-face`
  不加载（未知字体回退无衬线 UI 字体）。

## 风险 / 待留意

- `resvg 0.49` 带第二套 `harfrust/skrifa` 与约 60 包闭包（安装包增至 8.03MB），已登记依赖与许可。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；本仓 plinth 适配仅旧 Apache 快照。
- 图片不要再加 cpui 元素 `shadow`（圆角方角残影）或自绘实心阴影层（透明图透底）；缩略图路径不要
  在 UI 线程跑重 SVG 光栅，保持按显示宽度 + 共享缓存 + 预取预热。
- 注：本机 `bash` 是 WSL 占位，须用 `C:\Program Files\Git\bin\bash.exe` 跑脚本。
