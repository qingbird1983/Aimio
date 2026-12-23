# Q-195 方案：目录栏内容与交互精修

- 状态：已实施（2026-12-23 所有者实机验收通过）
- 日期：2026-12-23
- 关联：[visual-baseline](../ui/visual-baseline.md) §4 · [icon-system](../ui/icon-system.md) ·
  [layout-standards](../ui/layout-standards.md) · [typography](../ui/typography.md) ·
  [Phase-4 目录跟随](../specs/phase-4/01-jump-outline-sync.md) ·
  [scroll_motion](../../../crates/aimio-app/src/workspace/scroll_motion.rs) ·
  [outline.rs](../../../crates/aimio-app/src/workspace/outline.rs) ·
  [standards/10](../standards/10-ui-delivery.md)
- 何时读：改目录面板（`workspace/outline.rs`）的头部按钮、条目样式/几何、滚动跟随、字号行距联动、
  悬浮面板圆角背景或阴影之前

## 1. 背景与目标

所有者 2026-12-23 对目录栏（目录面板）提出 7 项体验修订：

1. 目录 / 收起目录 / 切换目录左右位置 三个按钮图标加大一档（现偏小）。
2. 目录栏内容需要左右留白页边距（现在左右贴边）。
3. 目录栏内容不做缩进处理，统一左对齐。
4. 目录栏内容文字颜色降淡一点，仅高亮选中的文字加深。
5. 目录栏内容上下快速定位时，高亮上下滑动不顺畅（一蹬一蹬），需要优化。
6. 目录栏字号与行距跟随正文的正文字号 / 行距设置可调。
7. 悬浮形态下面板**下方左右圆角**残留方形底色/阴影影子（上端圆角无此现象）。

范围：单栏预览 / 分栏右栏 / 译文视图共用的目录面板（`workspace/outline.rs`）与悬浮面板绘制；
不改目录宽度 240、头部高度 40、停靠阈值、开合动画、点击跳转、译文标题、面板左右切换配置。

## 2. 现状核对（代码与截图取证）

- **按钮**：头部三个入口（`trigger` 开目录、`panel` 收起、`panel` 左右切换）均走
  `ui::components::icon_button`（24×24，图标外框 = `font_size_sm + 2` = 13）；头部高 40、
  左右 `HEADER_PAD = 10`、`HEADER_BUTTON_TOP = 8`。
- **留白与缩进**：滚动容器无左右内边距；每行 `pl(10 + (depth-1).min(4)*14)`、`pr(8)`，最深缩进
  到 66 + 文字；条目文字贴滚动区左侧且行高亮胶囊也随缩进拉长。
- **文字颜色**：条目 `ui.text(text).text_size(13)` 未设色 → 走主题默认前景色；当前项有
  `theme.secondary` 选中底色，文字同色未加深。
- **滚动跟随**：`sync_active` 在 active 变化时置 `outline_reveal = true`，渲染列表末尾
  `ui.scroll_into_view(&response)` 把当前项**瞬移**滚入视口（只补到刚好可见），正文连续滚动跨节时
  表现为逐格跳（一蹬一蹬）；没有平滑动画，也不区分用户手动滚动。
- **字号 / 行高**：固定 `size = 13.`、`ROW_HEIGHT = 28.`（`float_h` 也按 28 算），不读阅读偏好。
- **悬浮圆角**：悬浮形态外层 `.rounded(10).border(1, border).bg(surface.alpha(0.95)).shadow_lg()`
  且 `overflow_hidden()`。`shadow_lg()` = `(blur 16, offset 4, theme.shadow)`，在 cpui
  `paint.rs` 的 `decorate_outer` 里用 `frame.covered(rect, radius)` 让阴影跳过被面板遮挡的像素；
  而 `canvas.rs` 的 `Covered::span` 在圆角行按**整块角方块**（半径 10×10）处理：方块外跳过阴影、
  方块内整块绘制阴影。阴影向下偏移 4px 时，底部两角的方块落在阴影实体内，方块边界形成隐约的
  **方形残影**（上端因 caster 上沿也偏移 4px、衰减弱，看不出来）。已用 shot 离屏截图
  `tmp/shots/outline-float.png` 放大复现。全仓先例：宫格卡片同因不用元素 `shadow`，自绘圆角纸形
  阴影（[gallery-cards](../ui/gallery-cards.md) §4）。

## 3. 交互与行为口径

### D1 头部三按钮升一档（24/13 → 32/18）

- 三个入口由 `icon_button`（24×24、图标外框 13）改为 `toolbar_button(ui, icon, tooltip, true)`
  （32×32、图标外框 = 字号 + 5 = 18），沿用主工具条/侧栏头部同一档位，不新增档位、不加新 token。
- `HEADER_BUTTON_TOP = (40 - 32) / 2 = 4`；`trigger` 与面板头部继续共用同一常量与 `HEADER_PAD = 10`，
  收起/打开位置保持同中心（垂直中心 y=24 不变；水平中心右移 4）。头部高 40、面板宽 240 不变。
- 悬停气泡 / tooltip / 键盘激活 / 无障碍名称沿用 `toolbar_button` 既有行为。
- 文档同步：[icon-system](../ui/icon-system.md) §3/§3.1/§4 表注明「目录面板头部随主工具条 32 档」；
  [visual-baseline](../ui/visual-baseline.md) §4 header 行同步。

### D2 内容左右页边距 18

- 条目列表内容列（滚动容器内的 column）左右各 `OUTLINE_PAD_X = 18`（[layout-standards](../ui/layout-standards.md)
  全局最小档：滚动条 hover 10 + inset 2 + 安全 6；目录面板窄，不取 22–24）。
- 滚动容器仍铺满面板全宽（滚动条 overlay 贴面板右缘，不缩进、不压内容）。
- 条目行在内容列内 `w_fill`、行自身左右内边距 8（文字左缘距面板左 = 18 + 8 = 26；高亮胶囊宽 =
  240 − 36 = 204）。空态提示同步 `px(18)` 与条目对齐。
- 不出现/收起滚动条时内容不位移（无 `scrollbar_gutter` 槽，符合 layout-standards §2）。

### D3 取消缩进，统一左对齐

- 删除按 `Heading.depth` 计算缩进的分支；所有条目（H1–H6）同一左缘（18 + 8 = 26），同宽高亮胶囊。
- 标题层级不再有视觉区分（仅文字本身；不影响解析/大纲数据与点击跳转）。
- 文档同步：visual-baseline §4「缩进」行改为「不缩进、统一左对齐」。

### D4 文字降淡，当前项加深

- 普通条目：`theme.muted_foreground`（浅灰档：亮 `#6d6d76` / 暗 `#a1a1aa`）。
- 当前/选中项：`theme.foreground`（深一档）；保留现有 `theme.secondary` 选中底色。
- 其余不加深（hover 不改文字色，严格按所有者「高亮选中的文字才加深」）；符合 typography §3
  「默认浅灰、选中变前景」口径，不另造中间色。

### D5 目录跟随改平滑滚动

- 去掉 `ui.scroll_into_view` 瞬移。新增瞬态状态 `outline_follow: Option<OutlineFollow>`
  （`App` 字段，非配置，切文档/关面板/清目录时清除；`OutlineFollow { from, target, started:
  Duration, last_written }`；`started` 取 cpui 帧时钟 `ui.elapsed()`，离线 harness 可随
  `advance` 确定性地快进）。
- 目标计算：active 变化时用当前滚动 metrics 与行高（行步进 = `row_h + 1`）判断当前项是否完整
  可见——完全可见则不滚；上边滚出 → 目标 = 行顶；下边滚出 → 目标 = 行底 − 视口高；夹到
  `[0, max_offset]`。用已知行高/索引计算，不依赖行 `Response`。
- 动画：`scroll_motion::FOLLOW_DURATION = 0.20s`，`scroll_motion::follow_offset` 复用
  `ease_out_cubic`（目录跟随比正文跳转 320ms 短，以跟手为主）；每帧
  `ui.set_scroll_offset(&scroll, next)` + `ui.request_repaint()`，到头后收尾停止，不常驻重绘。
  动画中 active 再次变化：以当前显示 offset 为新 `from` 重新起 200ms 段，避免跳变。
- 打断：`reduce_motion` 或 `theme.motion == 0` → 直接落位；用户滚轮/拖动滚动条（本帧 offset 与
  上次写入差 > `scroll_motion::INTERRUPT_PX`）→ 取消跟随让位，下次 active 变化再跟随。
- 字号/行距改变导致行高与 `max_offset` 变化时，offset 夹回范围，不残留旧动画目标。

### D6 字号与行高跟随正文偏好

- 由 `app.typography()`（正文阅读偏好唯一派生源）计算目录排版：
  - `z = typo.body.size / 16`（即 `z = 正文字号 / 16`，与 visual-baseline §5 的 `z` 同口径）；
  - 目录字号 `size = 13 * z`（默认 16 → 13 不变；12→9.75，28→22.75）；
  - 行距比 `ratio = typo.body.line_height / typo.body.size`（= 配置行距比，默认 1.625）；
  - 行高 `row_h = 28 * z * ratio / 1.625`（默认不变；行距 1.2→20.7，2.2→37.8@z=1）。
  - 基准常量 `OUTLINE_FONT = 13`、`OUTLINE_ROW_HEIGHT = 28`、`OUTLINE_ROW_GAP = 1` 集中在
    `outline.rs`；16 / 1.625 取 `aimio_config` 默认常量，不散写第二份。
- 条目 `text_size(size)`、`h(row_h)`、`gap(1)`；悬浮高度 `float_h` 用 `row_h` 计算；空态提示保持
  界面 13 不随正文缩放（它不是标题条目）。
- 文档同步：visual-baseline §4「条目」「行高」行改为随正文字号/行距推导（默认 13/28），
  §5 缩放口径补「目录面板随 `z` 与行距比」。

### D7 悬浮圆角阴影残影修复

- 根因见 §2：cpui 元素 `shadow_lg()` 的 `covered` 角落方块近似在底部两角留下方形阴影残影；
  快照 0 补丁红线不改 `third_party/cpui`（登记上游候选：`Covered` 角落方块应按圆角精确覆盖）。
- 应用层方案（与宫格纸形阴影同先例）：
  - 悬浮态去掉外层 `.shadow_lg()`；
  - 面板内容层之前加一层绝对定位的**阴影垫片**：自绘 canvas（`pointer_events_none()`），按
    `theme.shadow`（亮 0.07 / 暗 0.35）用 2 层**紧贴**圆角外扩（grow 3/1、下移 2、权重 0.25/0.40）
    只做一点微弱悬浮感（2026-12-23 实机反馈：不照 `shadow_lg` 大扩散/多层，避免看到一圈圈影子）；
    canvas 尺寸包含外扩区，位于内容下方；`presence.opacity` 同时作用于它；
  - 圆角底色 `surface.alpha(0.95)`、1px 边框、内容圆角裁剪继续由内容层的
    `.rounded(10).border(...).bg(...).overflow_hidden()` 承担（无元素 shadow 时 `paint_rounded_clip`
    的圆角底/边框/裁剪均正常）；
  - 停靠态（`dock`）无背景/边框/阴影/阴影垫片，行为不变。
- 阴影垫片外扩区不拦截指针：正文点击、滚轮、hover 不被挡（面板本体的指针隔离保持）。

## 4. 数据与接口

- `App` 新增瞬态字段：`outline_follow: Option<OutlineFollow>`（`app_init` 初值 `None`；
  `document.rs` 换/关文档清空；`outline.rs` 关面板/清目录清空）。不改配置结构、不改持久化。
- `workspace/scroll_motion.rs`：开放既有 `ease_out_cubic` / `INTERRUPT_PX`；新增 `follow_offset(from,
  target, elapsed, duration)` 或在 `outline.rs` 内联 `ease_out_cubic(elapsed / 0.20)`（优先复用，
  不加新依赖/模块）。
- 无后端 crate / 无纯逻辑下沉变更：字号映射、滚动动画均为 UI 排版与瞬态交互（沿用 `scroll_motion`
  UI 动画先例）。

## 5. 验收与测试

- **单测**：`workspace::outline::tests::metrics_*`（默认 16/1.625 → 13/28；24/1.625 → 19.5/42；
  16/2.0 → 34.46）；`scroll_motion::tests::follow_reaches_target_in_its_duration`（跟随端点/缓动）。
- **Harness**（`tests/layout.rs`）：
  - `outline_items_are_left_aligned_with_side_padding`：四级标题条目左缘同为 x=310
    （面板左 284 + 内容 18 + 行内 8）、不越过右侧 18 留白；
  - `long_outline_follows_the_active_item_smoothly`（`motion(true)`）：正文大跳后目录首项经多帧
    单调渐进上移（非一帧瞬移），最终离开面板；
  - `long_outline_reveals_the_active_item`（默认无动效档）覆盖 `theme.motion == 0` 直接落位；
  - 既有 `outline_panel_opens_and_lists_headings` / `outline_trigger_keeps_its_place_between_docked_and_floating`
    通过（32 档按钮中心与旧点击坐标仍兼容）。
  - 悬浮面板底部两角无方角阴影：shot 离屏图 `tmp/shots/outline-q195-float-soft.png` 放大自查通过
    （自绘紧贴圆角微影，无方形残影、无明显分层扩散）。
- **实机目测（standards/10 交付循环）**：亮/暗两套，单栏预览/分栏/译文；字号 12/16/28 × 行距
  1.2/1.625/2.2 各看一眼；逐条核对 7 项；`reduce_motion` 开关；悬浮与停靠两种形态。
- 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、`bash scripts/check-size`、`bash scripts/check-secrets`。

## 6. 文档更新清单（实施同批）

- `docs/design/ui/visual-baseline.md` §4 目录面板（字号/行高跟随、缩进取消、左右 18 留白、
  默认浅灰/当前加深、头部按钮档、悬浮阴影自绘）。
- `docs/design/ui/icon-system.md` §3/§3.1/§4 与检查清单：目录面板头部使用 `toolbar_button` 32 档。
- `docs/design/ui/pages.md` 大纲/目录面板行备注（七项修订后更新自检日期/状态）。
- `CHANGELOG.md`、`.agents/CONTEXT.md`、roadmap（完成后移入已完成表；决策日志补记）。

## 7. 范围外 / 风险

- 不做：目录层级折叠/展开、目录宽度调整、目录搜索、悬浮面板圆角改大、菜单/对话框等其他元素阴影
  （其残影同类但不在本轮 7 项；如需要另立单并复用本次自绘阴影垫片）。
- 风险：自绘柔和阴影与 `shadow_lg` 观感可能有细微差别 → 实机对照亮/暗两套并校准 grow/权重；
  阴影 canvas 若误挡指针 → `pointer_events_none()` + Harness 验证外扩区可点击正文；
  平滑跟随在快速连续滚动时重启段可能频繁 → 已有 200ms 固定时长与目标去重；大字号时目录行高增加、
  可视条目减少为预期行为。
