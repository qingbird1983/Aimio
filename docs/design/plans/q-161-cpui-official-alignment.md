# 方案：Q-161 cpui 官方优先对齐（官方能力 → 应用层重构 → 最小快照补丁）

- 状态：实施中（2026-12-18 所有者裁决：模型配置/添加服务面板已精修，**暂不重构**，方案留档顺延；所有者启动迁移后 W2 已完成并**实机验收通过**（安装版已重建）、W3 部分完成；**后续按系统方案 [q-161-ui-core-and-self-built-controls](q-161-ui-core-and-self-built-controls.md) 执行，待所有者确认后方可继续动代码**）
- 日期：2026-12-18
- 关联：[research/22 调研](../research/22-cpui-official-alignment.md) · [research/21 0.4.0 升级](../research/21-cpui-0.4-upgrade-evaluation.md) ·
  [roadmap Q-161](../roadmap/00-roadmap.md) · [ADR-0007](../adr/ADR-0007-cpui-dependency-for-remote.md) ·
  [settings-models](../ui/settings-models.md) · [standards/02 附录 A](../standards/02-coding.md)
- 何时读：做模型配置/添加服务面板、文件对话框、精简 cpui 本地补丁、或再遇到“官方控件做不出”时

## 1. 目标与范围

把“先怀疑官方、直接给 cpui 打补丁”改成“先对齐官方实现”，接受必要的局部重构：

1. **方法原则**：以后遇到差异先查官方全部入口与同类项目；模型配置/添加服务（512 误判案例）已精修满足当前需要，
   **暂不重构替换**，方案仅留档，后期有需要时再单独评估（见 §3）。
2. **文件对话框对齐 Winc/plinth**：打开/另存/选文件夹改用应用层 `rfd`，删掉 cpui 的 `IFileDialog` 补丁（见 §4，待确认是否实施）。
3. **补丁收敛**：按 research/22 §4 的 A/B/C 分类清理本地补丁，最终快照只保留官方真缺且应用层成本过高的最小集
   （见 §5，W2~W5 待确认/排期）。
4. 每阶段保持现有功能/测试/自检不回退；`main` 不动，仍在 `test/cpui-0.4-upgrade`（或另开实施分支）推进。

**不做**：不重做“设置改为独立窗口”（既有 backlog）；不重写 cpui 复杂内置控件（Table/Tree/Menu 等）整棵实现；
不引 tokio；不升应用版本号；不在本轮直接改代码。

## 2. 决策规则（以后每个差异先按此顺序问）

1. **官方有没有现成组件/方法？** 有 → 直接用（如滑块无障碍名用 `.aria_label`）。
2. **官方有没有另一种机制？** 有 → 换机制（如大面板用 `Sheet`；输入框自绘边框用 `unframed + focus_within`；
   下拉宽用 `Popover::w`；右键用 `context_menu(&目标)`；文件框用应用层 `rfd` 对齐同类项目）。
3. **官方组件能否按 widgets 指南组合/自绘？** 能 → 在 `aimio-app` 写局部 `Widget` / `canvas`，按指南
   §5/§6 补齐 `.focusable().keys().aria_*` 与 IME（如代码块胶囊按钮、单个自绘图标）。
4. **官方真缺且应用层成本过高？** → 才保留快照补丁，并登记上游候选（如 RichText 逐 run 样式、居中宽 Dialog）。
   复杂内置控件内部样式改动是最后选项，不再默认“先改 cpui 内部”。

## 3. 模型配置 / 添加服务大面板设计（已精修，暂不重构；备选留档）

> **2026-12-18 所有者裁决**：模型配置与添加模型商面板已经精修，当前满足需要，**暂不重构替换**；这两个案例只用于
> 说明“很多限制不是框架的，是我们没仔细研究方法”。下面的比较与方案仅作为方法示例和后期备选设计保留，
> 不进入当前实施队列；日后需要单独重构时另立 Q 任务。

### 3.1 方案比较

| 方案 | 官方性 / 补丁 | 形态与尺寸 | 模态/键盘 | 结论 |
|---|---|---|---|---|
| **A. 官方 `Sheet`** | 0 补丁；`ui.sheet(key)` | 右侧（可 `side`）全高大面板，`.size(960.)`；窗口不足时由 cpui 收窄到窗宽 − 48；内部自带 padding/阴影/滚动视口 API | 官方模态：scrim、Esc、焦点陷阱、`open_dialog/close_dialog/dialog_dismissed`、读屏 Dialog | **推荐先做**：替换 `ui.dialog` 即可，形态由居中弹窗变为右侧大抽屉，需所有者看实机截图/走查 |
| B. 官方 `Drawer` | 0 补丁；`ui.drawer(key).w(960)` | 底部面板，内容列宽 960 居中，高度随内容，可下拉关闭 | 官方模态，同上 | 备选：长表单会很高，滚动/页脚布置需另行验证 |
| C. 设置页子页 | 0 补丁 | 去掉模态，直接在设置卡片内容区展示编辑/添加页 + 返回；宽度随设置内容区（可扩到 960） | 非模态；需处理未保存守卫与返回 | 与 Winc/plinth 的“设置内子页”最像；重构面大于 A，作为 A 视觉不被接受时的产品备选 |
| D. `FloatingPanel` | 0 补丁 | 可拖/可缩浮动面板，初始居中、960 宽 | **非模态**（官方文档明确 blocks nothing） | 不推荐：草稿表单会与底层设置页互相干扰 |
| E. 应用层自绘模态 overlay | 0 补丁但自写 modal | 可完全复刻居中 960 宽弹窗 | 需自己实现 scrim、焦点陷阱、Esc、`Role::Dialog`+modal、入场焦点归还、动画 | 不推荐：cpui 公开层无通用 modal 原语（私有 `modal()` 不可用），成本与风险高 |
| F. 上游给 `Dialog` 加宽度 | 本地暂留小补丁 / 上游发版后归零 | 保持居中 960 模态（原版观感） | 沿用官方 Dialog 全套模态行为 | 保留为上游提案：若所有者坚持居中弹窗，推上游并临时只留 `.w/.size` 一行改动，替代自绘 |

### 3.2 推荐设计（方案 A：官方 Sheet 960）

- 两个入口都改 Sheet：`provider-edit`（编辑模型商）与 `provider-add`（添加服务）；保留现有
  `open_dialog("provider-edit")` / `close_dialog` / `dialog_dismissed` 流程（`Sheet` 与 `Dialog` 共用
  `dialog_id(key)` 状态，关闭/丢弃草稿逻辑不变）。
- 声明形态：`ui.sheet("provider-edit").side(Side::Right).size(960.).title(title).children(...)`；
  标题由 Sheet 头部承担（读屏名称来自 `.title`），内容区不再重复一层标题行。
- 内容骨架（保持设置页统一内边距 24）：固定品牌头（32 logo + 名称 + 地址）→ 中间可滚动区 → 固定页脚
  （取消/保存；测试连接在输入框内）。滚动区由应用套 `ui.scroll()`（Sheet 本体不自带滚动），高度填满
  头部与页脚之间；页脚不随滚动离开。
- 宽度/响应：逻辑目标宽 960；`Sheet` 自动按窗口收窄（窗宽 1400 时 960 宽，左侧保留约 440 遮罩区）。
  内容宽度 < 760 时从两栏切单栏：
  - 编辑模型商：宽屏左栏「基础配置 / API key / 高级设置」约 320，右栏「该服务的模型 / 已添加模型」自适应；
    窄屏上下排列。
  - 添加服务：宽屏筛选输入 + 4 列预设网格；窄屏 2 列。
- 语义/交互：Esc、点遮罩、取消按钮都 `dialog_dismissed` 丢弃草稿；保存仍走原有校验/写回；保留固定
  页脚与 toast 反馈（不新增行内提示撑高面板）。
- 同步修订 `docs/design/ui/settings-models.md` §5：删除“512 限制/单栏降级”的旧结论，改为指向本方案；
  视觉验收仍由所有者按 standards/10 走查（默认不升版本、不构建安装版直到验收通过）。
- 测试与验收：
  - 更新/新增 Harness 测试：打开 provider-edit/provider-add 后仍能保存/取消；无 API key 保存被拦截；
    Esc/遮罩取消草稿；面板可滚动区与固定页脚在 1400×900 与窄窗（如 980×760）下无溢出/裁切。
  - 新增离屏截图（若纳入 `xtask selfcheck --shots` 页面列表或测试截图）供目测 960 两栏效果。
  - 门禁：`cargo fmt --all -- --check`、`clippy … -D warnings`、`cargo test --workspace --locked`、
    `cargo xtask selfcheck --shots`；合并前再 `--perf`。

## 4. 文件对话框改应用层 `rfd`（对齐 Winc/plinth）

### 4.1 依赖与决策

- `crates/aimio-app/Cargo.toml` 加 Windows 目标依赖 `rfd = { version = "0.15", default-features = false }`
  （与 Winc/plinth 同线）；按 adr/README 门槛 #3（新增依赖）实施前补一份 ADR 并更新
  `standards/02` 附录 A、`THIRD-PARTY-NOTICES.md` 与 `Cargo.lock`。
- cpui `FileDialog` 保留给非 Windows 目标或直接退出本项目（项目为 Windows 应用）；Windows 上不再调用
  `FileDialog::open_folder`，以 `rfd::{pick_file, pick_folder, save_file}` 统一。

### 4.2 结构设计

- 新应用模块 `aimio-app/src/files/dialogs.rs`（名字随模块分区约定定）：
  - `FileRequest`：OpenFile / OpenFolder / SaveFile（标题、过滤器、初始目录、默认文件名、父窗口句柄）；
  - `spawn_file_dialog(ui, request)`：经 `ui.window_handle()`（cpui 公开 `HasWindowHandle`）取 HWND；
    Windows 上起专用 STA 线程（`CoInitializeEx`）执行 `rfd`：先禁用/挂起主窗口交互，把主窗口设为 parent，
    结束后恢复窗口、前台与焦点（参考 Winc `windows/file_dialog.rs` 的思路，**只读学习不抄 GPL 代码**；
    plinth 的 Apache-2.0 `picker.rs` 可参考）；结果经 `mpsc` 回传，用 `ui.waker()` 唤醒，每帧收割一次。
  - 同时只允许一个系统对话框；进行中再次触发忽略，不叠加窗口。
- 调用点替换（保持行为与 key 语义）：
  `workspace/document.rs`（open-file）、`files/save.rs`（save-as）、`translate/translate_export.rs`
  （export-to）、`shell/shortcuts.rs` / `workspace/sidebar/tree.rs`（add-folder）；`shell/prompts.rs` 的
  `collect_results` 改为收割应用层对话框结果后走原有 open/add/save/export 动作。
- **测试替换缝**：现有 Harness 测试依赖 cpui 的 `output.file_dialog` 与 `harness.ctx.input.file_dialog`
  （`input_and_dialogs.rs` 的 Ctrl+O 模拟选择、`layout.rs` 的资料库 `+` 打开对话框断言）。改为应用层后：
  - `offscreen` 模式注入 mock 文件选择器，不发真实系统调用；记录待处理请求，测试通过明确公开的测试钩子
    （仅 offscreen/测试使用）提交选择结果；
  - 保留并更新上述两条用例语义：Ctrl+O 打开对话框并接受选择；资料库行尾 `+` 只发起 add-folder 对话框、
    不切换概览；绝不弹真实 OS 窗口。
- 删掉本地 `file_dialog.rs` `IFileDialog` 补丁（上游 0.4.0 的 `selected()` #476 修复保留在快照）。

### 4.3 实施记录（2026-12-18）

- 已按 ADR-0012 落地：`aimio-app` Windows 目标增加 `rfd 0.15.4`（`default-features = false`）；新增
  `shell/dialogs.rs`（线程 + mpsc + `ui.waker()`，`App.dialogs` 状态，同时仅一个对话框）；调用点与
  `collect_results` 已切换；`boot::offscreen` 启用 mock，测试经公开 `Offscreen::dialog_request` /
  `choose_file_dialog` 注入；`input_and_dialogs` 与 `layout` 两条用例已更新并通过。
- `third_party/cpui/crates/cpui/src/platform/windows/file_dialog.rs` 已恢复上游原样；快照剩余补丁 10 文件
  （见 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`）。
- W3 同时完成可无缝对齐项：滑块 `.aria_label`（删 `slider.rs` 补丁）、设置页 `focus_ring(false)` 全部移除
  （删 `text_input.rs` 补丁）、`DropdownMenu::width` 改应用固定宽容器（删 popup 宽度补丁）、删除未使用的
  `text.rs` / `tabs.rs` / `collapsible.rs` / `breadcrumb.rs` / `tree.rs` / `table.rs` 样式补丁与
  `cpui-icons` More 点补丁（应用自绘）。`open_context_menu_at` 等其余项见快照清单。
- 验收（2026-12-18）：所有者实机走查通过（“没发现有什么太大的变化”）；验收后按规则重建安装版
  `dist/aimio-md-0.1.0-setup.exe`（6,859,353 字节；0.1.0 未升）；未推送、未合并 main。

## 5. 本地补丁收敛顺序

> 2026-12-18 裁决：W1（模型面板）顺延，不执行；W2~W5 是后续工程候选，需所有者指定是否启动、先做哪项。
> 未指定前只保留“先查官方”的方法原则，不自动开工。

| 阶段 | 内容 | 验证 | 交付 |
|---|---|---|---|
| W1（⏳ 顺延） | ~~模型配置/添加服务 `dialog → sheet`~~ 面板已精修，暂不重构；方案仅留 §3 备选（若后期重启再评估 A/C/F） | 不适用 | 文档已更正方括号记录；app 不改 |
| W2（✅ 2026-12-18 代码完成；所有者实机验收通过） | 文件对话框 `rfd`（ADR + 依赖登记 + 应用模块 + 测试缝 + 删 `IFileDialog` 补丁） | 门禁 + 离屏测试 + 实机打开/另存/选文件夹走查 | 平台文件框补丁归零 |
| W3（🟡 2026-12-18 部分完成；设置页左导航已自研） | 官方用法替换：滑块 `.aria_label` ✅；设置页 `focus_ring(false)` 移除恢复官方焦点环 ✅；下拉固定宽改应用固定宽子容器 ✅（未用 `Popover::w`，避免弹出面板样式全变）；未使用的 Tabs/Collapsible/Breadcrumb/Tree/Table 样式补丁删除 ✅；设置页左导航改应用层 `settings_nav_row` 自研 canvas 行、删 `ui/sidebar.rs` ✅；`open_context_menu_at` 与 Menu/Segmented/Style::item/Button/Icon 等保留待继续自研 | 门禁 + 相关 Harness 测试 + 离屏图 | 已删 11 个补丁文件 + `DropdownMenu::width`；详见快照清单 |
| W4 | 应用层自定义组件：代码块胶囊按钮、顶栏图标按钮（按官方指南 `Widget`/`canvas` + `.focusable().keys().aria_*`），或退回官方 `Button` 变体（按 visual-baseline 决定） | 门禁 + 键盘/读屏测试 + 视觉走查 | 删除 `Button` 6 个覆写与图标档补丁 |
| W5 | 剩余 C 类：富文本逐 run 样式等按 visual-baseline 决定“简化 / canvas 自绘 / 留最小补丁”；整理上游 PR 清单（Dialog 宽度、RichText run 样式、context menu at point、图标笔画等） | 上游反馈；回收后评估删对应快照补丁 | 最终快照补丁清单（目标从 20 文件降到仅 C 类最小文件集） |

每阶段单独提交、单独验收；任何阶段若视觉/交互不被所有者接受，保留前一阶段不强行推进。

## 6. 风险与缓解

- **Sheet 形态变化**（仅后期若重启 W1）：由居中弹窗变右侧大面板，需先看离屏图/实机；不接受则走 §3.1 方案 C（设置子页）或 F（上游居中宽 Dialog）。
- **`rfd` 新依赖与 Windows 交互**（若获批 W2）：COM/STA、父窗口、主窗口禁用恢复、焦点归还；按 Winc/plinth 已验证经验实现并实机走查；测试始终走 mock 不发真实弹窗。
- **自绘控件可访问性**：按 widgets 指南 §5/§6 补齐焦点、键盘、读屏、IME；复杂控件不轻率重写。
- **本地补丁与上游继续分叉**：快照仍按 ADR-0007 维护，补丁清单同步 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`；上游合入后逐项删除。
- **未决**：是否启动 W2~W5（尤其引 `rfd` 依赖需 ADR）；W1 模型面板仅顺延，后期需要再单独立项。

## 7. 待所有者确认

1. 模型配置/添加服务面板：已裁决暂不重构、方案留档顺延，不再询问是否切 `Sheet`；后期需要时再单独立项重评。
2. 是否启动 W2（`rfd` 文件对话框）？如启动先补新增依赖 ADR。
3. 是否启动 W3~W5（官方用法替换、应用自定义组件、补丁最小化），还是暂只保留“先查官方”的原则、按具体问题逐项再议。
