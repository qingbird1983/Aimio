# 会话交接接口

- 更新：2026-12-23 · 会话主题：**Q-196 图片四项问题修复（扁平无阴影 + resvg 完整 SVG 解码，待实机验收）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-196 已实现待验收**（见 [ADR-0021](docs/design/adr/ADR-0021-resvg-svg-rendering.md) / [调研 31](docs/design/research/31-svg-rendering-gap.md)）：
  - 图片扁平化：移除 cpui 元素 `.shadow` 与自绘阴影层，无底色/无投影；visual-baseline 已同步。
  - SVG 改 `resvg 0.49` 后台光栅为 RGBA 位图，走 `SceneAsset::Raster` + 官方 `ui.image`；删除自研
    SVG 子集、`preview/svg_paint.rs`、`SceneAsset::Svg`/`ImageContent::Svg` 与直接 `roxmltree` 依赖；
    原语样本（shields/Awesome/GitRanks/Star History）离线探针渲染通过。
  - 缩略图/拖拽性能回归已修：SVG 按显示宽度（`ScaleTo`）光栅、进程级内容哈希位图缓存、
    宫格后台预取线程预热本地 SVG（512px），不在 UI 线程重复解析/光栅大 SVG；待实机确认宫格入场与拖宽流畅。
  - 安全边界：`usvg` `resolve_string` 置空（不读本地/不联网），仅 data URL 内嵌位图；未知字体回退无衬线 UI 字体。
  - 待所有者实机打开 ArcMD README 目测四项；验收后按授权重建安装版。
- 既有 Q-195 目录栏已验收（提交 `7c6b1d5` → `7d2e2c0`），安装版 `dist\aimio-md-0.1.0-setup.exe` 为 2026-12-23 18:07 构建。

## 证据 / 门禁

- 本轮：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、Git Bash 版 `scripts/check-size` / `scripts/check-secrets`（以最终复跑为准）。
- 未跑：应用内视觉 shot（离线探针目测样本通过；实机待所有者）；未重建安装版（未到验收）。
- 注：本机 `bash` 是 WSL 占位，须用 `C:\Program Files\Git\bin\bash.exe` 跑脚本。

## 下一步

- 所有者实机验收四项（重点：图片无阴影/无底色、徽章 logo/渐变完整、GitRanks 亮底头像、Star History 文字不重叠）。
- 验收通过后：重建安装版、提交状态更新 roadmap Q-196 到已完成、CHANGELOG 标记验收。
- 遗留边界（已写 ADR-0021）：SVG 2× 光栅（lightbox 3× 可能略糊）、`@media` 按亮色、CSS `@font-face` 不加载。

## 风险 / 待留意

- `resvg 0.49` 带第二套 `harfrust/skrifa`（编译时长/二进制增量），已登记 standards/02 附录 A、`licenses/resvg/`、
  `THIRD-PARTY-NOTICES.md`。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路，禁止复制代码；本仓 plinth 适配仅旧 Apache 快照。
- 图片阴影规范已改扁平；不要再加回 cpui 元素 `shadow`（圆角方角残影）或自绘实心阴影层（透明图透底）。
