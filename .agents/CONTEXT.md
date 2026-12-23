# 会话交接接口

- 更新：2026-12-23 · 会话主题：**Q-196 图片渲染修复（扁平无阴影 + resvg 完整 SVG + 缩略图性能）——所有者验收通过，安装版已重建** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-196 已验收**（提交 `20370b3` 显示修复 → `1096a9d` 缩略图性能）：
  - 图片扁平无阴影/无底色（移除 cpui 元素 `.shadow` 与自绘影层；visual-baseline 已同步）。
  - SVG 改 `resvg 0.49` 完整解码并后台光栅为 RGBA 位图，走 `SceneAsset::Raster` + 官方 `ui.image`；
    删除自研 SVG 子集、`svg_paint.rs`、`SceneAsset::Svg`/`ImageContent::Svg` 与直接 `roxmltree` 依赖；
    `docs/design/adr/ADR-0021-resvg-svg-rendering.md` / `docs/design/research/31-svg-rendering-gap.md` / `licenses/resvg/` / 依赖表已登记。安全：不读本地文件不联网，仅 data URL 位图。
  - 缩略图/拖宽性能：SVG 按显示宽度（`ScaleTo`）光栅 + 进程级 32MiB 内容哈希 LRU 缓存 + 宫格后台预取
    线程预热本地 SVG（512px）；不再在 UI 线程重复解析/光栅大 SVG。
  - 所有者实机验收通过（四项显示正确、宫格缩略图基本流畅）；安装版已重建
    `dist\aimio-md-0.1.0-setup.exe`（8,032,853 B，2026-12-23 20:30，0.1.0 未升）。
- 既有 Q-195 目录栏已验收（提交 `7c6b1d5` → `7d2e2c0`）。
- **官方语法对齐（方向已纠正，进行中）**：
  - 2026-12-23 所有者纠正：**不是把所有组件替换成官方组件**，而是**自研组件按官方语法来写**；
    保留现有视觉与交互，不得改得面目全非。R1~R4（全量替换官方组件）已整体回滚（提交 `81c40a4`，
    代码回到基线 `6b47bfd`；排查报告 32 与登记保留）。
  - 正确口径：保留自研 canvas / 自定义组件 / 现有布局与观感（侧栏树、面包屑、窗口按钮、菜单、quick_open、
    lightbox、列表/卡片、文件对话框 rfd 等均不整体换官方组件）；只把**写法**对齐官方语法：
    自定义控件补 `.focusable().keys(&[...])` / `aria_role` / `aria_label` / 焦点环 / `ui.key_pressed_on` /
    `ui.ime_on` / `p.ime()`；自管时钟改 `ui.animate_with` / `spring_with` / `reveal`；图标走 `Painter::icon` / `ui.icon`；
    浮层走官方 `ui.overlay` / `overlay_for`；阴影走 `.shadow_*`；提示走 `ui.tooltip`；颜色/字号走 theme token；
    官方 API 能**无视觉与交互变化**替代的才替换。逐项改动、逐项跑测试与截图对照，不做成批替换。
  - 清单：[Q-197](plans/q-197-cpui-syntax-compliance.md)（基础原子层 A1~A24 / 复杂自研组件 B1~B12 / 待确认 C）。
  - **B1 侧栏文件树样板已完成（待所有者目测）**：`paint.rs::render_row` 用官方原子件组合行内容（`row`+`icon`+
    `text().truncate()`+`icon_button`）+ 局部 canvas 旋转箭头/1px 竖线；透明命中 canvas 补 `focusable/keys/aria_role(TreeItem)/aria_label` 与 `key_pressed_on(Enter/Space)`；折叠改 `ui.animate_with`（删树内 `Presence`）；视觉保持（截图 `tmp/shots/q197-tree-{light,dark}.png`）；全量测试与 check-size/check-secrets 通过。图标槽补 `justify_center` 修错位，新增像素对齐回归测试 `sidebar_tree::tree_row_icons_and_labels_align_vertically`。

## 证据 / 门禁

- 本轮：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、Git Bash 版 `scripts/check-size` / `scripts/check-secrets` 全通过
  （check-size 仅既有 briefs/tmp 两提醒）。
- `cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss` 成功（3m51s + 3.95s）。
- 实机截图：`tmp/shots/q196-readme.png`、`q196-readme-lower.png`、`q196-samples.png`、`q196-gallery-svg4.png`。

## 下一步

- 下一步：**首要 = 基础层语法对齐**（容器/布局/主题/状态/动效/键盘无障碍/界面画法）；组件官方替换非首要，只查运行期隐患漏洞。口径已更新到 [Q-197](plans/q-197-cpui-syntax-compliance.md) 顶部。
  已完成：A1 按钮/图标（More/侧栏开关因官方图标缺陷保留自绘按 §5，悬停用官方容器）、A2 分段、A4 悬停/按下大部分（仅面包屑文本变色保留 `hover_shown`）；A3 菜单组件改造试做后已回滚（组件换官方非首要）。
  下一步：基础层主题语法（裸 `Color::hex`/`text_size`/`rounded`/阴影收敛）→ 容器/布局写法审计（`Style::` 直接构造、手写布局）→ 状态/动效（`Presence`/自管时钟→`animate_with`/`spring_with`）→ 组件运行隐患排查；每项单独提交 + 全量测试 + 截图/像素核查。
  已修 bug（2026-12-24）：卡片「⋯」点击中心无反应（内层画布缺 `pointer_events_none`）；锁按钮两态图标大小不一（改自绘锁体/锁梁，两态同尺寸）；锁按钮解锁态锁梁在右上 315° 提前收尾、缺口更大更明显（所有者验收通过，缺口大小定稿不能再大）；验收后已重建安装版 `dist\aimio-md-0.1.0-setup.exe`（8,053,486 B，0.1.0 未升）。
  主题 token 首批已完成（裸字号→theme 派生、rounded(8)→theme.radius、rounded(6)→RADIUS_ROW）；自管 `Presence` 已删，三处折叠改用官方 `animate_with`。
  下一步：容器/布局写法审计（`Style::` 直接构造/overlay 写法、手写布局）→ 剩余动效（卡片弹簧/转场/quick_open 手算时钟评估）→ 运行期隐患排查。
  已补：主页行/窗口控制按钮画布 focusable+keys+aria+键盘激活；菜单 Esc 改 `take_key`；quick_open 分组画布被动化+主题字号；quick_open 淡入改官方 `animate_with`（删手算时钟字段）；容器/布局审计完成（`Style::` 仅官方 overlay API 与文档基座）；目录滚动跟随进度改官方 `animate_with`（0→1 归一化，避免像素跨度放大时长；删 `FOLLOW_DURATION`/`follow_offset`）。
  剩余手算时钟：卡片弹簧（官方 spring 无冲量接口）、页面转场（B9 待确认）、lightbox 直接读 `ui.input()`。
  正文/译文跳转已改官方 `animate_with`（归一化进度，删 `Instant` 与 `scroll_motion` 旧纯函数）；`docs/architecture/{02,03}` 已同步删 `Presence` 旧描述。
  关键坑：官方 `animate_with`/`animate` 的时长按数值跨度缩放（0→1 才是 `motion.seconds`），像素值必须先归一化再映射。
  运行期隐患专项：修 `gallery/data.rs` 宫格快照窗口下溢（start 钳到条目总数 + `grid_window` 回归测试）；复核非测试 panic 源/字符串切片/下标/除零均安全；补 lightbox 滚轮不穿透背后正文的回归测试。
  组合控件键盘/无障碍补全：目录条目、文档/宫格面包屑、`icon_select`/`provider_select` 触发与选项用透明覆盖层 canvas 承载 focusable/keys/aria + activated；`menu_system::dropdown` 支持画布触发器键盘打开（新增回归测试）。
  剩余键盘缺口待评估：`settings_provider.rs` provider 身份块/对话框选择卡片、`gallery/list.rs` 列表行（无 focusable/keys，键盘导航路径待查）、`quick_open` 结果行（已有输入框上下+Enter 主流程）。
  口径优先级链：基础原子层官方语法、原子件尽量官方 → 复杂组件首选官方 → 官方达不到定制才自研 → 自研首选官方原子件组合 → 仍匹配不到才局部自研且首选官方语法/示例（已写入 Q-197 顶部）。
  待所有者确认项（C）：文件对话框（rfd vs 官方 `FileDialog`）、转场（快照+`ui.image` vs 淡入淡出）、
  面包屑（保留自研+官方语法 vs 官方 `ui.breadcrumb`）。
- 后续按 roadmap §3 backlog 排期。
- 遗留边界（ADR-0021）：SVG 按显示宽度/2× 光栅（lightbox 3× 可能略糊）、`@media` 按亮色、CSS `@font-face`
  不加载（未知字体回退无衬线 UI 字体）。

## 风险 / 待留意

- `resvg 0.49` 带第二套 `harfrust/skrifa` 与约 60 包闭包（安装包增至 8.03MB），已登记依赖与许可。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；本仓 plinth 适配仅旧 Apache 快照。
- 图片不要再加 cpui 元素 `shadow`（圆角方角残影）或自绘实心阴影层（透明图透底）；缩略图路径不要
  在 UI 线程跑重 SVG 光栅，保持按显示宽度 + 共享缓存 + 预取预热。
- 注：本机 `bash` 是 WSL 占位，须用 `C:\Program Files\Git\bin\bash.exe` 跑脚本。
