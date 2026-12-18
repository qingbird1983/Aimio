# 21-cpui 0.4.0 升级验证与优化点评估（2026-12-18）

- 状态：定稿（分支验证结论，待所有者决定是否合并）
- 日期：2026-12-18
- 关联：[ADR-0007](../adr/ADR-0007-cpui-dependency-for-remote.md) · [standards/02 附录 A](../standards/02-coding.md) ·
  [roadmap Q-160](../roadmap/00-roadmap.md) · [AIMIO-MD-SNAPSHOT](../../../third_party/cpui/AIMIO-MD-SNAPSHOT.md)
- 何时读：决定是否合并 `test/cpui-0.4-upgrade`、下次同步 cpui 上游、排期 cpui 新能力落地时

## 1. 上游版本事实

- crates.io：`cpui` / `cpui-icons` / `cpui-render` / `cpui-test` 的 `max_stable_version` 均为 **0.4.0**（未 yanked）。
- 发布时间：2026-12-17T15:40:11Z（UTC；北京时间 2026-12-17 23:40:11）；对应上游 commit
  `e8edd7a956eecd9c3a9337678973c05d7eb5bd41`（PR #527）。
- 许可 Apache-2.0；MSRV 1.89（与本仓 `rust-version` 一致）。

## 2. 0.4.0 上游变化摘要

### 2.1 与 Aimio-MD 定位相关的修复与性能（升级即受益）

- **中文/多语言排版**：过宽词不再在闭标点（如 `。`/`」`）前断开（#466）；variation selector / joiner 等
  默认可忽略字符不再画空白字形（#458）；混合 RTL/LTR 折行顺序保持（#461）；阿拉伯字母跨 run 连写保持（#461）。
- **输入法（IME）**：Windows 候选窗从首个字母起贴光标下方（#449）；合成期间点击输入框不再留旧下划线（#462）；
  合成期间撤销/重做/退格/删除/剪切/回车不再误触发（#462）；聚焦输入框滚出视口时候选窗不再越界（#463）；
  切换键盘布局时重新定位候选窗（#463）。
- **焦点/弹层/对话框**：Tab/Shift+Tab 当帧把目标滚入视口（#446）；聚焦请求忽略禁用控件（#447）；
  锚定弹层随控件滚动不落后（#432）；右键菜单靠右/靠下时向上/左展开（#464）；双击打开对话框不误关闭（#489）；
  输入框失焦不画光标、窗口失焦清按压态（#465）。
- **Windows 与性能**：不变帧不再复制不透明窗口到系统（#428）；局部重绘只处理可达变更的控件/文本行，相邻损坏
  矩形合并（#467）；空闲/隐藏时释放绘制缓冲与过度增长缓存（#470）；Windows 另存为短路径不再残留旧文件名尾部
  （#476，本仓合并时保留）。

### 2.2 可用新能力（候选优化，不在本轮顺手改）

- `Ui::description_list`（#436）：只读标签/值对齐列表，可横排或 `vertical`，屏幕阅读器读作列表。
- 16 个新 `IconName`（#499）：Git 系列（Commit/Merge/PullRequest/Compare/Fork/FileDiff）、`FileSearch`、
  `FileTest`、`Checklist`、`Flask`、`Cherry`、`Hammer`、`Plug`、`PinOff`、`PanelBottomCollapsed`、
  `PanelRightCollapsed`。
- `Ui::profile_frames` / `frame_times` / `frame_trace`（#481）：按输入/布局/绘制分段计时，可输出 JSON；
  默认关闭。
- `Ui::inspect_focus` / `focus_history`（#480）：调试焦点框与 Tab/Shift+Tab 焦点历史，默认关闭。
- `Canvas` / `custom_area` 的 `track_pointer`（#488）：指针经过时按移动请求重绘（链接手型、读数不滞留）。
- `Slider` / range 的 `min_h`（#448）与 `Switch` 的 `min_w` / `min_h`（#450）：扩大点击热区而不放大轨道/滑块。
- `Button::focusable_when_disabled`（#454）、`Ui::focus_on_open`（#453）、`Tooltip::focus_trigger`（#455）：
  禁用按钮可达性、对话框初始焦点、独立控件提示。
- `Theme::switch_thumb_off`（#472）；`Container`/`Style` 的 `scale` / `translate`（#494）；`Ui::overlay_for`（#432）；
  `FontSystem` 行级重排/测量 API（#461）；`refresh_installed_fonts`（#469）。

### 2.3 可能影响本仓的变更

- `Ui::progress` 改收 `impl Into<Option<f64>>`（#413）；`drag_window` 在指针移动超过点击阈值后才移动窗口（#412）；
  默认主题对比度调整（#416）。本仓升级编译与测试未受阻断。
- 上游 0.4.0 已内置光标闪烁（#474），本仓原有本地闪烁补丁不再保留，合并时沿用上游实现。

## 3. 直接切 crates.io 0.4.0 的验证（失败）

把根 `Cargo.toml` 四个依赖改为 crates.io `0.4` 后运行 `cargo check --workspace --all-targets`，编译失败
（22 个错误），缺少本仓依赖的本地扩展 API：

- `TextInput::focus_ring(false)`（设置页 8 处；上游仍无此开关）
- `Ui::open_context_menu_at`（宫格 More/右键菜单 2 处）
- `DropdownMenu::width`（2 处）
- `IconName` / 按钮菜单 `icon_lit`（2 处）
- `Button::text_color` / `font_size`（2 处）
- `Slider::label`（2 处）
- `TextRun::font_scale` / `bg_radius`（3 处）

结论：**不能直接切 crates.io 0.4.0**；上游 0.4.0 仍不含本仓本地补丁，长期切 crates.io 前须先把补丁回流上游
（或继续快照维护）。

## 4. 分支升级验证（通过）

分支 `test/cpui-0.4-upgrade`（不并入 main，待所有者验收）：

- 以 0.4.0 为基线，重放本地 `dev` 的 9 个未推送提交（`596e633..d4bfe12`）与工作树未提交 16 文件补丁，冲突
  处理：
  - `file_dialog.rs`：保留本地 `IFileDialog` 文件夹选择 + 上游 #476 的 `selected()` 修复与测试。
  - `text_input.rs` 等：光标闪烁沿用上游实现；仅保留本地 `focus_ring(false)` 开关。
  - `popup.rs`：`open_context_menu_at`、`DropdownMenu::width` 叠加到新 `following` 锚定 API。
  - `button.rs` / `slider.rs` / `table.rs` / `rich.rs`：本地覆写/无障碍名/表头墨色/基线偏移与上游新字段合并。
- 依赖改为固定快照 `third_party/cpui/`（根 `Cargo.toml` `exclude = ["third_party/cpui"]`，四个 crate；根清单
  members 去掉未随快照的 `tools/*`），本地补丁相对 0.4.0 共 20 文件（+435 / −99）；来源与补丁清单见
  `third_party/cpui/AIMIO-MD-SNAPSHOT.md`；`THIRD-PARTY-NOTICES.md` 与 standards/02 附录 A 已登记。
- `Cargo.lock`：四个 cpui crate 0.3.0 → 0.4.0；`cpui` 新增 `x11rb` 依赖项（Windows 构建不启用）。

### 验证结果

| 项 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | passed |
| `cargo test --workspace --locked` | passed（首轮 `layout::translation_refills_translated_text` 偶发 5s 超时，单跑与后续 selfcheck 均过，属既有 flake） |
| `cargo xtask selfcheck --shots` | passed（fmt/clippy/check/test/check-size/check-secrets + 9 张标准页离屏图） |
| `cargo xtask selfcheck --perf` | passed（长文档 document steady p95 1.4 ms / preview 1.2 ms；宫格 light steady p95 11.8 ms，预算 16.7 ms） |
| 离屏图目测（gallery/settings/appearance/preview/editor/document/home/library-overview） | 未见明显回归；设置页控件、宫格卡片、预览排版与编辑器语法着色正常 |
| `cpui` 库单测（快照内） | 184 passed；1 failed（`platform::windows::drop` 的剪贴板测试 `OpenClipboard 失败 0x800401D0`，单独复跑仍失败，模块未被本补丁改动，判定本机剪贴板被占用/会话限制） |
| `cpui-icons` 单测 | 7 passed |
| `cpui-render` 单测 | not run（测试引用上游 `assets/fonts`，快照按 ADR 未复制该目录；库本身 `cargo check` passed） |
| 安装版 / 实机 | not run（分支未合并；未升版本、未构建安装包） |

## 5. 对项目定位的优化点（候选，建议单独排期）

1. **性能基线复测**：0.4.0 的 Windows 不变帧跳过（#428）、局部重绘合并（#467）、空闲缓冲释放（#470）与本仓
   「阅读/宫格流畅 + 内存敏感」定位直接相关；合并前建议 `selfcheck --perf` 与 `mem_probe` 各跑一轮留基线。
2. **性能/焦点可观测性**：后续做 50k 侧栏性能、宫格 p95 或键盘导航问题时，优先用上游 `profile_frames` /
   `frame_trace` 与 `inspect_focus` / `focus_history`，减少自建计时与盲查。
3. **中文阅读与编辑细节复验**：标点避头尾（#466）、默认可忽略字符（#458）与 IME 候选窗修复（#449/#462/#463）
   已随升级进入；建议实机输入中文、滚动含闭标点长段落，确认收益与无回退。
4. **UI 能力按需采纳**：
   - `description_list`：设置页只读详情（关于/代理检测结果/模型说明）或资料库概览统计的未来候选。
   - 新 `IconName`：为后续「我的项目 / 其它仓库」Git 能力与侧栏/面板折叠按钮备好官方图标。
   - `Slider::min_h`、`Switch::min_w/min_h`：设置页字号/行距滑杆与开关扩大点击热区，对照 visual-baseline 后采用。
   - `track_pointer`：预览链接悬停手型/光标刷新问题（若现有 bug 登记）优先评估。
   - `focus_on_open` / `Tooltip::focus_trigger` / `focusable_when_disabled`：对话框初始焦点、提示可访问性、
     禁用按钮仍可聚焦的后续无障碍改进。
5. **降低维护成本**：本地补丁与上游 0.4.0 在 6 处文件重叠；建议把 20 个文件的补丁按主题整理成上游 PR
   （焦点环开关、popup 指定点/宽度、rich run 样式、IFileDialog、滑块无障碍名、按钮覆写、文字/图标档位），
   回流后即可按 ADR-0007 长期目标切回 crates.io 版本线。

## 6. 结论与去向

- 升级验证在分支通过门禁与离屏视觉自检；**未修改 main、未升版本、未构建安装版**。
- 是否合并 `test/cpui-0.4-upgrade` 待所有者决定；合并后按惯例做实机视觉走查并重建安装版。
- 候选优化点已列于 §5，后续按需建 backlog / Q 行，不在本升级分支顺手实现。
