# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-025 侧栏文件图标 / 悬停三角 / 展开引导线**；看板 Q-001~Q-025 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-025 ✅ 所有者验收通过（2026-12-05；亮 / 暗色均确认）**：侧栏 `.md` 显示 Material Icon Theme
  的蓝色 M↓；目录行悬停时文件夹图标换成三角（收起右 / 展开下）；展开后父图标中心垂下 1px 引导线贯穿子项。
- **Q-018 ✅ 所有者验收通过**：文档库宫格；设计 / 探针 / 偏差见 `docs/design/plans/phase-2-gallery.md`。
- **Q-023 ✅ 真机三项全部通过**：stall 超时进失败列表、滑块拖动中不写盘 / 松手写一次、关窗重开缓存命中。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-025）

- **文件图标按后缀识别**：`file_icons.rs` 的 `file_icon(path)` 返回 `RowIcon { path, tint }`；
  `.md` / `.markdown` → 内嵌的 `icons/markdown.svg` + 官方蓝 `#42a5f5`；其余后缀 → `IconName::FileText`。
  新格式只需在 `match` 加一支（颜色随图标主题给）。
- **图标来源**：Material Icon Theme（VS Code 文件图标主题，MIT）的 `markdown.svg`，原样放在
  `crates/loommd-app/assets/icons/markdown.svg`；来源与许可见同目录 `LICENSE.md`。
- **自家资产接入**：`boot.rs` 的 `AppAssets` 包一层 `AllAssets`：`icons/markdown.svg` 走 `include_bytes!`，
  其余仍由 gpui-kit 全量 lucide 目录回答；`app().with_assets(AppAssets)`。
- **悬停三角**：`App.hovered_dir: Option<PathBuf>` + 目录行的 `.on_hover`；悬停时 icon 换成
  `ChevronRight`（收起）/ `ChevronDown`（展开），移开恢复 `FolderClosed` / `FolderOpen`。
- **展开引导线**：`render_kids` 在子行之后叠一条绝对定位 1px 线（`ink.alpha(0.10)`），
  x = `RAIL_INSET + INDENT*(depth-1) + ROW_ICON/2`（父图标中心），top/bottom 撑满子树；
  放在子行之后画，避免被行高亮底色盖住。`depth == 0`（工作区根没有图标）不画。
- **代码拆分**：`RowIcon` / `file_icon` 独立到 `file_icons.rs`（sidebar.rs 回到 600 行内）。
- **文档**：roadmap 加 Q-025 并结单；CHANGELOG 加用户视角一节；本卡重写。

## 验收证据（分级，不混用）

- **passed（真机截图，2026-12-05）**：临时工作区 `tmp/probe`（docs/guide/a.md、docs/b.md、notes.md）
  下逐项确认——`.md` 为蓝色 M↓；折叠目录悬停为右三角、展开目录悬停为下三角；展开后两条竖线
  （docs 与 guide 各一条）分别贯穿自己的子项；鼠标移开后目录恢复文件夹图标；行高亮 / 展开动画正常。
  截图 `tmp/final-tree.png`、`tmp/final-zoom.png`（tmp 不入库）。
- **passed（所有者目测，2026-12-05）**：暗色主题下侧栏 md 图标、悬停三角、展开引导线均正常，
  宫格页同时确认无回归。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked` 全过
  （132 个测试，本轮无新增单测——改动是纯渲染映射）、check-size（拆出 `file_icons.rs` 后全绿）、
  check-secrets（Git Bash 绝对路径）。
- **not run**：超长文件名与 800px 侧栏宽度下的线位置（几何公式统一，未单独截图）。

## 上一轮（Q-023 真机 + Q-024 探针 + Q-018 宫格）

- **Q-023**：stall 段 60s 首字节超时进失败列表、滑块一次手势一次写盘、关窗重开缓存命中（mtime 未变）。
- **Q-024**：20 卡 × 4 列探针；不缓存 P95 17/31.8/44.1ms，行级 `AnyView::cached` 5.1/5.9/8.5ms；
  结论：缓存是必要条件。
- **Q-018**：宫格卡（真实缩略 + 文件夹卡纸张 / 玻璃）、卡片级独立实体与弹簧悬停、
  `AnyView::cached` 行缓存；文档卡文件名去 `.md` 作首行标题。

## 下一步（按优先级，注明阻塞项）

1. 可选（均有触发条件，不主动做）：`+` 新建文档 / 拖文档进文件夹 / 拖动排序、40+ 卡滚动压测、
   列表视图、缓存淘汰、流式进度、DPAPI、导出确认。
2. 图标映射的后续格式（图片 / PDF / 其它文档）等产品决定支持哪些后缀后再加，不预先铺。
3. Q-001~Q-025 已全绿，剩余只有 backlog（owner 决定方向）。

## 坑与注意

- **GPUI 的 SVG 是单色描画**：`svg()` 用 `style.text.color` 作为整体颜色，SVG 内部的
  `fill="#42a5f5"` 不会保留——带颜色的文件图标必须把颜色放进 `RowIcon.tint`（或 `text_color`）。
- **`RowIcon.path` 可以是任意 AssetSource 路径**（不一定来自 `IconName`）；`title_bar::icon` 只收
  `IconName`，自定义图标直接构造 `Icon::default().path(...)`。
- **自定义资产要包 `AssetSource`**：`AllAssets.load` 找不到时返回 `Err` 而不是 `Ok(None)`，
  wrapper 必须先判断自家路径再回落到 `AllAssets`。
- **`AnyView::cached` 是宫格滚动达标的必要条件**：不缓存时 4 张可见卡每帧全量重排（8KB 42ms）；
  窗口宽度 / 语言 / 目录变化要重建行实体让缓存失效。
- **卡片实体拿不到窗口**：要 window 的动作交给 App，render 里用 `window.defer`。
- **顶栏 Drag 区会吃掉子元素点击**：可点面包屑必须放在 Drag 区之外。
- **`gpui_kit::div()` 不是 flex 容器**：要 `v_flex()` / `h_flex()` 才能让 `flex_1` 生效。
- 截 8KB 前缀按字节时必须回退到 UTF-8 字符边界（中文 3 字节会被切开）。
