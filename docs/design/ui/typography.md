# 界面字体标准

- 状态：现行（2026-12-13）
- 何时读：写界面文字、标题、按钮 / 菜单 / 侧栏标签、状态栏之前
- 关联：[icon-system](icon-system.md) · [visual-baseline](visual-baseline.md)（文档正文另有一套） · 参考 plinth 的 UI 尺度

## 1. 字号

| 档 | px | 颜色 | 用途 |
|---|---|---|---|
| 大标题 | 20 | `heading_color`（最深） | 设置页 / 页面级标题 |
| 次标题 | 17（`font_size_heading`） | `heading_color` | 空态标题、卡片标题 |
| 正文 / 小标题 | **13**（`font_size`） | `foreground` | 分组标题、卡片标签、菜单、侧栏、文件树、面包屑、按钮、表头 |
| 说明 | 11（`font_size_sm`） | `muted_foreground` | 描述、状态栏、空态提示、快捷键、占位符、禁用态 |

- 颜色只有三档：`heading_color` > `foreground` > `muted_foreground`；同一档位全应用共用。
- 控件默认取「正文 / 小标题」档；只有说明文字显式 `.muted()`（占位符、禁用态由控件负责）。
- `heading_color` 比 `foreground` 再深一档（暗色更亮）；不要为某个页面单独发明颜色。
- 界面基准 13：取 plinth 的 UI 尺度（cpui 在 Windows 默认 14）。`tokens::app_theme` 用
  `with_font_size(13.0)` 统一，系统字号缩放仍然保留。
- 阅读区正文的字号、行高按 [visual-baseline](visual-baseline.md)，不受这里约束。

## 2. 字重

- **界面只用 400**。标题靠字号与颜色分层，不用 500 / 600——中文 500 在 Windows 上看起来
  像刻意加粗。
- 文档正文 / 标题按 visual-baseline（正文 400、标题 500）。
- **例外：宫格卡片内文字**（卡名 15 Bold、前纸标题 12 Bold、文档卡标题 Bold）属「文档
  微缩场景」而非界面 chrome，用 700——基准见 [gallery-cards](gallery-cards.md)（2026-12-13
  定稿 §11，对照 briefs/222 实机）。

## 3. 颜色

| 状态 | 颜色 |
|---|---|
| 正文 / 标签 / 控件文字 | `foreground`（加深；cpui `Text` 默认色，本地补丁） |
| 悬停 / 选中 / 当前项 | `foreground`（与正文同档，靠底色区分） |
| 页面主标题（设置页标题、空态标题、面包屑当前项） | `tokens::heading_color`：比 `foreground` 再深一档（暗色更亮） |
| 次要说明（描述、状态栏、空态提示） | `muted_foreground`（显式 `.muted()`，保持浅色） |
| 危险 | `danger` |
| 链接 / 品牌 | `accent` |

- 与图标同一套：默认浅灰、交互加深（见 [icon-system](icon-system.md)）。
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
- 下拉菜单与右键菜单是同一套（`dropdown_menu` / `context_menu` 都走 `menu_panel`，项间 0）；
  不要用通用 `popover` 承载菜单项——它的 8px 容器间距会让菜单行距翻倍。
- 分组分隔线不属于列表行，间距按分组规则。

## 5. 落地位置

- 主题：`crates/aimio-app/src/tokens.rs` 的 `app_theme`。
- cpui：`Text` 默认色、`Button` 的 Ghost / Outline / Secondary 文字、`Menu` 行、
  `SidebarItem` 的文字与图标——默认浅灰，悬停 / 选中加深。
- 本仓：侧栏树行、当前工作区行、面包屑按交互加深；设置页页面标题用 `foreground`。

## 6. 检查清单

- [ ] 界面字号 ∈ {11, 13, 17, 20}，没有 14 / 15 混入
- [ ] 没有 `font_medium` / 500 / 600
- [ ] 默认浅灰、悬停 / 选中变前景；输入内容与主按钮例外
- [ ] 列表行高亮只在悬停 / 选中出现，相邻间隔 2px，未交互不带底色
- [ ] 深色主题下同样成立
