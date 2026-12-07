# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-07（会话主题：**Q-049 项目更名为 Aimio**）

## 当前状态（对照 roadmap 看板）

- **Q-049 ✅ 2026-12-07**：项目更名 **Aimio**（读音 /eɪˈmiːəʊ/，中文名「艾米欧」）。
  crate 目录与包名改 `aimio-*`、入口 `aimio.exe`、窗口标题、配置目录 `%APPDATA%\Aimio` /
  `~/.config/aimio`、环境变量 `AIMIO_*`、图标文件名、活文档全部切换；`CHANGELOG` 顶部有记录。
  **旧 `%APPDATA%\LoomMD` 不自动迁移**（需要时手动改名）；图标已换新标（见 Q-050：
  AM 连字 + 深墨蓝底 + 外缘高光，A 白在前、M 蓝在后；纸页方案留在 `alternate/paper/`）。
  历史档案（CHANGELOG 旧条目 / `docs/design/plans/` / `.agents/pitfalls/`）保留原名。
- **Q-044 ✅ 2026-12-07**：目录从顶栏 Popover 改成**页边浮层**（照 quiet-md `catalogue.rs`）：
  排在正文页边、正文列不移动；页边放不下 / 分栏 / 全宽时改悬浮玻璃层（底边距窗口 26）；
  可左右切换并写配置（设置 › 外观「目录默认停靠位置」同源），header 控件按侧别镜像；
  条目最多一级缩进；默认 `ink2`、当前项 `ink`，无选中背景；**当前项跟随正文滚动**
  （250ms 轮询可见块，目录列表同步滚到该项）。**待所有者手验。**
- **Q-040~Q-043 ✅ 2026-12-07（所有者验收通过）**：阅读区飞书文档主题（亮 / 暗）、
  frontmatter 元数据表（默认折叠）、代码高亮、数学公式（行内基线对齐）、Mermaid、图片。
- **Q-039 ✅**：内置免费源 / 模型分段配置；**待所有者手验**。
- **Q-038 🔄**：剩目录联动收尾（模型别名、按模型连通性、「从其他工具导入」按需）。
- Q-037 / Q-036 / Q-034 / Q-033 / Q-032 / Q-030 ✅；Q-031 待手验；Q-027 待目测。
- git：main 已推送到 `origin`（GitHub `qingbird1983/Aimio`，HTTPS；2026-12-07 首次推送）。
  **提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 上一轮完成了什么（Q-044）

- **`outline.rs`**：`render_outline_button` 改成开关（源码布局禁用）；`outline_panel(cx)`
  画面板（页边与正文同底色、无竖线；header 按侧别镜像：停左 `«`+`⇆`，停右 `⇆`+`»`）；
  `outline_docked(window, capped)` 用 quiet 的页边判据（`max((宽-上限)/2,66) >= 240+52`）；
  `open_outline` 起滚动跟随（220ms 轮询 `logical_scroll_top`），`close_outline` 停轮询；
  `OutlineList`（`ListState`）在 `sync` 条目数后 `scroll_to(当前项)` 置顶。
  界面文案「大纲」统一改称「目录」（`Text::Outline`，英文 Contents）。
- **`panes.rs`**：`reading(window, capped)` 返回“正文 + 目录层”的相对容器；目录是绝对定位
  浮层，不参与正文布局，Split 下只盖预览；`outline_layer` 用 `rail::RAIL_SPRING`
  动画宽度 0↔240，悬浮额外按宽度淡入淡出。**底部留白统一**：源码页 20、阅读栏 20、
  目录底边 20（悬浮 26）；预览原来的 24 内容留白 + 16 渐隐已删。
- **`boot.rs`**：窗口最小尺寸 480×480（与 quiet-md 一致）。
- **顶栏收缩顺序**：面包屑按可用宽度只保留最后一段（「… › 文件名」）；动作组从最左的
  布局切换开始整组让位（布局组 → 目录 → 翻译），左栏切换与窗口控制固定不缩。
- **`rail.rs`**：两种 `RailMotion` 共用同一棵子树与 id 路径（跨阈值不重挂文件树）；
  左栏几何里 `sidebar_need()`（左栏宽 + 480，默认 750）统一可见 / 自动收起 / 扩窗阈值，
  +40 滞回；窗口在最小宽度展开左栏时 `open_sidebar` 自动把窗口向右扩到 need。
- **`aimio-config`**：`OutlineSide { Left, Right }`（默认 Left，serde snake_case）；
  `Config.outline_side` 有默认值，旧配置自动补齐；切边后 `save_config` 立即落盘。
- **设置项**：设置 › 外观 ›「目录默认停靠位置」（左侧 / 右侧 segmented），读写同一个
  `outline_side`；`⇆` 也会同步 `SettingsMirror.outline_side` 与滑块起点。
- **`app.rs`**：`outline_active`（当前项）、`outline_watch`（滚动轮询任务）、
  `outline_list`（目录列表 ListState）、`seg_outline_from`。
- **设计文档**：`docs/design/plans/phase-8-outline-panel.md`（形态、数据、验收、限制）。

## 验收证据（分级，不混用）

- **passed（真机，`排版语法演示.md`）**：页边停靠（左 / 右两种侧别，正文不动、同底色、
  无竖线）；页边放不下 / 分栏悬浮（玻璃 + 圆角 + 阴影，底边 26，正文不被挤窄）；
  `«` / `»` 关闭与 `⇆` 换边的位置镜像；设置项写盘并在 `config.json` 核对；
  H1/H2 不缩进、H3+ 一级；点击标题滚动且目录列表跟随；
  **滚动正文时当前项加深、目录列表同步滚到当前项**；源码 / 预览 / 分栏底部留白一致；
  展开 / 收起宽度弹簧（中途截图确认）。
- **passed（门禁）**：fmt；clippy `-D warnings`；`cargo test --workspace --locked`；
  `check-size`（软提醒）；`check-secrets`。
- **not run**：暗色主题下的面板观感；macOS / Linux；超长目录滚动性能。
- **passed（真机，Q-047）**：窗口 480×520 时点顶栏展开左栏 → 窗口向右扩到 750
  （左栏 270 + 正文 480），侧栏正常显示；`sidebar_visible` 与展开阈值同为
  `sidebar_need()`（左栏宽 + 480）。
- **passed（磁盘，Q-048）**：`target/` 32.7 GB → 17.0 GB（PDB 与本地 crate 旧产物，
  依赖编译缓存保留）；sccache 20 GB → 8 GB（用户环境变量 `SCCACHE_CACHE_SIZE=8G`）；
  `scripts/clean-cache` 复跑生效。

## 下一步

1. 所有者已验收 Q-044 / Q-045 / Q-046 / Q-047，本轮收工；下一轮开工先清点 backlog。
2. 未验证：暗色主题下的目录观感；macOS / Linux；超长目录滚动性能。
3. 滚动跟随靠轮询（≤220ms 延迟，`TextView` 不派发滚动事件）；全宽档 / 分栏直接悬浮
   （不学 quiet 收窄正文）；目录列表置顶而非居中——都记在 phase-8 §7。
4. Markdown 渲染遗留按需收：脚注上标、`==高亮==`、嵌套字母编号（上游）、超大图片
   max-width、Mermaid 首次绘制移后台、行内大分式的上边界。
5. 视觉类任务开工先读 `docs/design/ui/visual-baseline.md`（AGENTS 已挂在必经流程）。

## 坑与注意

- **目录是页边浮层，不占正文布局**：默认停靠时正文列不移动；`reading` = content + layer，
  Split 下只盖预览。三种布局底部统一 `PAGE_BOTTOM`（20），悬浮面板底边 26。
- **预览不再有自己的底部留白**：页面统一 20；不要再给 `TextView` 加 `pb` 或底部渐隐，
  否则分栏时预览会比源码多出一截。
- **窗口最小尺寸 480×480**：与 quiet-md 一致；窗口再窄顶栏按此顺序让位：面包屑只留
  最后一段 → 布局组 → 目录 → 翻译；左栏切换与窗口控制始终保留。
- **展开左栏会扩窗**：`open_sidebar` 在窗口 < `sidebar_need()` 时 `window.resize`；
  `sidebar_visible`、自动收起与扩窗必须共用 `sidebar_need()`，否则把左栏拖窄后
  阈值不一致，点了展开却不显示。
- **宫格列宽按可见侧栏算**：`ensure_gallery` 用 `sidebar_visible` 决定 rail 占位，
  侧栏自动隐藏时必须是 0；否则最窄窗口会掉成 1 列并右侧留白。
- **左栏动效阈值会重挂文件树**：`RailMotion::Synced/Yielding` 必须共用同一棵子树与 id 路径
  （`rail` → `rail-rows`），否则窗口跨过 `侧栏宽 + 正文上限`（默认 1100 DIP）时文件树闪；
  窄窗自动收起有 40px 滞回（`sidebar_need()` 收起，+40 恢复；need = 左栏宽 + 480）。
- **滚动跟随靠轮询**：`TextView` 不派发滚动事件，`logical_scroll_top()` 是唯一稳定来源
  （与窗口化翻译同口径）；目录列表用 `ListState::scroll_to(ListOffset)` 置顶，
  不要用 `scroll_to_reveal_item`（依赖已测量项，打开瞬间会丢）。
- **目录滚动条用全局那套**：`gpui_base::Scrollbar`（默认悬停淡入、不常显），不要另做常显；
  目录层 `occlude()` 才能挡住滚轮穿透。
- **`outline_list` 换文档要 reset**：`document.rs` 里重建 `OutlineList`，否则旧条目数残留。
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
- **构建缓存会悄悄长到几十 GB**：Windows dev 构建每个测试 / 示例产物带 400–500 MB PDB，
  cargo 不清理旧 hash 目录。`bash scripts/clean-cache` 只删 PDB 与本地 crate 产物，
  依赖缓存保留；sccache 上限已在用户环境变量设 8 GiB（`SCCACHE_CACHE_SIZE`）。
