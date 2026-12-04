# Phase 2：文档工作区（文件夹侧栏 + 多文档）与设置页

- 状态：Q-012 与 Q-015 均已落地（2026-12-04）
- 日期：2026-12-04
- 关联：[phase-1-loommd-mvp.md](phase-1-loommd-mvp.md)、[standards/10](../standards/10-ui-delivery.md)、[roadmap](../roadmap/00-roadmap.md)
- 何时读：实现 Q-012 / Q-015 前；改动工作区模型、侧栏几何或设置页分区时

## 1. 目标与来源

所有者 2026-12-04 投料 `briefs/111/`（Quiet.md 0.2.1 全功能面 23 张截图），裁决三个方向：
**文件夹侧栏 + 多文档**、**GUI 设置页**、**UI 页面布局参考 Quiet**。

Phase 1 方案 §2「做」里本就列着「目录文件树侧栏」，Q-005 因范围裁剪未做（backlog）。
本阶段把它与设置页一起收掉。

## 2. 范围裁决（Quiet 是笔记应用，LoomMD 是阅读翻译工具）

**做**（Q-012 / Q-015）：

| 能力 | 说明 |
|---|---|
| 工作区文件夹 | 添加文件夹 → 侧栏树列出其中 `.md` 与子目录；可添加多个（Q-012）；**移除入口在设置页「文档库」分区（Q-015）** |
| 多文档切换 | 点侧栏文件即切换当前文档；脏则确认；翻译中则中断 |
| GUI 设置页 | 通用 / 外观 / 翻译 / 文档库 / 快捷键 / 关于 六分区 |
| 命令行 | `loommd <文档.md 或 文件夹>`；无参数按「启动时打开」恢复 |

**不做**（记 backlog，不顺手做）：

| Quiet 能力 | 不做的理由 |
|---|---|
| 宫格 / 列表的文件夹总览视图 | 侧栏树已能浏览与打开；总览属增强，触发条件见 backlog |
| 全局搜索面板（Ctrl+J） | 同上；侧栏树满足当前定位需求 |
| 版本历史、回收站、置顶 | 笔记库生命周期管理，与阅读翻译主线无关 |
| 画板 / 数据库 / 拖入文件 / 新窗口打开 / 批量管理 | 同上 |
| 阅读 / 打字机 / 段落聚焦 / 专注模式、窗口置顶、打印 | backlog「阅读体验增强」已有条目，本轮未选 |
| 文档主题（飞书 / Craft / Notion / Obsidian） | Markdown 排版主题属独立工作 |
| 主题跟随系统外观 | backlog 已有条目；本轮外观分区只做浅 / 深 |
| 匿名使用统计、自动检查更新、Agent skill 安装 | 与本地优先、零遥测的定位冲突 |
| 文档内容缩略卡片 | 10 万字文档缩略渲染成本高，卡片只放文件名与时间 |

## 3. 组件选型（gpui-kit 0.12，已按源码核实）

| 能力 | 结论 | 用法 |
|---|---|---|
| 目录树 | ✅ 现成 | `component::tree::tree(&Entity<TreeState>, render_item)`；`TreeItem::{new, child, children, expanded}`；展开自动、`TreeEvent::{Expanded, Collapsed}`；**无内置搜索过滤**（自行过滤后 `set_items`）；图标靠 `render_item` 自绘；↑↓←→ 已在 `"Tree"` context 绑定 |
| 设置页 | ✅ 现成 | `Settings` + `SettingSection` / `SettingPage` / `SettingGroup` / `SettingItem` / `SettingField::{switch, checkbox, input, dropdown, number_input, render}`；**值受控**（`set_value` 里自己写回 + `notify`）；自带搜索框与每页 Reset All；**无 segmented 字段**（用 `ToggleGroup::segmented()` 或 `render` 自绘）；**无内置关于页**（`SettingItem::render` 自绘） |
| 列表 + 排序 | ✅ 现成 | `DataTable` + `TableDelegate::{columns_count, rows_count, column, perform_sort, render_td}` + `Column::sortable()` |
| 宫格 | ❌ 无自适应网格 | `flex_wrap` + 固定宽卡片（本轮不做） |
| 搜索面板 | ✅ 现成 | `command::Command` + `CommandState`（↑↓/Enter/Esc 内置；本轮不做） |
| 基础控件 | ✅ 现成 | `Switch` / `Select` / `Button` / `ToggleGroup::segmented()` / `Input`，均有 `disabled` |
| 文件对话框 | ❌ 无封装 | GPUI 原生 `cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, .. })` |
| 键位 | ✅ 现成 | `actions!` + `cx.bind_keys`（组合键用 `-`）；展示用 `Kbd::binding_for_action` |
| 图标 | ✅ 现成 | Lucide `IconName` / `Icon`；需 `with_assets`（`boot.rs` 已注册） |

## 4. 代码结构（单文件 ≤ 600 行、单函数 ≤ 60 行，standards/04 §4）

`app.rs` 原 564 行，本阶段按职责拆（Q-012 落地后 `app.rs` 428 行）：

| 文件 | 职责 | 状态 |
|---|---|---|
| `loommd-app/src/workspace.rs` | **纯逻辑**：扫描文件夹 → `Vec<Entry>`（目录在前、名称不区分大小写排序、只收 `.md`/`.markdown`、跳过点开头目录与 `node_modules`/`target`、不跟随符号链接、递归无 Markdown 的目录不列出）；路径分隔符归一（`native`）；带 `#[cfg(test)]` | ✅ Q-012（257 行 + 9 项单测） |
| `loommd-app/src/sidebar.rs` | 侧栏：顶部按钮（收起 / 添加文件夹）、树、后台扫描与重建、高亮当前文档 | ✅ Q-012（332 行） |
| `loommd-app/src/document.rs` | 文档载入与切换状态机（`Document` / `load` / `window_title` / `open_document` / `switch_to`） | ✅ Q-012（135 行） |
| `loommd-app/src/title_bar.rs` | 顶栏：应用名与文档名、视图切换、翻译 / 保存 / 导出、主题与 HUD、侧栏展开入口 | ✅ Q-012（161 行） |
| `loommd-app/src/panes.rs` | 文档视图：左编辑器 + 右栏（预览 / 译文视图）、空态与错误态 | ✅ Q-012（122 行） |
| `loommd-app/src/app.rs` | 状态 + 主区组装（保持薄） | ✅ Q-012（428 行） |
| `loommd-app/src/settings_view.rs` | 设置页入口：字段镜像 `SettingsMirror`、写回方法、provider 重建、返回顶栏 | ✅ Q-015（344 行） |
| `loommd-app/src/settings_pages.rs` | 六个分区的页面内容（通用 / 外观 / 翻译 / 文档库 / 快捷键 / 关于） | ✅ Q-015（394 行） |
| `loommd-i18n/src/lib.rs` | 文案表（枚举 + zh-CN / en-US）；超过 600 行再按语言拆文件 | ✅ Q-012 补 5 条、Q-015 补 39 条 |
| `loommd-config/src/lib.rs` | 新增 `workspaces` / `recent` / `startup` 字段（见 §5） | ✅ Q-012 |

依赖边界不变：gpui-kit 只出现在 `loommd-app`；扫描与配置读写不引入网络。

## 5. 状态模型

`App` 现有单文档字段全部保留（`document` / `document_path` / `source` / `saved_text` / `dirty` /
`units` / `cache` / `cache_file` / `pane` …），新增：

```rust
workspaces: Vec<PathBuf>,              // 已添加的文件夹（与 config 同步）
tree_state: Entity<TreeState>,         // 侧栏树
scanned: Vec<(PathBuf, Vec<Entry>)>,   // 最近一次扫描结果（重建树不必重扫磁盘）
expanded: HashSet<PathBuf>,            // 用户展开的目录（重建树时保持展开态）
sidebar_open: bool,                    // 侧栏展开态（窄窗口另按宽度判定）
scan_generation: u64,                  // 扫描序号，对不上的结果丢弃
session_generation: u64,               // 文档切换序号，上一篇的翻译任务据此作废
```

**文档切换状态机**（`open_document(path)`）：

1. 同路径直接返回；`dirty` 则弹「保存 / 不保存 / 取消」，**取消则中止切换、留在原文档且仍脏**。
2. `switch_to`：`session_generation += 1` + `cancel.cancel()`，然后**先 `save_cache()` 落盘上一篇已译段**——
   收尾的 `finish_translation` 认 session，切换后不会再替上一篇保存，而此刻 `cache` / `cache_file` 即将换成新文档的。
3. 载入新文档 → 整体替换编辑器内容并**重置撤销栈**（否则 `Ctrl+Z` 会撤回到上一篇）。
4. 重置：`source` / `saved_text` / `dirty` / `units` / `units_ready` / `units_generation` /
   `cache`（按新路径重新 `TranslationCache::load`）/ `cache_file` / `message` / `progress` /
   `failures` / `running`；`pane` 回到预览；按新内容刷新可见一侧。
5. 记入 `config.recent`（路径 + 时间戳，上限 50）并写回；`reveal_document` 让树高亮跟随。

关闭窗口仍走 `on_window_should_close`（Q-009），两条路径共用同一个确认对话框。
关窗路径不落盘进行中的翻译（记 backlog，见 roadmap §3）。

**配置扩展**（`FORMAT_VERSION` 保持 1——`#[serde(default)]` 使旧文件缺字段时按默认值补齐）：

```rust
pub workspaces: Vec<String>,                       // 已添加的文件夹绝对路径
pub recent: Vec<RecentDocument>,                   // { path: String, opened_at: u64 }
pub startup: Startup,                              // LastDocument | LastWorkspace | Empty
```

「最近访问」列与「启动时打开」共用 `recent`，一处数据三处用。

## 6. 交互

| 动作 | 入口 | 键位 |
|---|---|---|
| 添加文件夹 | 侧栏顶部按钮 | `Ctrl+Shift+O` |
| 收起 / 展开侧栏 | 侧栏顶部按钮 | `Ctrl+]` |
| 打开设置 | 侧栏底部入口（设置页左上角返回） | `Ctrl+,` |
| 切换文档 | 点侧栏文件 | — |
| 保存 | 顶栏按钮 | `Ctrl+S` |

- 同一动作只放一处：顶栏不再重复「打开文件夹 / 设置」（standards/10 §3；避免重复 chrome）。
- 设置页**整页替换**主区（左侧换成设置分区导航，宽度沿用侧栏当前宽度，切换不跳变）。
- 脏切换与脏关闭用同一对话框组件，仅「取消」的落点不同（一个关窗、一个中止切换）。
- 侧栏**本轮固定 280**（不做拖拽），窗口 < 760px 自动隐藏；宽度拖拽记 backlog（roadmap §3）。

## 7. 视觉参数（Quiet 基准 → gpui-kit token）

几何照 Quiet；**颜色一律走 gpui-kit 语义 token，禁止裸 hex**（standards/10 §2）。

| 元素 | Quiet 实测值 | LoomMD 落法 |
|---|---|---|
| 侧栏宽 | 280（min 240 / max 800 / 主区保底 540），可拖拽 | **本轮固定 280**；窗口 < 760px 自动隐藏；拖拽记 backlog |
| 侧栏底 / 主区底 | `#EFF0F1` / `#FFFFFF` | `cx.theme().sidebar` / `cx.theme().background` |
| 侧栏行 | 行高 30、行距 1、圆角 9、缩进 14/级 | 同 |
| 侧栏图标 | 容器 20×20、图标 18px、文字左 padding 9 | 同（Lucide `IconName`） |
| 侧栏文字 | 13px / 行高 30；分组标题 34px 行高、13px SEMIBOLD | 同 |
| 选中 / hover | 黑 7.2% / 黑 4.5% 填充（**无边框**） | `sidebar_accent` 一档 / 更浅档；全侧栏统一用填充，不用描边 |
| 顶栏 | 高 48、按钮 32、间距 2 | 现有顶栏按此校正 |
| 设置导航 | 与侧栏同几何（行 30 / **高亮块 28** → 相邻高亮 2px、圆角 9、图标 18px） | **直接调 `App::render_row`**；底色 `rail_base().alpha(rail_alpha)` 与 `hover_fills()` 同侧栏（§10.3 返工口径） |
| 设置内容列 | 960（= 640 × 1.5，所有者要求），居中 | Q-017 自绘（弃用 `Settings` 固定布局）；取代本表原 640 / 760 |
| 设置页标题 / 分组标题 | 22px/28 SEMIBOLD / 13px/18 SEMIBOLD，分组间距 32 | 同 |
| 卡片与行 | 圆角 16 + 1px 边框；行内边距 18×17、最小高 62；行间 1px 分隔 | Q-017 自绘（`settings_widgets::card` / `setting_row`）；取代本表原 16×14 / 48 |
| 开关 / 下拉 | Switch 32×18；下拉高 32、圆角 10、最大宽 220 | 开关用 gpui-kit `Switch`；下拉触发器自绘，**面板与主页 `menu_item` 全局统一**（左文字或图标 + 文字、右 ✓ 勾位、无搜索框、无焦点圈） |

## 8. 切片与自验

| 编号 | 切片 | 自验要点 |
|---|---|---|
| Q-012 | 工作区：文件夹侧栏 + 多文档切换 + 配置扩展 + 命令行文件夹参数 | ① 传文件夹 → 树多级、目录在前、只收 `.md`、跳过噪音目录 ② 点文件 → 主区切换，编辑器 / 预览 / 译文视图内容正确 ③ 脏切换三选结果正确（取消留在原文档且仍脏）④ 切换后 `Ctrl+Z` 不撤回到上一篇；译文缓存按新路径加载 ⑤ 翻译中切换 → 自动中断且已译段落盘 ⑥ 大目录扫描与切换不阻塞 UI 线程 ⑦ 侧栏固定 280、窄窗口自动隐藏（拖拽记 backlog）⑧ `workspace.rs` 单测覆盖排序 / 过滤 / 深度 / 符号链接 ⑨ 门禁三连 + check-size + check-secrets 绿 |
| Q-015 | GUI 设置页六分区 | ① 主题 / 语言切换即时生效并写回 `config.json`，重启保持 ② provider 四项可改并写回，改后翻译可用；无效 key 给可读原因 ③ API key 输入遮罩（无原生支持时按替代方案并记录风险）④ 文档库分区添加 / 移除文件夹与侧栏同步 ⑤ 快捷键分区用 `Kbd` 列真实键位 ⑥ 关于分区显示版本与许可证 ⑦ 门禁三连 + check-size + check-secrets 绿 |

## 9. 风险

| 风险 | 对策 |
|---|---|
| `EditorState` 整体替换内容后撤销栈残留旧文档 | 已按源码核实：`set_value` 清空撤销栈且不发 Change 事件——换文档时直接 `set_value` 即可（Q-012 实测 `Ctrl+Z` 不回上一篇） |
| API key 明文显示 | **原生支持**：`InputState::new(window, cx).masked(true)` + `Input::mask_toggle()`（右侧「显示 / 隐藏」按钮）；`value()` 仍返回真实文本，遮罩只影响渲染 |
| 大目录扫描阻塞 UI | 扫描与解析都放 `background_executor`，用递增序号丢弃过期结果（沿用 Q-010 模式）。Q-012 实测：5 万文件目录启动 395ms 内 UI 可交互，展开 500 个子目录 FRAME 1.7ms / P95 1.9ms |
| **切换文档时上一篇已译段落丢失** | **实测暴露并已修**：收尾的 `finish_translation` 认 session，切换后直接返回不落盘，而 `switch_to` 已把缓存换成新文档的 → 改为 `switch_to` 在换缓存前先 `save_cache()`，`save_cache` 返回失败原因由调用方落状态栏 |
| **`Settings` 字段的 `value` 闭包在渲染期间被调用，不能读 `App` 实体** | **实测确认**（与 P-010 坑 2 同源）：字段值另存一份镜像 `SettingsMirror`（`Rc<Cell>` / `Rc<RefCell>`），渲染期间读镜像；写回时才经 `WeakEntity<App>::update` 落配置并重建 provider |
| 设置页改动 provider 后翻译入口仍指向旧 provider | 写回配置后立即 `OpenAiCompatible::from_sources` 重建；失败时保留旧 provider 并在状态栏给原因；`--mock-translator` 下不重建并明示 |
| 侧栏树与设置页导航宽度不一致 | `Settings::sidebar_width(SIDEBAR_WIDTH)` 沿用文档侧栏的 280 |
| 设置内容列宽 640（快捷键 760）、居中 | **未做**：`Settings` 组件自带的列表布局不可插入最大宽度约束，本轮用组件默认布局 |

## 10. 视觉重做（Q-016 ~ Q-018）

来源：所有者 2026-12-04 反馈「连 demo 玩具都不如」，裁定**几何与视觉以 Quiet 截图为准**（所有者「UI 强制法典」在冲突处让位），
并给出九条硬要求；随后裁定**宫格的真实缩略图卡片 + 文件夹卡必须实现**。原型（`tmp/prototype/index.html`，不入库）
已按 Quiet 截图与 quiet-md 源码逐项对齐，度量面板 54 项全绿，本节是把它落到 Rust 的设计。

### 10.1 能力边界（按 gpui 0.3.15 / gpui-kit 0.12 源码核实，不是猜测）

| 需要 | 实际能力 | 落法 |
|---|---|---|
| 毛玻璃 | 元素级**没有** `backdrop_blur` / `filter`；窗口层走 `WindowBackgroundAppearance::Blurred`（Windows 后端 = `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)`），交换链是 `DXGI_ALPHA_MODE_PREMULTIPLIED`，非 Opaque 时清屏全透明。**2026-12-05 第四次核对已定位真拦路层**：`gpui-component` 的 `WindowState` 插件在 `RootPlugin::style` 里给整窗表面精修 `.bg(theme.background)`，这层不透明底色盖在一切之上（比根元素铺底更底层），前三次「改根铺底 / 删贴图」都没动它，所以永远看到白底。| `glass.rs`：①`set_background_appearance(Blurred)`；②把 `Root` 的 `style().background` 覆盖为透明（渲染期间改会撞租借，故 `cx.defer` 到本轮末尾）；侧栏只铺 `rail_base().alpha(rail_alpha)` 一层。证据见 P-017 |
| 子树 transform | **没有** `Styled::transform`（只有图片 / SVG 吃 `TransformationMatrix`） | 卡片 hover 上浮用 `EffectTransition::slide_y`（改布局位置），不能 scale |
| 布局属性动画 | **有**：`with_animation(id, anim, \|el, d\| el.w(..))` 每帧先跑 animator 再 `request_layout`；另有 `EffectTransition`（`width` / `height` / `fade` / `slide_x` / `slide_y`）与 `spring(...)` | 侧栏收缩、折叠展开、segmented 滑块都用它 |
| 缩略图 0.28 重排 | **可行**：`TextView` 的 `body_font_size` 继承祖先 `.text_size()`，标题按它等比缩放（`text/node.rs:3516-3549`） | `div().text_size(px(15. * 0.28)).child(TextView::new(&state).style(...))`，与 quiet-md 机制一致 |
| 大量卡片 | `v_virtual_list(view, id, item_sizes: Rc<Vec<Size<Pixels>>>, f)` | 宫格**每行一个 item**（size = (avail, card_h + gap)） |
| 下拉动效 | `Popover` 内置**进场**（150ms `ease_out_cubic` + opacity + top），官方明确**无出场** | 进场复用内置；出场自绘（延迟关闭一帧 + `EffectTransition::fade`） |
| 开关滑动 | `Switch` 的 thumb 已用 `spring(...)` 滑动 | 直接用组件，不自绘 |
| 图标 | 默认子集 106 个缺 `languages` / `trash` / `save` / `download` / `ellipsis` 等；完整目录 1830 个（`AllAssets`） | 注册 `AllAssets`；两态图标用独立 SVG（`folder-closed` / `folder-open`、`chevron-down` / `chevron-right`、`eye` / `eye-off`、`panel-left` / `panel-left-open`、`sun` / `moon`），**不旋转同一图形** |
| 4 级文字明暗 | 语义 token 只有 3 级（`foreground` / `muted_foreground` / `border`） | ink = `foreground`、ink-2 = `muted_foreground`、muted = `muted_foreground.alpha(0.75)`、subtle = `foreground.alpha(0.45)` |

### 10.2 Q-016 侧栏 + 顶栏

- **侧栏树改为自绘**（放弃 gpui-kit `tree`）：`tree()` 的 `render_item` 签名限定返回 `ListItem`，组件内部强制
  `.selected(...)` 覆盖选中样式，且展开收起是**直接增删行**（无高度过渡）——三条都挡住本轮要求。
  自绘后需要自己承担：扁平化可见节点、展开态、滚动。**虚拟化与键盘导航记 backlog**（触发条件：工作区大到侧栏卡顿）。
- **行与高亮**：行 30px，高亮块 28px（上下各 1px）→ **相邻两个高亮之间正好 2px**（所有者硬要求）；
  高亮是圆角 9 的填充、**无边框**；token 覆盖 `list_hover` = `rgba(0,0,0,.045)`、`list_active` = `rgba(0,0,0,.072)`，
  并让 `active_highlight = true`（选中时只换底色、不改文字色，文字色由行自己控）。
- **明暗**：未选中行文字 ink-2 + 图标 muted；hover 文字 ink + 图标 ink-2；选中文字 ink + 字重 500 + 图标 ink。
- **图标两态**：目录展开 `folder-open` / 收起 `folder-closed`；工作区箭头 `chevron-down` / `chevron-right`；
  侧栏开关 `panel-left` / `panel-left-open`。
- **折叠展开**：容器 `height` 过渡 200ms；**侧栏收缩**：`width` 280 → 0 过渡 260ms。
- **顶栏**：高 48、**无背景、无下边框、零文字按钮**；左面包屑（父级 muted、当前 ink，中间 `chevron-right`）；
  右侧 pane segmented（纯图标）+ 1px 竖线 + 图标组（翻译 / 保存 / 导出 / 更多）。**移除顶栏的主题与 HUD 开关**
  （设置页已有，同一动作只放一处）。窗口控制仍用系统标题栏（自绘无边框窗口记 backlog）。

### 10.3 Q-017 自绘设置页

弃用 gpui-kit `Settings`（`list` + `px_4` 固定结构，插不进最大宽与居中，也没有滑动滑块与气泡）。

- **骨架唯一出口**（2026-12-05 三次返工定案）：`render_settings` 统一负责「左栏可见性 + 顶栏 + 内容列」，
  页面函数只产出内容、一律 `w_full()`，**不自带宽度、不加页面级内边距**——页面各写 `w(960)` 正是窄窗口被裁切的根因。
- 内容列上限 **720px**，窗口更窄时占满可用宽度（左右各 24、上 40、下 60）；页标题 22 SEMIBOLD；
  分组标题 13 SEMIBOLD ink-2；卡片圆角 16 + 1px border；行内边距 18 × 17、行最小高 62。
- 行标题 15 SEMIBOLD ink；**二级说明 13 muted、强制一行**（`truncate`），超出时自动加 `circle-question-mark`
  按钮 → `Popover` 气泡（max-width 320）显示全文。文案全部压到一行内。
- segmented 滑动滑块；开关用 `Switch`（弹簧滑动已内置）；下拉用 `Popover` + **全局统一菜单规格**。
- 导航含「设置」标题与分区图标；外观分区新增「毛玻璃」开关与「不透明度」滑块（写回 `rail_glass` / `rail_opacity`）。
- 六分区功能与 Q-015 **等价**（主题 / 语言 / 启动项 / provider 四项 / API key 遮罩 / 文档库增删 / 快捷键真实键位 / 关于）。
- 分区归属：「文档默认显示 / 翻译默认显示」属**行为偏好**，归**通用**；外观分区只留主题 / 毛玻璃 / 不透明度。

**实现口径（2026-12-05 所有者目测返工后定案）：**

> **唯一基准是本项目自己已成型的主页面**；Quiet 截图只作参考。设置页不另造第二套几何 / 色阶 / 控件，
> 能复用的直接调主页实现——所有者 2026-12-05 明确裁决「主页面已经成型，设置页套着走就行了」。

- **左栏 = 文档侧栏（同一份实现，两块函数）**：`sidebar::rail_spacer(open)` 负责**在布局里让出 280px**
  （一次性，不做动画），`sidebar::rail_panel(id, open, bg, border, inner)` 是**贴边浮层**：绝对定位、
  宽 `SIDEBAR_WIDTH`、底色 `rail_base().alpha(rail_alpha)`、右边框，宽度弹簧收放（`with_spring`，0 ↔ 280）。
  为什么必须拆成两块：预览用的 `TextView` 在**宽度变化时会重新测量全部块**（`ListState::measure_all`），
  宽度若逐帧动画，6.7k 行的文档每帧都要全文重排——实测 release 52ms/帧、debug 425ms/帧，
  展开一次要卡一秒多。改成「正文让位一次 + 面板自己滑」后，动画帧回到 7ms，
  每次收放只留下一次重排（200KB 样例 0.2–0.4s，普通文档无感）。证据见 P-018。
  **「隐藏」只允许一种表达**：`open = false` 时面板宽度收到 0（元素仍在），不再用「条件渲染直接不画」——
  那是设置页上一版的做法，因为没有元素状态，收缩只能瞬变，主页却是弹簧过渡，于是「同一属性」两页两种观感。
  顶部 48px 区（同 `RAIL_TOP_HEIGHT`）、13px 文字。**可见性与主页同一函数** `sidebar_visible(window)`
  ——手动收起或窗口窄于 `SIDEBAR_HIDE_BELOW`（760）自动隐藏、拉宽自动展开，且不改写 `sidebar_open`
  （窄窗口不算用户意图）；不可见时顶栏左侧留展开入口（图标 `PanelLeftOpen`，缩进统一取
  `RAIL_HEADER_PAD`（12），**两页同一 x**），点击留在设置页；可见时左栏顶部的收起图标 `PanelLeft`，
  也与主页侧栏同一个。导航行**直接调 `App::render_row`**——
  30 行容器 + 28 高亮块 + 圆角 9 + `hover_fills()` 统一色，因此**相邻高亮之间恒为 2px**
  （所有者硬要求，§10.2 同源）；选中 / hover / 图标 18 / 文字 13 / 字重与侧栏逐字段一致。
- **色阶**：`ink` / `ink2` / `muted` / `hover_fills` 一律引用 `sidebar.rs`，设置页不定义第二套明暗。
- **分段开关 = 顶栏布局切换**：整仓只有 `segmented.rs` 一份实现（`SegLabel::{Icon, Text}` 决定图标还是
  文字），顶栏三个图标与设置页「主题 / 文档默认显示 / 翻译默认方式」共用；滑块不带描边与阴影，
  轨道 `muted.alpha(0.85)`。上一版设置页另写了一份，滑块状态因此和主页对不上（所有者指出的「多一圈」）。
- **图标按钮**：`title_bar::icon_button` 是唯一实现（32×32、圆角 8、图标 18、`ink2`、hover 换底色、
  500ms 后弹气泡），`sidebar::icon_button` 只做参数适配，不再各写一套样式。
- **下拉面板全局统一**：条目共用 `translate_group::menu_item`——30 高、圆角 7、hover 换底色，
  **左侧纯文字或「图标 + 文字」、右侧固定 16 宽 ✓ 勾位**；面板统一 `min_w 200` / `p 4` /
  圆角 10 / `popover` 底 + 1px 边框 + `shadow_lg`。主页翻译菜单与设置页下拉用同一个函数。
  **不放搜索框**（`Input` 会带焦点环）、**不做点击后一圈焦点高亮**、**不给选中项加背景高亮或文字加亮**，
  当前值只靠右侧 ✓ 表达；打开态只换底色，不改触发器边框颜色。
- **触发器**：高 32、圆角 10、最大宽 220，显示**当前值的中文文案**；英文枚举值只用于比较、不显示。
- **segmented**：几何 / 颜色 / 动效引用 `title_bar.rs` 的 `SEG_*`（`SEG_PAD` 2 / 高 28 / 圆角 10 + thumb 8 /
  200ms），仅按钮宽度按文案长度自适应。
- **模块拆分**：`settings_view.rs`（入口 / 导航 / 镜像 / setter）、`settings_pages.rs`（六分区内容）、
  `settings_widgets.rs`（行 / segmented / 下拉 / 气泡）、`settings_values.rs`（常量 + 值转换）。
  单文件守 600 行硬上限。
- **下拉不用 `Combobox`**：`ComboboxState` 的 items 存在实体里，界面语言切换后要 `set_items` 重建，
  而该调用需要 `&mut Window` 参数、setter 链条拿不到；改用 `base::Popover::trigger_with` +
  共享菜单条目，选项文案在 render 时读 `locale` 生成，语言切换自然更新。
- **进出场**：Popover 进场用框架内置 150ms；出场框架明确不支持（关闭即移除），
  本轮不伪造延迟关闭，记已知限制。
- **说明气泡**：组件图标子集无 question-mark，用已登记的 `IconName::Info` 作问号位；
  气泡用 `base::Popover`（max-width 320），只有说明超出一行才显示按钮。
- **滑块**：不透明度用 `Slider` 组件 + `SliderState::new().min(40).max(100).step(1)`，
  订阅 `SliderEvent::Change` 取 `value.end()` 写回 `config.rail_opacity`。
- **导航选中态**：分区切换只换右侧内容，不改 `App` 的栏目实体；当前分区用 `App` 上的
  `settings_page: SettingsPageId` 记录，重渲染时按它生成导航高亮。

### 10.4 Q-018 文档库宫格

列数与卡片几何**照抄 quiet-md 公式**（`src/folder_page.rs:1049-1066`），不自创响应式规则：

```
avail  = 视口宽 − 侧栏宽 − 48          // 左右各 24 padding
gap    = 该层含纯文件夹 ? 24 : 16
wide   = max(1, floor((avail + gap) / (200 + gap)))
n      = wide >= 4 ? max(4, floor((avail + gap) / (240 + gap)))
                 : clamp(floor((avail + gap) / (160 + gap)), 1, 3)
col_w  = (avail − gap × (n − 1)) / n    // 唯一随窗口等比的量
card_h = col_w × 1.2                    // 固定 5:6
```

- 缩略图 = `TextView` + `text_size(px(15 × 0.28))` 线性重排（正文 15→4.2px、标题 28→7.84px；
  代码块字号 / 圆角 / 内边距、表格单元格内边距、引用块、段落间距都用 `TextViewStyle` 覆盖）。
- 文档卡：圆角 32、0.5 发丝线、`drop(.035, 8, 22, −2)`、hover 环 3px、内边距 18、卡内标题 14 / 20 BOLD（不缩放）。
- 文件夹卡：背板圆角 18 + tab（40% 宽 × 6% 高）+ 3 张纸（80% × 64%、圆角 10、位姿
  `(0, .16, 0°)` `(.03, .135, 2.5°)` `(−.035, .115, −3°)`）+ 斜切前片 + 标签（15 / 22 SEMIBOLD + 12 / 18 计数）。
- 承载：`v_virtual_list` 每行一个 item；窗口尺寸变化时重算 `n` / `col_w`（只改样式与 item_sizes，不重建内容）。
- 侧栏点工作区 → 进宫格；点文档卡 → 进文档视图；点文件夹卡 → 进子目录。

### 10.5 动效清单（统一缓动 `cubic-bezier(.2,.8,.2,1)`）

| 对象 | 时长 |
|---|---|
| hover（按钮 / 行高亮 / 卡片边框） | 150ms |
| 折叠展开、segmented 滑块、开关、下拉进出场 | 200ms |
| 侧栏收缩、文件夹卡纸张抬升 | 260ms |
