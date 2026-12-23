# 会话交接接口

- 更新：2026-12-23 · 会话主题：**Q-196 图片渲染四项问题排查（阴影修复待验收；SVG 引擎升级待立项）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-196 进行中**（已提交，见 `git log`）：
  - 四项问题根因已定位并写入 [调研 31](docs/design/research/31-svg-rendering-gap.md)：四角方点是图片容器用 cpui
    元素 `.shadow` 在圆角处留方形残影；徽章/贡献墙/Star History 是 SVG 引擎窄子集（渐变近似纯色、`<image>`/
    `clipPath`/`mask`/`filter` 忽略、CSS `@media`/`display` 未支持、`textLength`/tspan/旋转文字缺失）。
  - 阴影修复已实现：`crates/aimio-app/src/md_base/paint.rs` 图片容器改自绘 2 层圆角微影，去元素 shadow；
    待所有者实机验收。
  - SVG 引擎补齐建议按 Phase 立项（解析→离屏光栅 RGBA→缓存；字形端口；真实 SVG 样本回归），待所有者确认范围。
- 既有 Q-195 目录栏已验收（提交 `7c6b1d5` → `7d2e2c0`），安装版 `dist\aimio-md-0.1.0-setup.exe` 为 2026-12-23 18:07 构建。

## 证据 / 门禁

- 本轮：`cargo fmt --all -- --check`、`cargo clippy -p aimio-app --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、Git Bash 版 `scripts/check-size` / `scripts/check-secrets` 全通过
  （check-size 仅 briefs 82>30 与 tmp 191>20 两项既有提醒）。
- 未跑：视觉 shot 自查（阴影改动较小，等待所有者实机目测）；未重建安装版（未到验收）。
- 注：本机 `bash` 是 WSL 占位，须用 `C:\Program Files\Git\bin\bash.exe` 跑脚本。

## 下一步

- 所有者实机确认图片四角阴影修复；决定 SVG 引擎完整升级（建议 Phase）是否立项及优先级。
- 采样 SVG 在临时目录（可重下）：shields / Awesome / GitRanks / Star History 等，URL 见调研 31。

## 风险 / 待留意

- 当前 plinth 仓库为 GPL-3.0-or-later，只能读思路，禁止复制/翻译/结构性照搬；本仓 plinth 适配仅限旧
  Apache-2.0 快照（高亮/公式/Mermaid），不含 SVG。
- 图片自绘阴影为 2 层紧贴圆角微影（weights 0.28/0.42，grow 3/1，下移 2，×z）；若观感不合适只调
  `paint.rs` 的 `IMAGE_SHADOW_LAYERS` / `IMAGE_SHADOW_DROP`。
- 现有 SVG 引擎在补齐前仍会错误渲染复杂远程 SVG（未回退占位），报告与截图归因已记录，勿再零散打补丁冒充完整支持。
