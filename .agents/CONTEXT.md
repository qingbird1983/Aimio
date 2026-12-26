# 会话交接接口

- 更新：2026-12-26 · 会话主题：**Q-201-A 已验收封存（锚定输入浮层宿主 + 链接/Callout/代码语言；Callout 预设下拉）** · 分支 `main`
- 下一轮首项：**Q-201-B** 查找替换条迁统一锚定浮层（方案见 [Q-201](<../docs/design/plans/q-201-unified-overlay-host.md>)）

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；工作区干净（验收闭环提交见 `git log`）。
- **Q-201-A 已验收（2026-12-26 所有者实机通过）**：
  - 安装版已重建：`cargo build --release -p aimio --locked --offline`（`release` 3m41s）→ `ISCC.exe installer\aimio-md.iss`（4.375s）→ `dist\aimio-md-0.1.0-setup.exe` **8,355,585 B**（2026-12-26 20:39:36，0.1.0 未升）。
  - roadmap Q-201-A 已入已完成表；Q-201-B 留在 Backlog 为「下一轮首项」；checklist C02/D03 已验收，F03 部分（Q-201-B 未做）；CONTEXT/CHANGELOG/标准同步。
- **Q-201-A 实现落点**：
  - `crates/aimio-app/src/ui/anchor_overlay.rs`：`prime` 每帧推进 `motion::panel` 入场进度（关闭态也推进）；`show`（居中）/`show_aligned`（左对齐，下拉列表用）用 cpui `Place::Anchored { side: Bottom }`（下方优先、不足翻上、窗口 4px 避让）+ 全屏透明 `Place::Fill` 遮罩吃外点 + 统一消费 Esc；视觉 surface/1px border/radius_lg/shadow(16,4)；入场 opacity 淡入（`reduce_motion` 直显）。业务状态/校验/事务/一步撤销仍由调用方持有。
  - `crates/aimio-app/src/richtext/panels.rs`：每帧 prime + 按面板算锚点渲染（在正文画布与其余覆盖层之后，最后置顶）。链接锚点=选区包围盒/光标行；代码语言=所属块顶；Callout=`Scene.hits` 的 `ActionKind::CalloutEdit` 头部命中下缘（左对齐、1×1 点，避免下拉盖住点击位置把键盘焦点被静止 hover 拉回）。
  - `links.rs`/`lang_bar.rs` 保留原字段/校验/页脚（ghost 取消 + primary 应用）；`bar.rs` 只留 `labeled_field`/`cancel_apply_row`/`block_anchor`/`cancel_overlay`/`finish_overlay_bar`。`richtext/mod.rs` 已删流内 `render_bar`。
  - `callout_bar.rs`：按所有者验收反馈改为 **5 项预设下拉**（说明/提示/重要/警告/小心）；内容复用 `ui::menu_system::menu_item_row`（图标 + 当前项勾选）；点选/Enter/Space 即应用（保留原标题、一步撤销），不再有标题输入、“无”项、应用/取消按钮；↑↓/Home/End 切焦点，首帧当前项获焦；再点当前项只关面板；右键「编辑提示块…」走同一入口。
  - 三条面板 open 互清其它持续面板；链接悬停气泡在任一面板打开时停显（P-069：气泡压住浮层首行抢首次点击焦点）。
- **测试与自查**：
  - `richtext/tests_q201.rs` 4 条（不位移/不改滚动、外点不穿透不改选区、Esc 回焦、翻上、互斥）；`tests/q201_guard.rs` 2 条（三条面板必须走 `anchor_overlay` 宿主、`mod.rs` 不得回潮 `render_bar`；气泡停显门控）。
  - `m2b` 已改写覆盖 Callout 预设：鼠标点选（保留原标题/一步撤销）、Esc 回焦、键盘 ↓+Enter、右键入口；`m1b`/`m1c` 回归通过。
  - `shot` 自查：`tmp/shots/q201-callout-dropdown-light.png`（最终下拉）、`q201-link-light.png`、`q201-language-light.png`；旧 `q201-callout-{light,dark}.png` 为反馈前卡片样张。
- **门禁**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast` **1238 通过 0 失败 1 ignored**（107 块）、`scripts/check-size`（既有 briefs 82 / tmp 超阈值提醒）、`scripts/check-secrets` 通过（Git Bash）。
- **已验收封存（历史）**：Phase-23（单一活文档/预览唯一基准 + 分栏滚动跟随修复）、Phase-22 编辑器媒体块交互、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。

## 下一步（下一轮）

1. **Q-201-B（首项）**：富编辑与源码共用查找条迁统一 `anchor_overlay` 宿主，贴编辑区右上角（非选区锚定，`Align::Start`/固定右上角；`show_aligned` 仅支持沿锚点对齐，可能需要宿主加窗口/面板锚点或新对齐方式），收无结果态/外点关闭/定位翻转/回焦与 F01/F02/F05；富编辑 `richtext/find.rs`、共享 `editor/find_replace.rs`、源码 `editor/view/mod.rs` 三处接入，按一轮一闭环落实 Harness 几何/交互测试与守卫。
2. 计划之外的 backlog：Q-204 统一标准后续迁移、Q-205/Q-206 动作注册表与 CLI、测试债务（三例 + 2026-12-26 新增 `layout::translation_refills_translated_text` 5s 加载超时偶发）、代码卫生等。
3. 每个任务先读相关官方文档与先例（cpui 文档技能；Winc/plinth 路径见 `local/paths.md`）；验收通过后重建安装版，版本号默认不升。

## 风险 / 待留意（已验收口径）

- **锚定浮层叠到侧栏**：宿主按窗口边界 clamp，链接靠近正文列左缘时浮层左半会盖住侧栏（链接样张可见）；当前窗口级避让口径已被所有者验收；如需限编辑区可给宿主传 bounds。
- **覆盖正文**：浮层会盖住锚点下方正文/Callout/代码块（锚点近底时翻上）；这是不占正文流的预期取舍，正文块几何与滚动偏移不变。
- **高度**：宿主未限高（无 60% 上限）；三条面板内容小；极窄窗口 Callout 预设行宽度 192 不越窗、内容不换行（文字短）。链接/Callout/语言浮层宽度固定 360/192/320，窄窗不低于最小宽的保证仅按 `win_w-8` clamp。
- **动效**：仅入场 opacity 淡入（`motion::panel`），关闭即清状态；不保留退出淡出。
- **定向锚点/键盘**：Callout 下拉靠头部下缘左对齐；链接/语言卡片居中。Callout 行是 `menu_item_row`（tab_stop=false），键盘用方向键/Home/End/Enter；若把指针悬停在某行上按方向键，静止 hover 仍可能在下一帧把焦点拉回悬停行（当前已验收路径：点击头部后指针在头部，不在下拉内；右键路径若指针落在下拉行上可能出现，留意实机反馈）。
- **P-069**：新增悬停提示/浮层时，先想“光标刚从原文移到浮层，上一帧的悬停层是否压住首个可聚焦控件”。
- **门禁偶发**：全量并行 `layout::translation_refills_translated_text` 曾 5s 文档未落地一次（单跑 0.26s、整轮复跑通过），已记入 roadmap §3.1 测试债务；其他历史 flake 项仍见 backlog。
- `check-size` 既有 `briefs/`（82 文件）与 `tmp/`（>20 文件）提醒仍有效。
