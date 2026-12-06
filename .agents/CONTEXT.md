# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-07（会话主题：**Q-044 大纲侧边面板**）

## 当前状态（对照 roadmap 看板）

- **Q-044 ✅ 2026-12-07**：目录从顶栏 Popover 改成**侧边面板**：宽窗口占一栏（240），
  可用宽 < 1150 时变悬浮（92% 不透明、圆角 10、阴影）；可左右切换（配置 `outline_side`，
  重启保留），header 两个控件按侧别镜像；设置 › 外观新增「目录默认停靠位置」
  （左侧 / 右侧）；条目最多一级缩进（H1/H2 不缩进，H3+ 缩进 12）；默认 `ink2`，
  点击项 `ink`；无选中背景；点击把原文 / 译文滚到对应标题。**待所有者手验。**
- **Q-040~Q-043 ✅ 2026-12-07（所有者验收通过）**：阅读区飞书文档主题（亮 / 暗）、
  frontmatter 元数据表（默认折叠）、代码高亮、数学公式（行内基线对齐）、Mermaid、图片。
- **Q-039 ✅**：内置免费源 / 模型分段配置；**待所有者手验**。
- **Q-038 🔄**：剩目录联动收尾（模型别名、按模型连通性、「从其他工具导入」按需）。
- Q-037 / Q-036 / Q-034 / Q-033 / Q-032 / Q-030 ✅；Q-031 待手验；Q-027 待目测。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-044）

- **`outline.rs`**：`render_outline_button` 改成开关（源码布局禁用）；`outline_panel(floating)`
  画面板（占栏与正文同底色、无竖线、列表底部留白 24；悬浮才铺半透明底 + 圆角；
  header 按侧别镜像：停左 `«`+`⇆`，停右 `⇆`+`»`）；`open_outline` / `close_outline`
  管开关与关闭动画（关闭后 320ms 才卸载）；`outline_floating(viewport)`
  用 `视口宽 - 侧栏宽 < 1150` 判定悬浮；`outline_item` 一级缩进 + 颜色规则。
  界面文案「大纲」统一改称「目录」（`Text::Outline`，英文 Contents）。
- **`panes.rs`**：占栏宽度用 `rail::RAIL_SPRING` 弹簧（安全时占位一起滑，否则内容裁剪滑入
  滑出）；悬浮 260ms 位移 + 淡入淡出，关闭反向。
- **`panes.rs`**：`reading_with_outline(window, capped)` 把面板贴在**阅读栏**一侧（不是整页），
  Split 下夹在右栏里，不挤压编辑器；悬浮用 relative 容器 + absolute 覆盖层。
  `render_body` 改为接收 `window`。
- **`loommd-config`**：`OutlineSide { Left, Right }`（默认 Left，serde snake_case）；
  `Config.outline_side` 有默认值，旧配置自动补齐；切边后 `save_config` 立即落盘。
- **设置项**：设置 › 外观 ›「目录默认停靠位置」（左侧 / 右侧 segmented），读写同一个
  `outline_side`；`⇆` 也会同步 `SettingsMirror.outline_side` 与滑块起点。
- **`app.rs`**：新增 `outline_active: Option<usize>`（点击项加深；收面板时清空）与
  `seg_outline_from`。
- **设计文档**：`docs/design/plans/phase-8-outline-panel.md`（形态、数据、验收、限制）。

## 验收证据（分级，不混用）

- **passed（真机，`排版语法演示.md`）**：宽窗口占栏（左 / 右两种侧别，与正文同底色、
  无竖线、底部留白一致）；窄窗口悬浮（半透明 + 圆角 + 阴影，正文不被挤窄）；
  `«` / `»` 关闭与 `⇆` 换边的位置镜像；设置 › 外观「目录默认停靠位置」立即写盘并在
  `config.json` 核对；H1/H2 不缩进、H3+ 一级；点击标题滚动；顶栏 tooltip 显示「目录」；
  占栏展开 / 收起弹簧、悬浮滑入淡入与反向滑出（动画中途截图确认）。
- **passed（门禁）**：fmt；clippy `-D warnings`；`cargo test --workspace --locked`；
  `check-size`（软提醒）；`check-secrets`。
- **not run**：暗色主题下的面板观感；macOS / Linux；超长目录滚动性能。

## 下一步

1. **所有者手验 Q-044**：宽 / 窄窗口两种形态、左右切换、颜色与缩进。
2. Q-038 目录联动收尾；Q-039 / Q-031 手验。
3. 大纲的**滚动跟随**未做（当前项只跟点击）：`TextViewState::scroll_offset` 是私有，
   `list_state()` 公开但 item→heading 映射未做；要做得先给上游加只读滚动偏移或映射。
4. Markdown 渲染遗留按需收：脚注上标、`==高亮==`、嵌套字母编号（上游）、超大图片
   max-width、Mermaid 首次绘制移后台、行内大分式的上边界。
5. 视觉类任务开工先读 `docs/design/ui/visual-baseline.md`（AGENTS 已挂在必经流程）。

## 坑与注意

- **面板贴在阅读栏里，不套整页**：占栏套整页会挤掉 Split 的预览栏（真机验证过）；悬浮则
  反过来必须挂在 `render_body` 的整页容器上，否则被窄右栏裁掉。改布局时保持这两个挂点。
- **2026-12-07 界面字重门槛**：UI 与文档一致，标题 / 行标题最高 500（MEDIUM），
  不用 600/700（中文发虚发黑）；视觉基准 §1 已写明。
- **视觉基准（P-025）**：视觉任务不照参考实现的 CSS 字面值，按实物与 112 稿逐项对照；
  表格圆角 8、标题 500、图片居中 + alt 题注、Mermaid 彩色都在基准里写死。
- **P-024**：多个 tree-sitter 语言 feature 后 rustc 命令行超 Windows 限制，sccache
  spawn 失败；构建时 `$env:RUSTC_WRAPPER=""`。
- **frontmatter 解析是自研轻量版**：只认顶层简单映射与 `>-` / `|-` 块标量；折叠表的
  header 元素 id 必须与 keyed-state id 不同（同 id 点击失效）。
- **插件是每帧重建的**：`panes.rs::markdown_extensions()` 每帧构造一次；gpui-base 用
  parser configuration 比较避免重解析，不要在插件里放昂贵状态。
- **暗色文档主题是独立 token**：改色改 `document_theme` 的 `DARK` 表，不要猜。
- **tmp 探针**：用完删本轮截图目录（`tmp/outline`）。
