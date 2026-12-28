# 会话交接接口

- 更新：2026-12-28 · 会话主题：**Q-226 代码块与 Mermaid 卡片外观与交互统一（已验收封存，安装版已重建）** · 分支 `main`
- 下一轮首项：**Q-226 已验收封存**（方案 `docs/design/plans/q-226-code-block-mermaid-chrome.md` A1–A9 全勾，§7 开放问题随验收按默认口径确认）。可处理 roadmap §3.1 剩余 17 个 200~299 函数清理、其它 backlog，或等所有者要求 `git push` / 发版。
  本轮验收提交仅本地，**未推送**；push / 发布须所有者明确要求。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.1**（本轮未升）；仓库 `qingbird1983/Aimio`（public）；`v0.1.1` 正式版已发布（[Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.1)）。
- **Q-226 已验收封存（2026-12-28 所有者实机验收通过，安装版已重建）**：
  - 代码块折叠（`motion::fold` 统一动效、`code_folded` 进缓存键、折叠只留顶栏、编辑折叠移光标/键盘进入展开、Mermaid 折叠收源码卡）；顶栏去常态底/去分隔线/横滚与自动换行文案图标互换、悬停底色保留；代码家族悬停 1px 蓝色发丝焦点环；Mermaid 统一卡片（横滚自然宽度/放大 lightbox/编辑源码入口）。
  - 验收反馈修正（所有者两张截图）：① 编辑页 Mermaid 展开源码改为卡片内联——图在上源码在下，卡片向下扩大，中间 1px 常规发丝分隔线 `code_border`（非蓝色），整卡单一 `Border` + 等高 `hover_ring`（源码激活整卡 accent）；源码区复用 `layout_source_card(..., inline=true)`，`finish_block_chrome` 跳过 Mermaid 槽，编辑覆盖层跳过 Mermaid 媒体槽环。② 横向滚动容器根因修正：代码块 `ScrollRegion` 覆盖卡片正文整宽直到卡片底（含 `code_bottom`），`content_w = code_left + line_w + code_right`，横滚条落于底部留白贴块下边不压内容；宽表块底预留 12px 滚动条区；规则记入 `layout-standards.md` §4。
  - 新测试：`crates/aimio-markdown/tests/q226_code_mermaid.rs`、app `reading_base/tests_q226.rs`、`richtext/tests_phase22.rs` 等；文档同步 `visual-baseline.md`、Phase-22 边界注记、方案（已验收 A1–A9 全勾）、roadmap、CHANGELOG。
- Phase-27 已验收封存（Q-225-A/B，2026-12-28；安装版曾重建 8,490,647 B）；Q-224、Q-223 已验收封存；v0.1.1 已发布（细节见 CHANGELOG / roadmap）。

## 自验（2026-12-28，Q-226 验收收尾，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo test --workspace --locked --offline --no-fail-fast`（1338 passed / 0 failed / 1 ignored）；`scripts/check-size`（通过；提醒：活文档 153>150 软上限、briefs 82>30、tmp>20）；`scripts/check-secrets`（通过，391 文件）；离屏截图自查（编辑页 Mermaid 源码同卡单框 + 常规分隔线、预览页代码块横滚条贴卡片底边）；所有者实机验收通过；安装版重建：`cargo build --release -p aimio --locked --offline`（4m03s，`target\release\aimio.exe` 22,728,704 B @ 2026-12-28 19:43:11）→ `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe installer\aimio.iss`（5.093s）→ `dist\aimio-0.1.1-setup.exe` 8,501,150 B @ 19:43:26（版本 0.1.1 未升）。
- **not run**：`git push` / 发布新 Release（须所有者明确要求）；未做 `govern.py verify`（本轮未改治理文件；如需可补跑）。
- **failed**：无。

## 风险 / 待留意

- 本轮验收文档提交仅本地，**未推送**；建分支、push、发布须所有者明确要求。
- Q-226 视觉口径：代码家族顶栏常态无底色、悬停 `code_pill_hover`；分隔线只用常规 `code_border`（勿做成蓝色）；Mermaid 源码内联只在 `editing && diagram_open && ui.source_reveal > 0` 生效，`finish_block_chrome` 对 Mermaid 槽整体跳过；已删 `code_header_divider`/`code_active_pill_fill`，新增引用用 `code_pill_hover`/`code_header_ink`/`code_active_pill_ink`/`code_copied_ink`。
- 宽表横滚高度比旧值多 12px（底部滚动条预留区）；新增横向滚动区按 `layout-standards.md` §4 容器口径（覆盖完整可视区 + 底部留白），勿以内容高度作为容器高。
- `typeset/code.rs`、`code_card.rs`、`diagram_card.rs`、`media_card.rs`、`reading_base/tests_q226.rs` 均在 600 行内（`media_card.rs` 约 596 行，后续扩展先拆）。
- cpui 快照补丁累计 13 文件/两组（焦点环宽度 + 运行时换字体），升级上游须按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放并跑门禁。
- 上轮保留教训：P-072（拆函数同步算体量/守卫）、P-073（Windows 8.3 短名）、P-010/P-049（系统剪贴板）、P-070（唯一活文档 `RichDoc` 保留）、`ui::clipboard_text`、`background_pending()` 条件等待；check-size 常驻提醒 briefs(82>30)、tmp(>20)、活文档 153>150。
