# 工作上下文交接卡

- 更新：2026-12-31 · 会话主题：**Q-251 文件夹卡盖板透明渐变修复验收通过 + 安装版重建** · 当前分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.4（已发布，版本号未升）**；仓库 `qingbird1983/Aimio`（public）。
- Q-251 验收通过（2026-12-31 所有者实机确认透明渐变生效）：文件夹卡绘制拆两层（底层灰盖+纸堆 → 缩略内容 → 上层口袋+高光+文字）、前纸缩略区延伸至口袋之下、暗色玻璃基色取原版 `#2C2C2E`；已回填 roadmap 已完成表。
- 本地安装版已重建：`dist\aimio-0.1.4-setup.exe` 8,794,292 B（FileVersion/ProductVersion 0.1.4），SHA-256 `B1805DE1B9DF62B311F97AC05071A0ADBA5C38346D0B270CE10AFE4F2F4FFD50`。

## 下一轮（按优先级）

1. 其余待办见 roadmap §3 Backlog；Q-246 图片批注待立项、Q-241 遗留待裁决。
2. Actions runner 恢复后可重跑受影响 workflow。

## 自验（本轮）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace --no-fail-fast` 全绿。
- **passed**：`shot` 离屏自查亮/暗两套；`scripts/check-size` / `check-secrets`。
- **passed（实机验收）**：所有者 2026-12-31 确认透明效果恢复。
- **passed（本地安装版）**：release 构建 → ISCC → `dist\aimio-0.1.4-setup.exe` 8,794,292 B。
