# 48-cpui 0.5.0 升级调研（破坏面、性能与修复、验证证据）

- 状态：定稿；所有者 2027-01-02 决定升级 → 已由 **Q-253** 落地（升级结果见本文「更新记录」与 [AIMIO-MD-SNAPSHOT](../../../third_party/cpui/AIMIO-MD-SNAPSHOT.md)）
- 日期：2027-01-02
- 关联：[ADR-0007](../adr/ADR-0007-cpui-dependency-for-remote.md) · [standards/02 附录 A](../standards/02-coding.md) ·
  [research/26 0.4.3 升级调研](26-cpui-0.4.3-upgrade-evaluation.md) · [AIMIO-MD-SNAPSHOT](../../../third_party/cpui/AIMIO-MD-SNAPSHOT.md)
- 何时读：决定是否把 cpui 快照从 0.4.3 升到 0.5.0、下次同步上游、或排期采纳 0.5.0 新 API 时

## 1. 背景与问题

本仓 UI 层（`aimio-app`）依赖 `third_party/cpui/` 固定快照：基线 `v0.4.3`（tag 对象
`ae6d2bc025c683f51bcf5d7adc9455a03985db60`），4 个 crate，**13 个源码文件 / 2 组本地补丁**
（A 焦点环宽度可主题配置 Q-203；B 运行时换字体 Q-225-B，见 `AIMIO-MD-SNAPSHOT.md`）。
上游已发布 `v0.5.0`（tag 对象 `ae35de1aeafeb444824f74a84d6d0cf4d6783a53`，2026-12-31）。
本次回答：

1. 能不能跟着升：Aimio 的调用会不会被 0.5.0 破坏（API/编译/测试）；
2. 本地 13 个补丁要在 0.5.0 上重放多少、冲突多少；
3. 相对 0.4.3，0.5.0 对 Aimio 实用的性能提升与 bug 修复有哪些（去掉不适用与宣传口径）。

## 2. 方法与来源

- 一手来源：上游 `DEEIX-AI/cpui` `v0.5.0` 与 `v0.4.3` 两个 tag（`git ls-remote` 确认、浅克隆比对），
  本机某旧镜像只有 0.3.0，**未采用**；变更题头取 `CHANGELOG.md` 的 `[0.5.0]` 段
  （0.4.3 之后没有 0.4.4，直接到 0.5.0）。
- 仓库外临时副本实测（`%TEMP%\aimio-cpui050`，未改本仓工作树/快照/lock）：
  - 用 v0.5.0 的 `cpui / cpui-icons / cpui-render / cpui-test` 四个 crate + 根文件组 0.5.0 快照
    （`members = ["crates/*"]`，不含 `tools`、`examples`、`tests`，与既有快照形态一致）；
  - 把本仓 `third_party/cpui` 相对上游 0.4.3 的 13 文件补丁重放到 0.5.0，冲突处手工合入；
  - 跑 `cargo check -p aimio-app`、`cargo check --workspace --all-targets --exclude aimio`、
    `cargo test -p aimio-app --lib`（全量 lib 测试）。
- 可信度边界：编译/库测试为一手实测；**未**实机走查、**未**跑 `selfcheck --shots` 截图对比、
  **未**跑集成测试（`crates/aimio-app/tests/`）与其它 crate 测试、**未**基准实测性能（性能项为上游宣称）；
  临时副本的 `aimio` 二进制包 `check` 被沙盒拦截（build.rs Windows 资源需 `rc.exe`/`reg.exe`，与 cpui 无关）。

## 3. 破坏性评估（相对 0.4.3）

### 3.1 上游 Breaking 三条与 Aimio 的对照

| 0.5.0 Breaking（PR） | Aimio 现状 | 影响 |
|---|---|---|
| `Options::integrated_title_bar(true)` 在 Windows/Linux 也把内容绘到窗口按钮下；新增 `Ui::title_bar_insets`；sheet 在三个桌面平台都开在按钮下方（#662） | Aimio 自绘标题栏（`Options::decorations(false)`，**未开** `integrated_title_bar`；`shell/title_bar.rs` 自绘），全仓无 cpui `sheet` | **无** |
| Spinner 改用 `FrameOutput::wake` 排下一帧、不再置 `FrameOutput::repaint`；宿主须遵守该 deadline；`cpui-test` 的 `Harness::settle` 不再等 spinner（#667） | Aimio 不用 cpui spinner；进度只用定值 `ui.progress(fraction)`（0.5.0 的 `wake` 只影响 spinner/不定长进度）；自研动画走 `ui.request_repaint`；`output.repaint` 断言的仍是 Aimio 自主动画 | **无**（动画类测试 456/459 通过佐证） |
| `DragOut::files_later` 的 `prepare` 改到工作线程执行（#662） | Aimio 未调用 `files_later`/`DragOut` | **无** |

结论：**三条 Breaking 一条都不需要改 Aimio 代码**。

### 3.2 编译与测试实测

| 项 | 结果 |
|---|---|
| `cargo check -p aimio-app`（0.5.0 + 重放补丁） | **passed**（全新编译 1m12s，零 error 零 warning 阻断） |
| `cargo check --workspace --all-targets --exclude aimio` | **passed**（含 app 的 tests/examples/benches 与全部 crate；`aimio` 二进制包受沙盒 rc 限制未测，与 cpui 无关） |
| `cargo test -p aimio-app --lib` | **456 passed / 3 failed**（共 459） |
| 字体切换相关 9 项（`preview::fonts`、`settings::fonts`） | **9/9 passed**（证明补丁 B「运行时换字体 + `current_fonts()`」在 0.5.0 下仍工作） |

**3 个失败**（全部在 `richtext` 测试，稳定复现，0.4.3 基线通过）：

1. `richtext::tests::q201::anchored_panel_flips_above_when_below_space_runs_out`
2. `richtext::tests::regressions::toolbar_click_keeps_scroll_offset_when_document_scrolled`
3. `richtext::tests::phase22::scrolled_media_zoom_keeps_scroll`

**根因（已定位）**：0.5.0 起**无障碍元素矩形被滚动视口裁剪**。测试辅助 `editor_rect()` 取
`Role::MultilineTextInput`（编辑画布 canvas）的 a11y `rect()` 当「内容几何」用：
- 0.4.3：canvas a11y rect = 内容全高（如 1384）、随滚动平移（滚动 818 后 y = -726），
  与 `rich_editor.last_origin`（canvas 原点）一致；
- 0.5.0：同元素 a11y rect 被裁到滚动视口（高 706、y 固定为视口顶，不再随滚动平移）；
  但 `Response::rect()`/`last_origin` 语义未变（滚动后仍为 -1116 等，与 0.4.3 相同）。

因此滚动后的测试点（`paragraph_screen_point`、`media_points`、右键点）按 0.5.0 的 a11y rect 算出
**窗口外坐标**，点击/悬停落空；**产品交互路径不受这一项影响**（Aimio 自绘逻辑用的是
`Response::rect()` 与 `last_origin`）。

**适配试验（副本内）**：把 `editor_rect()` 改为优先 `rich_editor.last_origin` + `laid.total_height`
（恢复 0.4.3 几何语义）后：**2 个失败恢复通过**（q201、regressions），全量 lib 变为 **458 passed / 1 failed**；
剩下 `scrolled_media_zoom_keeps_scroll` 仍失败在「`scene_hits` 里没有 `CodeZoom`」——副本中其
`media_points` 算出屏幕外坐标（y≈1372），`scene` 未产生媒体动作 hit。**尚未完全定位**（可能同属
滚动后媒体项坐标/场景 hit 生成在 0.5.0 的差异，也不排除有需适配的真实行为），升级时必须处理。

### 3.3 本地补丁重放（13 文件 → 12 文件，实测）

| 补丁组 | 0.5.0 状态 |
|---|---|
| A 焦点环宽度（`theme.rs`/`style.rs`/`paint.rs`/`context/damage.rs`/`rich.rs`/`ui/slider.rs`，6 文件） | 上游**未合入**（0.5.0 无 `focus_ring_width`），按下标偏移自动重放成功（`style.rs` 偏移 +193 行等） |
| B 运行时换字体（`context.rs`/`context/settings.rs`/`ui.rs`/`lib.rs`/`app/runner.rs`/`cpui-render/text/font.rs`/`cpui-test/harness.rs`，7 文件） | **`context.rs` 3 个 hunk 冲突**（0.5.0 新增 `ime_reset` 字段、`frame` 多 `else if !custom_damage` 分支）+ **`lib.rs` 1 个 hunk 冲突**（`pub use cpui_render` 列表新增 `PixelRect`）→ 共手工合入 **4 处**；其余自动成功；**`cpui-test/harness.rs` 补丁可删**（0.5.0 `Harness` 已无 `fonts` 字段，`Offscreen::resize` 不再重载字体；`Context::current_fonts()` 仍保留供 Aimio 测试使用） |

即升级时新的补丁表是 **12 个文件**（A 组 6 + B 组 6），比原来少 `cpui-test/harness.rs` 一处。

### 3.4 依赖与 lock

- 0.5.0 上游 `Cargo.toml` 只新增 `serde` 可选依赖（`serde` feature，默认不开）与 `Date/Time` 的 serde 支持；
  MSRV 仍 1.89、edition 2024 不变，根 `Cargo.toml` 的 `rust-version = "1.89"` 不用动。
- **`Cargo.lock` 仅 4 个 cpui crate 版本号 0.4.3 → 0.5.0**：包数 445 → 445，无新增/删除包（实测）。
- 上游 0.5.0 新增 `crates/cpui-desktop`、`cpui-documents`、`cpui-notify`（Android 文档/通知/托盘/全局快捷键等）：
  按既有快照约定**不纳入** `third_party/cpui`（只保留 4 个 crate），对 Aimio 无影响。

### 3.5 行为/观感变化（需截图与实机确认）

- **字重取整改为最近 10（不再最近 100）**（#687）：Aimio `md_base/adapters.rs` 把 markdown 字体权重直传
  `FontWeight(font.weight)`，其中 `code_weight = 350`、`table_header 500`、`bold 700`、正文 400。
  350 在 0.4.3 按 400 档渲染，0.5.0 按 350 更精确（代码块字重可能略轻/看字体是否有中间粗度，或按无权重轴
  字体的新规则加宽）——**这是最可能被看到的刻意变化**；`FontWeight(450)` 等非 100 倍数值从此生效。
- 悬停变化重绘按显示器刷新率、拖拽仍即帧（#697）：悬停反馈可能略缓（≤1 刷新周期），CPU 更省。
- 文本/字形修复会改变个别换行与字形（见 §4.2），**截图基线需重拍核对**。
- `A right click outside a menu or popover closes it`（#666）：Aimio 菜单/弹层为自研（`ui/menu_system.rs`），
  预计不直接受影响。
- `Number inputs show a value the app sets while they have the focus`（#666）：若设置/翻译页用到
  cpui `number_input`，行为按上游新语义。

## 4. 相对 0.4.3 的收益（只列对 Aimio 有意义的）

### 4.1 性能（上游宣称；**未**本机基准实测）

| 项（PR） | 对 Aimio 的意义 |
|---|---|
| 大图多线程绘制；渐变、图片、子像素文本耗时约减半或更少（#666） | 阅读/预览/大图/宫格/渐变卡片（高频路径） |
| 带透明边或大面积不透明区的图片更快（#785） | 图标、带透明边 PNG/Emoji、插图 |
| 缩放图片复用重复行、跳过透明行；`Bitmap` 克隆共享 RGBA 像素与行信息（#779） | 宫格缩略图/预览缩放、内存与 CPU |
| 不透明面板 + 均匀实色边框跳过内部边框绘制（#768） | 全 UI 卡片/面板/按钮 |
| Windows 字体仅在需要区域回退时才查用户语言（#768） | 字体加载/切换（设置页换字体） |
| 悬停重绘限制到显示器刷新率（#697） | 悬停终态 CPU 降低（动机上是省重绘） |
| Apple silicon 文档预览更快（#715）、Unix 度量文本不读整文件（#779） | 不适用（Windows 交付） |

### 4.2 修复（挑与 Aimio 实际用到的控件/场景相关的）

**文本 / 输入法 / 多行输入**（Aimio 用 cpui 多行输入于翻译、设置等；自研编辑器的文本测量同样受益）
- 中文带破折号、省略号、引号按真实宽度换行和裁剪（#666）——中文排版重要修复；
- 零宽字符、软连字符、变体选择符不再显示或留空隙（#666）；
- 点击结束组合输入时同时结束输入法组合（#666）；
- 多行输入行数未超出时不再出滚动条/滚动（#698）；滚动输入文本收缩同帧落点仍对（#698）；
- 多行输入含 CJK 引号且编辑非首段、段落方向独立时不再崩溃（#687）；
- 文本输入达到长度上限整段替换被拒时保留原文与选区（#767）；点击密码点中间光标落在整字符边（#767）；
- 调整多行输入尺寸后保留光标与组合在视野内（#767）；CRLF 换行 Backspace/Delete 不留 `\r`（#767）；
- 富文本：emoji 序列/带组合标记字母在样式变化处不再丢/裂（#653）；相邻多 run 中文字体保留（#653）。

**Windows 平台**（Aimio 交付平台）
- 聚焦窗口不再干扰同一应用的低级键盘钩子（#780）；
- 恢复后即使尺寸不变也重绘整窗（#776）；透明窗口最大化/全屏遮盖任务栏修复、最小化隐藏后可再显示（#666）；
- 生僻汉字与更多文种可绘制；运行时安装的字体出现在字体列表（#666）——对字体设置与中文生僻字有用；
- 定时重绘（spinner 等）在移动窗口/系统菜单打开/拖出窗口时继续（#666）。

**控件与交互**（Aimio 使用到或可能受益）
- 有尺寸上限的滚动区留在更小父容器内（#686）；容器裁剪子项时阴影/焦点环围绕容器绘制（#686）；
- 打开的 tooltip 位于后声明 overlay 之上；键盘打开的 select/combobox 等不再被 tooltip 挡住（#685）；
- transitions 关时按一次 Escape 只关一个对话框（#685）；
- 数字输入/滑块小数步进落在显示的十进制（#653）；
- 右键容器内控件能打开容器右键菜单（#661）；
- 长 select 在当前选项处打开、方向键跳过禁用项（#695）；
- 可重排列表新增项平滑让位、放下的项立即可点（#666）；
- 带透明/淡出的圆角盒阴影不再露出（#666）。

**健壮/安全**
- 小尺寸损坏 PNG 不能占用数 GB 内存解码（#666）——重要（损坏文件路径）；
- `Frame::restore`/`blend` 留在 `within` 裁剪内（#666）；
- 辅助命中测试不到工具栏后面的控件（#776）；Shift 点击表格/树从应用所选项扩展、树箭头保持键盘在树内（#666）。

**不适用 / 不相关**：Android 文档选择器与通知、`cpui-desktop`/`cpui-notify`/`cpui-documents` 新 crate、
Wayland/X11/XIM、macOS/iOS、单实例命名管道（Aimio 自有 `aimio-platform`）、全局快捷键、
`--force` 类的按钮 repeat_on_hold 等。

### 4.3 新 API 候选（升级后可按需另立项，不必顺手做）

- `Options::popups_outside`（小窗时下拉/菜单/提示可越出窗口，#663）——若 Aimio 有小窗弹层被裁的问题可用；
- `truncate_middle`（文件名中间截断，#770）、`copy_button`（#656）、`popconfirm`（#656）、
  `progress_ring`（#656）、`statistic`（#656）、`timeline`（#656）、`rating`（#656）、`labeled_separator`（#655）；
- `Options::pause_loading_when_unfocused`（失焦暂停加载动画，#768）；
- `FrameOutput::damaged_rects` / `Renderer::changed_rects` / `Frame::damage_rect` / `custom_area().damage`（#695/#779）：
  损伤区域重绘，或可配合 Aimio 自绘 GDI 呈现做局部上屏（需接 `App::paint`，适配成本另估）；
- `Frame::bgra_opaque`、`Frame::bitmap_scaled`（#779）、`border_t/r/b/l`（#746）、
  `Ui::title_bar_insets`（#662，Aimio 自绘标题栏用不上）、`set_tooltip_delay`/`set_toast_margin`（#770）、
  `ToastStyle::Alert`（#770）、`select/combobox` 的 `groups`/`clearable`（#695）。

## 5. 结论

- **能跟着升，且不需要改 Aimio 业务代码**：0.5.0 的三条 Breaking 都与 Aimio 用法无关；0.5.0 + 重放本地补丁后
  `aimio-app` 与全工作区（除沙盒受限的 `aimio` 二进制包）`cargo check --all-targets` 通过。
- **升级成本可控**：重放 12 文件补丁（11 自动含偏移 + `context.rs` 3 处/`lib.rs` 1 处手工；`cpui-test/harness.rs`
  补丁删除）；`Cargo.lock` 只改 4 个版本号、无新包；更新 `AIMIO-MD-SNAPSHOT.md`/`THIRD-PARTY-NOTICES`/
  standards/02 附录 A/根 `Cargo.toml` 注释；跑门禁。
- **主要风险是测试与视觉**：3 个 richtext 测试因 0.5.0 把 a11y 矩形裁到滚动视口而失败（测试辅助依赖旧几何，
  非产品逻辑）；`editor_rect()` 改用 `last_origin`+`total_height` 可修复其中 2 个，剩余
  `scrolled_media_zoom_keeps_scroll` 仍待定位（scene 无 `CodeZoom`）；字重取整变化（350 代码字重）与文本/
  字形修复会让截图基线有小幅差异，需 `selfcheck --shots` 重拍并实机确认。
- **升级收益实在**：一批直接命中 Aimio 场景的修复（中文换行/引号/省略号、IME 结束组合、多行输入滚动条与
  CJK 段落崩溃、Windows 窗口重绘/键盘钩子/运行时字体、tooltip/对话框/Escape、损坏 PNG 内存安全），
  加图像/渐变/文本/面板绘制性能的上游优化与若干可选新 API。**性能为上游宣称，未做本机基准，不要按宣传口径
  提前承诺收益**。

## 6. 建议下一步

1. 所有者确认要升 → 按既有 Q 流程立项：替换 `third_party/cpui` 为 v0.5.0 快照（4 crate + 根文件，`members=["crates/*"]`，
   去 `tools/examples/tests`）→ 重放 12 文件补丁（A 组 6 文件 + B 组 6 文件，按 §3.3 手工 4 处，删 `harness.rs` 补丁）
   → `cargo update -p cpui...` 更新 lock → 全门禁（`fmt`/`clippy -D warnings`/`test --workspace --locked`/`check-size`/
   `check-secrets`）→ 修 `editor_rect()` 与 3 个测试 → `selfcheck --shots` 重拍/核对 → 实机走查（浅/暗、125%/150% DPI、
   代码块 350 字重、中文标点换行、IME、右键菜单、图片/渐变）。
2. 若暂不升级：现状 0.4.3 可用；下次要升时应连带解决 `scrolled_media_zoom_keeps_scroll` 的定位。
3. 候选优化（独立排期）：`popups_outside` 评估小窗弹层；`truncate_middle`/`copy_button` 等按需；损伤区域 API 若做
   自绘上屏优化再评估。

## 更新记录

- 【2027-01-02：初稿】v0.4.3→v0.5.0 tag 拉取、CHANGELOG 对照、仓库外临时副本（0.5.0 快照 + 补丁重放）编译与
  lib 测试实测；定位 3 个失败到 a11y 滚动裁剪，`editor_rect()` 适配试验修 2 留 1。
- 【2027-01-02：Q-253 落地】所有者决定升级；`third_party/cpui` 替换为 0.5.0 四 crate 快照，补丁重放 12 文件
  （A 组 6 + B 组 6；`context.rs`/`lib.rs` 共 4 处手工），`Cargo.lock` 仅 4 个版本号变化；
  集成测试补齐适配（`richtext/tests.rs::editor_rect`、`tests_phase22` 滚动多 settle 一帧、`input_focus_style`
  无标签 switch 焦点环、`layout.rs` 两条长大纲滚动与译文表格等待、`source_editor` 滚动断言改读新增
  `Offscreen::source_scroll_offset()`、`w5_table_lightbox` 缩放平移改读新增 `Offscreen::lightbox_view()`）；
  全量 `cargo test --workspace --locked` 1614 passed / 0 failed / 1 ignored，fmt / clippy（`--exclude aimio`）/
  check-size / check-secrets 通过。自检图：10 张标准页离屏自检图已重拍至 `tmp/shots/selfcheck`（不入库）并目视
  正常（empty/document/editor/preview/gallery/gallery+list/home/library-overview/settings/settings-appearance）。
  **仍待**：实机走查（浅/暗、125%/150% DPI、代码块 350 字重、中文标点换行、IME、右键菜单、图片/渐变）；
  `aimio` 二进制包在本机沙盒下 rc/reg 被拦未跑（与 cpui 无关，建议本地再跑）。
