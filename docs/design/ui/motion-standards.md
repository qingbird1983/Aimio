# UI 动效统一标准（活文档）

- 状态：生效（2026-12-24，Q-204；2026-12-26 Q-204-B 动效出口收口；2026-12-27 Q-204-I 编辑器光标接 glide、Q-204-J 列表选中接 glide；ADR-0022 配套）
- 何时读：新增/修改任何展开、折叠、下拉、弹窗、侧滑、高亮、光标、滚动、页面转场、悬停反馈之前。
- 关联：[component-standards](component-standards.md) · [layout-standards](layout-standards.md) ·
  [ADR-0022](../adr/ADR-0022-ui-component-ladder-and-focus-ring.md) ·
  [03-motion-library](../../architecture/03-motion-library.md)（历史实现记录） ·
  实现入口 `crates/aimio-app/src/ui/motion/`

## 1. 唯一原则

1. **统一入口**：所有动效只经 `crates/aimio-app/src/ui/motion/` 的时长档与预设函数；
   组件只按自身属性调用对应函数（展开与面板进出用 `fold`、游动直接用 cpui `ui.spring`、平滑滚动用
   `motion::scroll`），禁止页面手写 `Motion::new(...)` / `animate_with` / 自定计时器。
2. **时长只取档位表**（唯一真源 `ui/motion/mod.rs`；`theme.motion` 由 `reduce_motion` 统一置 0，
   时长类自动直达终态；物理类在 `reduce_motion` 时 `snap`）。
3. **像素位移先归一化**：`ui.animate_with` 的时长按数值跨度缩放，禁止直接喂像素；位移用
   `progress(0..1) × distance`（`motion::slot`）。连续位置（高亮/光标）用 cpui `ui.spring`。
4. **不叠加多套曲线/时长**：同一动作只用一个 preset；组件不得另定缓动或时长字面值。
5. **可打断、可反向**：依赖 `ui.animate_with`/`ui.spring` 的按键状态自动从当前值继续；
   用户滚动/输入打断程序滚动（见 `scroll_motion::interrupted`）。

## 2. 时长档位表（唯一真源）

| 档位 | 秒数 | 来源 / 公式 | 用途 |
|---|---|---|---|
| quick | 0.12s（`theme.motion`） | `motion::hover`（物理弹簧另计） | 悬停/聚焦反馈淡入 |
| fold | ≈0.20s（`theme.motion × 5/3`） | `fold_seconds` / `motion::fold` | 展开/收起（树、设置折叠、折叠头）与下拉/弹出面板/对话框/侧滑面板进入退出 |
| scroll jump | 0.32s | `SCROLL_SECONDS` / `motion::scroll(ui, key, false)` | 目录/脚注/查找等程序平滑滚动，easeOutCubic |
| scroll follow | 0.20s | `SCROLL_FOLLOW_SECONDS` / `motion::scroll(ui, key, true)` | 大纲跟随滚动（比跳转短、跟手为主），同一 easeOutCubic |
| page enter | 0.36s | `ENTER_SECONDS` | 页面进入转场（`gallery/transition`） |
| page exit | 0.34s | `EXIT_SECONDS` | 页面退出转场 |
| page switch | 0.28s | `SWITCH_SECONDS` | 页面间切换（文档/根视图等） |
| blink | 0.50s 周期 | 编辑光标闪烁（非过渡，见 layout-standards §5） | 光标闪烁 |

## 3. 效果 → 预设函数（组件只按属性调用）

| 效果 | 预设 / API | 用法（属性 → 函数） | 当前状态 |
|---|---|---|---|
| 展开 / 收起（垂直/水平/树/折叠头） | `motion::fold(ui,key,open)` / `fold_vertical(...)` + `reveal(progress)` | 高度/宽度/字块缩放乘 `fold` 进度；内容显隐用 `reveal`（70% 前不显） | 已用于设置导航、目录、侧栏树、设置折叠区、侧栏显隐；`fold_vertical` 已用于模型区折叠；统一源码卡展开/收叠（`source_fold` 0..=1000 裁卡高，编辑页/阅读页每块键；首见目标键先 `motion::snap(…, 0.0)` 播放入场） |
| 下拉 / 弹出面板（菜单、快速打开、选择列表、工具栏浮层） | `motion::fold(ui,key,open)` → 进度 0..1 | `opacity = progress`；可选 `dy = motion::slot(progress, 4.0)`（下方 4px 滑入）或 `scale = 0.98 + 0.02*progress` | `quick_open` 已接 `fold`；锚定输入浮层（Q-201-A）入场已接 `fold`（opacity，关闭即清）；`menu_system`/`popup_list`/`selection_toolbar` 已接 `fold`（Q-204-A，2026-12-26 验收） |
| 弹窗面板（原生 dialog / 自绘模态） | 原生 `ui.dialog` 内建 `float_shown`（`theme.motion`）或 `motion::fold` + `scrim` | 遮罩淡入 + 面板 progress（opacity + 4px 上浮）；关闭反向；`reduce_motion` 直显 | 原生 dialog 已用内建；自绘模态（图片灯箱）已接 `fold` + 遮罩淡入（Q-204-A） |
| 左侧 / 右侧滑面板（侧滑抽屉、边栏） | `motion::fold(ui,key,open)` | `dx = motion::slot(progress, width)`（左滑入）或负值（右滑入）；内容随宽度/位移；不改变主内容布局 | 侧栏/目录已有 fold/reveal；通用侧滑面板（SideSheet）留 Q-204 余项 |
| 高亮 / 选中块平滑游动（分段选中、tab 指示条、列表选中高亮） | `ui.spring(key,target_px)` / `ui.snap_spring(key,value)` | 目标 = 选中项 x/y/w/h（像素）；用 `ui.spring` 从当前值追目标，可连续改目标；目标消失/接管用 `ui.snap_spring` 落位；**只用于小指示条/高亮，不用于整块布局** | 下拉弹层选中块（`popup_list`）与菜单面板活动行高亮块（`menu_system`）已接（Q-204-G）；设置页左导航与快速打开弹层选中行已接（Q-204-H）；侧栏文件树选中高亮已接（Q-204-J；共享块在内容坐标系跨行滑、每行只画相交段，分组头即时）；Q-220 补齐设置页「启动时打开」/翻译页免费源·模型商下拉（自定义菜单行）、资料库列表行悬停、目录面板当前项；分段/tab 为官方自带滑条不重复接入 |
| 光标平滑游动（编辑光标、选区手柄） | `ui.spring_with(key,target_px,motion::caret_spring())` | 光标 x/y/高或选区端点坐标走 `ui.spring`；输入/点击时目标瞬变，仍由弹簧追上；位移/重新聚焦重置闪烁相位（可见半周期后再闪）；`reduce_motion` 主题 motion=0 直达；光标竖条取字高并在行内居中；所见即所得光标高度按落点文字字号（`query::caret_font_size`，标题/正文/代码各自字号）自适应并随游走过渡 | 富文本编辑页光标与源码编辑器光标已接（Q-204-I；Q-220 加速弹簧、缩短光标、重置闪烁相位、按落点字号定高；IME 定位与预编辑光标保持即时，选区矩形不接） |
| 平滑滚动（程序滚动/跳转） | `motion::scroll(ui, key, false)` / `motion::scroll(ui, key, true)`（`SCROLL_SECONDS` / `SCROLL_FOLLOW_SECONDS`）+ `workspace/scroll_motion.rs`（`ScrollJump`/`interrupted`）+ `reading_base/shell` / `outline` | 0→1 进度经 `easeOutCubic`（`cubic_bezier(1/3,1,2/3,1)`）映射 from→target；用户滚动 >24px 打断；阅读跳转修正 ≤2 次；打断/对齐起点用 `motion::snap` | 已用于目录/脚注/查找等阅读跳转（`follow=false`）与大纲跟随（`follow=true`） |
| 页面转场（进入/退出/切换） | `gallery/transition.rs` + `ENTER_SECONDS/EXIT_SECONDS/SWITCH_SECONDS` | 复用页面转场组件；不另造时长 | 已验收 |
| 宫格卡片姿态（flap/纸叠/按压/悬停） | `Spring` + `gallery/motion.rs`（物理弹簧） | 仅宫格卡片专用；常量在 `gallery/motion.rs`；不扩散到其它控件 | 已验收 |
| 悬停反馈（分隔条、微亮） | `motion::hover(ui,key,hovered)` | 返 0..1 进度，乘到透明度/亮度；简单颜色切换用主题 `hover` 或 tokens 填充，不需动画 | 已用于侧栏分隔条等 |
| 刷新按钮旋转（Q-234） | `motion::spin(ui, active)` | 扫描在途 `active=true` 时循环旋转（0.6s/圈，`ui.elapsed()` 相位 + 每帧 `request_repaint`，扫描未完成不停）；扫描结束 `active=false` 停在 0（静止即官方刷新图标形状）；`reduce_motion`/`theme.motion=0` 不转 | 详情首行刷新按钮（`ui/buttons.rs::refresh_button`） |

**Fade-only 规则**：面板至少要有 opacity 过渡；位置/缩放在有明确锚点/空间时可选，不强制所有面板缩放；
减少动效（`reduce_motion` / `theme.motion = 0`）一律直达终态，不保留延迟感。

## 4. 状态与联动规则

- 展开/折叠中途反向：`ui.animate_with` 自动从当前进度反向；`fold_vertical` 收起归零后不再声明内容；统一源码卡收叠动画期间只裁高度/可见文本，动画帧不生成编辑映射与命中，归零后移除。
- 面板打开期间内容可交互：`fold` 返回进度，旧内容立即按最终状态布局，透明度/位移只做视觉过渡。
- 关闭清理：面板关闭后状态必须清空（搜索词/焦点/游离草稿），下次打开从 `progress=0` 重新进入。
- 与滚动联动：面板内滚动由 `ui.scroll` 负责（原生滚动行为），不做惯性自造；程序滚动统一 0.32s。
- 动效不承担信息传达：状态/校验/提示必须有静态呈现，动效只做过渡；`reduce_motion` 下信息完整。

## 5. 禁止清单与守卫

- 禁止页面直接 `Motion::new(...)` / `ui.animate_with(...)` / `ui.animate(...)` 自定曲线或时长：
  守卫 `structure_guard::manual_motion_timings_are_forbidden`（唯一白名单 `ui/motion/mod.rs` 出口自身；
  其余页面/业务模块一律经 `ui::motion` 出口）。
- 禁止把像素值直接喂 `ui.animate_with`；连续位置只能 `ui.spring`（落位用 `ui.snap_spring`）或归一化进度映射。
- 禁止用 `std::thread::sleep`、轮询或自建时间累积器做 UI 动效。
- 禁止重复造转场/弹簧：页面转场只用 `gallery/transition.rs`；宫格弹簧只用 `gallery/motion.rs`。

## 6. 待办（Q-204 迁移清单）

- [x] `menu_system` 下拉面板 / `popup_list` / `selection_toolbar` 接入 `panel` 进入退出（Q-204-A，2026-12-26 验收；保留指针行为）。
- [x] 统一浮层宿主（Q-201 G-01）内置 `panel` 进出场与遮罩淡入（Q-201-A 已落锚定输入子集；2026-12-26 评估菜单/下拉/模态不并入，保留各自状态、共享动效预设）。
- [x] 下拉弹层选中块与菜单面板活动行高亮接 `glide`（Q-204-G，2026-12-27 实现完成、待验收；[方案](../plans/phase-24-q204-glide-highlight.md)）。
- [x] 设置页左导航与快速打开弹层选中行高亮接 `glide`（Q-204-H，2026-12-27 实现完成、待验收；[方案](../plans/phase-24-q204-glide-navigation-rows.md)）。
- [x] 编辑器光标接 `glide`（Q-204-I，2026-12-27 实现完成、待验收；测 `reduce_motion` 与中间帧；IME/预编辑保持即时、选区矩形不接；[方案](../plans/phase-24-q204-glide-editor-caret.md)）。
- [x] 列表选中高亮（侧栏文件树）接 `glide`（Q-204-J，2026-12-27 实现完成、待验收；[方案](../plans/phase-24-q204-glide-sidebar-row.md)）；分段/tab 为官方自带滑条不重复接入。
- [ ] 侧滑面板组件（`SideSheet` 规格见 component-standards §5）接 `fold` + `slot`。
