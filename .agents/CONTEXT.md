# 会话交接接口

- 更新：2026-12-28 · 会话主题：**Q-226 代码块与 Mermaid 卡片外观与交互统一（实现完成 + 验收反馈修正，待验收）** · 分支 `main`
- 下一轮首项：**等待所有者实机验收 Q-226**（方案 `docs/design/plans/q-226-code-block-mermaid-chrome.md`；§7 开放问题按默认执行、仍待确认：Mermaid 换行=按列宽缩放适配 / 横滚=自然宽度、Mermaid 可折叠、源码入口在统一顶栏、折叠状态不跨会话持久化、语言名保留原最小宽 56z）。验收通过后按流程重建安装版（`cargo build --release -p aimio --locked --offline` → `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe installer\aimio.iss` → `dist\aimio-0.1.1-setup.exe`，版本 0.1.1 不升），再同步 roadmap 验收行/CHANGELOG；若有反馈按反馈调整。**未推送**；push / 发布须所有者明确要求。
  如验收后无后续：处理 roadmap §3.1 剩余 17 个 200~299 函数清理或其它 backlog。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.1**（本轮未升）；仓库 `qingbird1983/Aimio`（public）；`v0.1.1` 正式版已发布（[Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.1)）。
- **Q-226 已实现、待所有者验收（2026-12-28，本地提交，未推送、未重建安装版）**：
  - 代码块折叠：`code_collapsed` 目标集合 + 每帧 `motion::fold(("code-fold", block.id))` + `BlockUiState.code_folded: u16` 量化进度进缓存键；折叠只留顶栏、复制仍取全文；编辑折叠移出块内光标、键盘进入折叠块自动展开；Mermaid 折叠同步收起源码卡。
  - 顶栏：去常态底色/去发丝分隔线；保留悬停底色 `code_pill_hover`（`BlockChrome.fill: Option<Color>`、`UiState.lang_hover` + `query::language_hover_at`）；横滚/自动换行文案与图标互换（自动换行=`Text`+「自动换行」悬停显；横向滚动=`ArrowLeftRight`+「横向滚动」常显蓝）；复制成功=绿色 `Check`+「已复制」，无常态底；删除 `code_header_divider`/`code_active_pill_fill` token。
  - 悬停焦点环：`LaidBlock.hover_ring`（1px 像素对齐圆角 `ui_accent`，场景按 `block_hover` 发射，不重排）。
  - Mermaid 统一卡片（`typeset/diagram_card.rs` + `typeset/code_card.rs` 公共骨架）：预览/编辑/分栏/译文卡片顶栏（语言名、折叠、换行/横滚、复制、放大 `CodeZoom`），编辑另保留源码按钮；换行=按列宽缩放适配、横滚=自然宽度 + `ScrollRegion`；放大复用共享 `open_media_zoom_in` 打开 lightbox；`media_hover`/`finish_block_chrome` 跳过 Mermaid；解析失败仍走原回退路径。
  - 验收反馈修正（2026-12-28，所有者两张截图反馈）：① 编辑页 Mermaid 展开源码改为**卡片内联**：图在上源码在下，卡片向下扩大，中间 1px 常规发丝分隔线 `code_border`（非蓝色），整卡单一 `Border` + 等高 `hover_ring`（源码激活整卡 accent，分隔线保持常规灰）；源码区复用 `layout_source_card(..., inline=true)`，不画独立卡底/边框；app 编辑覆盖层跳过 Mermaid 媒体槽环。② 横向滚动容器根因修正：代码块 `ScrollRegion` 覆盖卡片正文整宽（含左右内边距）直到卡片底（含 `code_bottom`），`content_w = code_left + line_w + code_right`，cpui 横滚条落于底部留白、贴块下边不压末行；宽表块底预留 12px 滚动条区；规则写入 `layout-standards.md` §4。
  - 新测试：`crates/aimio-markdown/tests/q226_code_mermaid.rs`、app `reading_base/tests_q226.rs`、`richtext/tests_phase22.rs`/`tests_m2a.rs` 新增项；文档同步 `visual-baseline.md` §2、Phase-22 边界注记、方案状态、roadmap、CHANGELOG。
- Phase-27 已验收封存（Q-225-A/B，2026-12-28 所有者实机验收通过；安装版已重建 `dist\aimio-0.1.1-setup.exe` 8,490,647 B；详见 CHANGELOG 与 roadmap §1.1/§4）。
- Q-224（长函数清理）、Q-223（测试并行恢复）已验收封存；v0.1.1 已发布（细节见 CHANGELOG / roadmap）。

## 自验（2026-12-28，Q-226 实现收尾，证据分级）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo test --workspace --locked --offline --no-fail-fast`（1338 passed / 0 failed / 1 ignored）；`scripts/check-size`（通过；提醒：活文档 153>150 软上限、briefs 82>30、tmp>20）；`scripts/check-secrets`（通过，391 文件）；离屏截图自查：编辑页（`wysiwyg`）Mermaid 展开源码为单卡大蓝框 + 常规分隔线，预览页（`preview`）代码块横滚条贴卡片底边不压末行（临时 shot 副本已删除）。
- **not run**：所有者实机走查验收；安装版重建（待验收通过后）；`git push` / 发布。
- **failed**：无。

## 风险 / 待留意

- 本轮代码与文档改动已本地提交，**未推送**；建分支、push、发布须所有者明确要求。
- Q-226 开放问题按默认执行；若所有者不认可其中任一项（Mermaid 折叠/源码入口/换行角滚语义/折叠不持久化/语言名原最小宽），改动集中在 `typeset/code_card.rs`、`typeset/diagram_card.rs` 与 app 的 `code_collapsed` 集合处理。
- Q-226 注意：动画帧每帧按 `code_folded` 重排（与媒体源码 `source_reveal` 同模式）；新增视觉引用用 `code_pill_hover` / `code_header_ink` / `code_active_pill_ink` / `code_copied_ink`（已删 `code_header_divider` / `code_active_pill_fill`）；`typeset/code.rs`、`code_card.rs`、`diagram_card.rs`、`reading_base/tests_q226.rs` 均在 600 行内。Mermaid 内联源码只在 `editing && diagram_open && ui.source_reveal > 0` 生效；`finish_block_chrome` 对 Mermaid 槽整体跳过（勿再走独立源码卡）。宽表横滚高度比旧值多 12px（预留滚动条区）。
- cpui 快照补丁累计 13 文件/两组（焦点环宽度 + 运行时换字体），升级上游须按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放并跑门禁。
- 上轮保留教训：P-072（拆函数同步算体量/守卫）、P-073（Windows 8.3 短名）、P-010/P-049（系统剪贴板）、P-070（唯一活文档 `RichDoc` 保留）、`ui::clipboard_text`、`background_pending()` 条件等待；check-size 常驻提醒 briefs(82>30)、tmp(>20)、活文档 153>150。
