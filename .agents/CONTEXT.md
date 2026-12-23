# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Q-198 审计 33 修复已验收通过、安装版已重建（0.1.0 未升），无未决项** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **审计 33 全流程闭环（本会话验收）**：报告落盘（`81070cc`）→ 批次 A 行为修复（`4a32afe`，
  Must 3 / Should 5 / Nice 2，含 6 条新回归测试）→ 批次 B 代码卫生（`f027f6e`，纯重构）→
  **所有者验收通过** → 重建安装版（0.1.0 未升）。
  - 报告：[调研 33](docs/design/research/33-ponytail-audit-2026-12-24.md)。
  - 行为口径提醒：媒体缓存判定改为 `ImageContent::covers`/`stored_width`（拉宽窗口触发更多重解码
    属正确行为）；注入式远程缓存随 switch_to/clear_document 置换。
- 已知并行偶发（既有登记，与本轮无关）：`tests/layout.rs::translation_refills_translated_text`
  偶发 5s 超时、`w5_table_lightbox` 偶发文档未落地；单跑均通过。

## 证据 / 门禁

- 修复轮门禁全绿：fmt / clippy -D warnings / 全量测试 998 通过 / check-size / check-secrets（333 文件）。
- 验收后动作：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
  `dist\aimio-md-0.1.0-setup.exe`；文档记录提交见 `git log`。

## 下一步

- 无未决项。backlog §3.1 代码卫生剩余 200~450 行函数约 22 个，按「一个函数一提」分批，
  优先 `richtext/context_menu.rs render`（416）——**未指派，待所有者安排**。

## 风险 / 待留意

- 图片不要再加 cpui 元素 `shadow`；缩略图路径不要在 UI 线程跑重 SVG 光栅（Q-196 既有口径不变）。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；`bash` 用 Git Bash 路径。
- 注：check-size 的 briefs（82>30）/tmp（224>20）为既有限制提醒，待沉淀清理。
