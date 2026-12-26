# 会话交接接口

- 更新：2026-12-26 · 会话主题：**Q-201-A 锚定输入浮层统一宿主 + 链接/Callout/代码语言迁移（已实现，待所有者实机验收）** · 分支 `main`
- 下一轮方案：[Q-201 统一浮层宿主与编辑辅助面板浮层化](../docs/design/plans/q-201-unified-overlay-host.md)（已确认口径）

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-201-A 已实现待所有者实机验收（2026-12-26）**：方案定稿并同步 roadmap（Q-201-A 进行中 / Q-201-B 待接）、`component-standards` §5/§9/§10、`motion-standards`、`editing-flow-checklist`、调研 34 现状补充。所有者已确认：先 A（链接/Callout/代码语言）后 B（查找替换）；外点/Esc 取消关闭并回焦编辑器、外点不穿透；只收锚定输入浮层（菜单/下拉/右键/模态留 Q-204）；查找条 B 轮贴编辑区右上角。
- **实现落点**：
  - `ui/anchor_overlay.rs`：`prime` 每帧推进 `motion::panel` 入场进度（关闭态也推进）；`show` 用 cpui 官方 `Place::Anchored { side: Bottom, align: Center }`（下方优先、下方不足翻上、窗口 4px 避让）+ 全屏透明 `Place::Fill` 遮罩吃外点 + 统一消费 Esc；视觉 `surface`/1px `border`/`radius_lg`/`shadow(16,4)`；入场 opacity 淡入（`reduce_motion` 直显）。业务状态/校验/事务/一步撤销仍由各面板持有。
  - `richtext/panels.rs`：每帧 prime + 按面板状态算锚点渲染；链接锚点=选区包围盒/光标行，Callout/代码语言=所属块顶（窗口坐标）；在正文画布与其余编辑覆盖层之后渲染。`richtext/mod.rs` 删除流内顶部条 `render_bar` 调用。
  - `links.rs`/`callout_bar.rs`/`lang_bar.rs` 迁为锚定浮层（链接纵向三字段 + 页脚 ghost 取消/primary 应用；语言标签 + 输入 + 同款页脚）；`bar.rs` 只留 `labeled_field`/`cancel_apply_row`/`block_anchor`/`cancel_overlay`/`finish_overlay_bar`。三条面板 open 互清其它面板。
  - **Callout 按验收反馈改为预设下拉**（2026-12-26）：点击 Callout 头部/右键「编辑提示块…」直接出 5 项下拉（说明/提示/重要/警告/小心，图标 + 当前项勾选，复用 `ui::menu_system::menu_item_row`），点选/Enter/Space 即应用（保留原标题、一步撤销），不再有标题输入与“无”项；锚点取 `Scene.hits` 的 `CalloutEdit` 头部命中下缘，`anchor_overlay::show_aligned(..., Align::Start)` 左对齐，避免下拉盖住点击点导致静止指针把键盘焦点拉回；↑↓/Home/End 切焦点。
  - 链接悬停气泡在任一面板打开时停显（P-069：气泡压住浮层首行抢走首次点击焦点，导致链接“文字”字段点不进）。
- **测试与自查**：`richtext/tests_q201.rs` 4 条（链接不位移/不改滚动、外点不穿透且不改选区、Esc 回焦；Callout/语言不位移不改滚动；底部锚点翻上；面板互斥）；`tests/q201_guard.rs` 2 条（必须走 `anchor_overlay` 宿主、`richtext/mod.rs` 不得回潮 `render_bar`；气泡停显门控）；`m1b`/`m2b`（鼠标点选/键盘/右键/保留原标题/Esc）/`m1c` 回归。`shot` 自查：Callout 预设下拉亮色、链接/语言亮色（`tmp/shots/q201-callout-dropdown-light.png`、`q201-link-light.png`、`q201-language-light.png`）；旧 `q201-callout-{light,dark}.png` 为反馈前卡片样张。
- **门禁**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast` **1238 通过 0 失败 1 ignored**（107 块）、`scripts/check-size`（既有 briefs 82 项超软上限 / tmp 超阈值提醒）、`scripts/check-secrets` 通过（Git Bash 运行）；全量并行首轮 1 例 `layout::translation_refills_translated_text` 5s 文档未落地，单跑 0.26s 与整轮复跑通过，已记入 roadmap §3.1 测试债务。
- **尚未重建安装版**：待所有者实机验收后构建（0.1.0 不升）；未构建前不更新 dist。
- **已验收封存**：Phase-23（单一活文档/预览唯一基准 + 分栏滚动跟随修复）、Phase-22 编辑器媒体块交互（2026-12-26 验收）、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。

## 下一步

1. 所有者实机验收 Q-201-A：编辑页三条入口（Ctrl+K/右键新建与编辑链接、Callout 头部/右键「编辑提示块…」、代码块语言）打开时正文不位移、滚动不动；Callout 点击即出 5 项预设下拉、点选即应用并保留原标题、↑↓/Enter 可用；链接/语言输入 → 应用（一步撤销）/取消；外点与 Esc 关闭并回焦、外点不穿透；窗口底部翻上、窄窗不越界；亮暗与按钮层级。
2. 通过后：构建安装版（`cargo build --release -p aimio --locked` → ISCC → `dist\aimio-md-0.1.0-setup.exe`，0.1.0 不升）；roadmap Q-201-A 移入已完成、F03/C02/D03/D04/F05 状态收口、重写 CONTEXT。
3. 未通过按验收反馈修订，保持 0.1.0 与现有安装包；通过后接 **Q-201-B**：查找替换条迁同一宿主（贴编辑区右上角，收 F01/F02/F05 的无结果态/外点关闭/定位/回焦）。

## 风险 / 待留意

- **锚定浮层叠到侧栏**：宿主按窗口边界 clamp，链接靠近正文列左缘时浮层左半会盖住侧栏区域（链接样张可见）；当前方案/标准只要求窗口避让，若所有者验收觉得不合适，可给宿主传编辑区 bounds 或改为块锚点对齐（非本轮缺陷）。
- **覆盖正文**：浮层会盖住锚点下方正文/Callout/代码块（锚点在底时翻上）；这是不占正文流的预期取舍，正文块几何与滚动偏移不变。
- **高度**：宿主未限制高度（无 60% 上限），三条面板内容小；极窄窗口 Callout 类型按钮会多换行，需验收留意。
- **动效**：仅入场 opacity 淡入（`motion::panel`），关闭即清状态；若需要退出淡出需保留 closing 状态，本轮不做（标准已按实际口径写）。
- **P-069**：新增悬停提示/浮层时，先想“光标刚从原文移到浮层，上一帧的悬停层是否压住首个可聚焦控件”。
- 历史风险：`bg_pool` 挂起 SMB、并行偶发失败三例、`reduce_motion` 主题等见前轮；`check-size` 既有 briefs/tmp 提醒仍有效。
