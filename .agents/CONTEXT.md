# 工作上下文交接卡

- 更新：2026-12-31 · 会话主题：**Q-251 文件夹卡片盖板透明渐变修复（待验收）** · 当前分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.4（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- Q-251 已提交：修复文件夹卡盖板（玻璃前片）透明渐变不显——绘制拆两层（底层灰盖+纸堆 → 缩略内容 → 上层口袋+高光+文字），前纸缩略区不再裁到口袋上缘，暗色玻璃基色取原版独立 `#2C2C2E`。**待所有者实机验收**。
- v0.1.4 已发布：本地安装版 `dist\aimio-0.1.4-setup.exe` 8,792,349 B（版本 0.1.4 未升）；Actions runner 曾阻塞，手动发布。上一轮 Q-247~Q-250 已验收。

## 下一轮（按优先级）

1. 所有者实机验收 Q-251；验收通过后按惯例重建安装版（版本号不升）并回填 roadmap 已完成行。
2. 其余待办见 roadmap §3 Backlog；Q-246 图片批注待立项、Q-241 遗留待裁决。

## 自验（本轮）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace --no-fail-fast` 全绿（零 failed）。
- **passed**：`shot` 离屏自查 gallery 文件夹卡亮/暗两套（`tmp/shots/gallery-folder-light.png` / `gallery-folder-dark.png`），口袋上端可见内容透出。
- **passed**：`scripts/check-size`（仅既有活文档软上限 WARN）/ `scripts/check-secrets`。
- **not run**：所有者实机目测验收；安装版重建。
