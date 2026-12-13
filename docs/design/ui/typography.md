# 界面字体标准

- 状态：现行（2026-12-13）
- 何时读：写界面文字、标题、按钮 / 菜单 / 侧栏标签、状态栏之前
- 关联：[icon-system](icon-system.md) · [visual-baseline](visual-baseline.md)（文档正文另有一套） · 参考 plinth 的 UI 尺度

## 1. 字号

| 档 | px | 用途 |
|---|---|---|
| 小字 | 11（`font_size_sm`） | 描述、状态栏、副标题、计数 |
| 正文 | **13**（`font_size`） | 界面正文、侧栏行、菜单、按钮、设置项 |
| 标题 | 17（`font_size_heading`） | 空态标题、卡片标题 |
| 页面标题 | 20 | 设置页 / 页面级标题 |

- 界面基准 13：取 plinth 的 UI 尺度（cpui 在 Windows 默认 14）。`tokens::app_theme` 用
  `with_font_size(13.0)` 统一，系统字号缩放仍然保留。
- 阅读区正文的字号、行高按 [visual-baseline](visual-baseline.md)，不受这里约束。

## 2. 字重

- **界面只用 400**。标题靠字号与颜色分层，不用 500 / 600——中文 500 在 Windows 上看起来
  像刻意加粗。
- 文档正文 / 标题按 visual-baseline（正文 400、标题 500）。

## 3. 颜色

| 状态 | 颜色 |
|---|---|
| 默认 | `muted_foreground`（浅灰） |
| 悬停 / 选中 / 当前项 | `foreground`（加深） |
| 次要说明（描述、状态栏） | `muted_foreground`（可再降到 80% 不透明） |
| 危险 | `danger` |
| 链接 / 品牌 | `accent` |

- 与图标同一套：默认浅灰、交互加深（见 [icon-system](icon-system.md)）。
- 输入框与编辑器里的**内容**用 `foreground`：正在编辑的文字不套浅灰；占位符用
  `muted_foreground`。
- 主按钮 / 危险按钮的文字用各自前景色（白），不套浅灰规则。

## 4. 落地位置

- 主题：`crates/aimio-app/src/tokens.rs` 的 `app_theme`。
- cpui：`Text` 默认色、`Button` 的 Ghost / Outline / Secondary 文字、`Menu` 行、
  `SidebarItem` 的文字与图标——默认浅灰，悬停 / 选中加深。
- 本仓：侧栏树行、当前工作区行、面包屑按交互加深；设置页页面标题用 `foreground`。

## 5. 检查清单

- [ ] 界面字号 ∈ {11, 13, 17, 20}，没有 14 / 15 混入
- [ ] 没有 `font_medium` / 500 / 600
- [ ] 默认浅灰、悬停 / 选中变前景；输入内容与主按钮例外
- [ ] 深色主题下同样成立
