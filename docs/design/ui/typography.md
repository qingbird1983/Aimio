# 界面字体标准

- 状态：生效（2026-12-24 归一，Q-204；原 2026-12-13）
- 何时读：写界面文字、标题、按钮 / 菜单 / 侧栏标签、状态栏之前
- 关联：[icon-system](icon-system.md) · [layout-standards](layout-standards.md) · [component-standards](component-standards.md) · [visual-baseline](visual-baseline.md)（文档正文另有一套） · 参考 plinth 的 UI 尺度

## 1. 字号（唯一四档 + 明示例外）

| 档 | px | 颜色 | 用途 |
|---|---|---|---|
| 大标题 | 20 | `foreground` | 页面级标题（设置页 / 主页品牌名） |
| 次标题 | 17（`font_size_heading`） | `foreground` | 对话框标题、空态标题、卡片/分组标题、设置页侧栏「设置」标题 |
| 正文 / 小标题 | **13**（`font_size`） | `foreground` | 分组标签、卡片正文、菜单、侧栏、文件树、面包屑、按钮、表头、列表行名称 |
| 说明 | 11（`font_size_sm`） | `muted_foreground` | 描述、状态栏、空态提示、快捷键、占位符、禁用态 |

- **禁止新增字号档**：不得出现 14 / 15 / 16 / 12 等字面值；正文/控件用 `theme.font_size`，说明用
  `theme.font_size_sm`，标题用 `theme.font_size_heading`，页面大标题固定 20（`font_size_title` 可替代）。
- **明示例外**（不可扩展）：阅读区状态栏 10px（`visual-baseline` §4.1）；品牌 logo 首字块字号 = logo 尺寸 ×0.5
  （`ui/provider_logo.rs`，图形标识不是界面文字）；文档正文/标题/代码/表格按 [visual-baseline](visual-baseline.md)。
- 颜色只有两档：`foreground`（标题与正文同档，靠字号分层）> `muted_foreground`（说明）。
- 控件默认取「正文 / 小标题」档；只有说明文字显式 `.muted()`（占位符、禁用态由控件负责）。
- 不要为某个页面单独发明颜色，也不要让标题比正文更深。
- 界面基准 13：取 plinth 的 UI 尺度（cpui 在 Windows 默认 14）。`tokens::app_theme` 用
  `with_font_size(13.0)` 统一，系统字号缩放仍然保留。
- 侧栏/导航行高亮文字与图标同用 `foreground`，说明用 `muted_foreground`；导航行图标默认 `muted_foreground`，
  悬停/当前/选中 `foreground`（见 icon-system §2）。
- 阅读区正文的字号、行高按 [visual-baseline](visual-baseline.md)，不受这里约束。
- 多行界面说明文字行高随字体默认（约 1.45），不单独写 `line_height` 裸值；列表/控件行高由 theme 控件高度、
  `row_height` 与 `layout-standards` 决定。

## 2. 字重（界面只用 400）

- **界面统一只用 400**：标题靠字号与颜色分层，不用 500 / 600——中文 500 在 Windows 上看起来
  像刻意加粗；禁止 `.font_medium()` / `.font_bold()`（守卫 `structure_guard::ui_font_weights_are_uniform`）。
- 明示例外：品牌 logo 首字块 500（`ui/provider_logo.rs`，图形标识）；文档正文 / 标题按 visual-baseline
  （正文 400、标题 500）；代码等宽字体按语法高亮定稿。
- 宫格卡片内文字（文档卡标题、文件夹卡名、前纸标题）统一用 400：2026-12-16 所有者修订，
  原先 Bold 700 的「文档微缩场景」例外取消（基准见 [gallery-cards](gallery-cards.md) §2.4/§4）。

## 3. 颜色

| 状态 | 颜色 |
|---|---|
| 大标题 / 次标题 / 正文 / 标签 / 控件文字 | `foreground`（同一档；标题靠字号区分） |
| 悬停 / 选中 / 当前项 | `foreground`（与正文同档，靠底色区分） |
| 次要说明（描述、状态栏、空态提示） | `muted_foreground`（显式 `.muted()`，保持浅色） |
| 危险 | `danger` |
| 链接 / 品牌 | `accent` |

- 文字与图标同一套：正文/标签/交互态用 `foreground`，说明与装饰图标用 `muted_foreground`（见 [icon-system](icon-system.md)）。
- 输入框与编辑器里的**内容**用 `foreground`：正在编辑的文字不套浅灰；占位符用
  `muted_foreground`。
- 主按钮 / 危险按钮的文字用各自前景色（白），不套浅灰规则。

## 4. 列表行距

有悬停 / 选中背景的列表行统一：**高亮高 = 行高 − 2，上下各留 1 → 相邻高亮间隔 2px**。

| 位置 | 行高 | 高亮 | 间隔 |
|---|---|---|---|
| 侧栏文件树 / 工作区行 | 30 | 28 | 2 |
| 设置页左导航 | 30 | 28 | 2 |
| 下拉菜单项 | 30 | 28 | 2 |
| combobox 选项 | 30 | 28 | 2 |

- 高亮**只在悬停 / 选中时出现**；未交互时完全透明，不带一层默认“暗影”。
- 侧栏导航行统一标准（2026-12-17：主侧栏树行 / 底部设置入口 / 设置页返回 / 设置页左导航同一口径）：
  高亮左右各 14、内高 28（上下各 1）、圆角 `theme.radius_sm`（4）、内边距 8；图标槽 = 字号 + 5
  （当前 18 外框，cpui 24 网格字形可见墨迹约 13.5px），图标与文字间隔 4 → 图标槽左缘 x=22、
  文字左缘 x=44；悬停底色 = 前景 0.072×0.5、选中 = 前景 0.072（亮暗同口径，
  `tokens::nav_fill` / `tokens::NAV_PAD_X` / `tokens::nav_icon_slot`）。
- 下拉菜单与右键菜单是同一套（`dropdown_menu` / `context_menu` 都走 `menu_panel`，项间 0）；
  不要用通用 `popover` 承载菜单项——它的 8px 容器间距会让菜单行距翻倍。
- 分组分隔线不属于列表行，间距按分组规则。

## 5. 落地位置

- 主题：`crates/aimio-app/src/tokens.rs` 的 `app_theme`。
- cpui：`Text` 默认色、`Button` 的 Ghost / Outline / Secondary 文字、`Menu` 行、
  `SidebarItem` 的文字与图标——默认浅灰，悬停 / 选中加深。
- 本仓：侧栏树行、当前工作区行、面包屑按交互加深；设置页页面标题用 `foreground`。
- 侧栏导航行几何/取色统一在 `crates/aimio-app/src/ui/tokens.rs`（`NAV_*` / `nav_fill` / `nav_icon_slot`）；
  设置页左导航、底部设置入口与设置页返回统一走 `ui::components::nav_row`（与自绘树行同口径）。
- 菜单面板（右键菜单 / 三点菜单 / 顶栏「更多」）：文字保持前景色；图标默认 `muted_foreground`，
  悬停 / 聚焦 / 子菜单展开 / 选中到 `foreground`（cpui 本地 `ui/menu.rs` 补丁；见 `icon-system.md` §3.1）。

## 6. 检查清单

- [ ] 界面字号 ∈ {11, 13, 17, 20}，没有 14 / 15 混入（明示例外除外）
- [ ] 没有 `font_medium` / `font_bold` / 500 / 600（明示例外除外）
- [ ] 默认浅灰、悬停 / 选中变前景；输入内容与主按钮例外
- [ ] 列表行高亮只在悬停 / 选中出现，相邻间隔 2px，未交互不带底色
- [ ] 深色主题下同样成立
