# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-028 侧栏树 ↔ 宫格 ↔ 面包屑联动**；看板 Q-001~Q-028 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-028 ✅ 所有者验收通过（2026-12-05）**：工作区根行整行可展开 / 收起；点目录宫格跳到该目录；
  宫格卡 / 面包屑导航时侧栏展开路径并收起路径外目录；点文档右栏打开并切回文档视图。
- **Q-027 品牌图标：资产已交付，待所有者目测**：`crates/loommd-app/assets/brand/`（SVG ×2、PNG ×8、ICO ×7 帧）；
  接线（窗口图标 / 打包资源 / README 引用）在 backlog。
- **Q-026 ✅ 真机截图验证通过**：文档页显示完整路径 `probe › docs › guide › a.md`，每级目录可点逐级回退；
  文档页右侧「文档库」图标已删除。
- **Q-025 ✅ 所有者验收通过（亮 / 暗色均确认）**：侧栏 `.md` 显示 Material Icon Theme 的蓝色 M↓；
  目录悬停变三角；展开后父图标中心垂下 1px 引导线贯穿子项。
- **Q-018 ✅ 所有者验收通过**：文档库宫格；设计 / 探针 / 偏差见 `docs/design/plans/phase-2-gallery.md`。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-028）

- **工作区根行整行可点**：`render_workspace` 的点击从「名称区进宫格 + 箭头区折叠」改为整行统一处理；
  `was_open` 在导航前记录，`open_gallery_to(root, root)` 后若原来已展开再 `toggle_directory` 收起。
- **侧栏目录行**：点击时 `open_gallery_for_dir(dir)` 进该目录宫格（`workspace_root_for` 找最长前缀工作区根），
  原来已展开的目录再 toggle 收起——展开 / 收起与宫格跳转同一次点击。
- **宫格 → 侧栏同步**：`gallery.rs` 的 `sync_sidebar_to_gallery`（`open_gallery_dir` / `open_gallery_up_to` /
  `open_gallery_to` 三个入口都调用）把 `expanded` 重置为宫格 `stack` 全链：路径展开、路径外目录进
  `collapsing` 播 200ms 收起动画。
- **高亮**：宫格当前目录在侧栏高亮（`stack.last()`）；宫格在根时高亮工作区根行（`stack.len()==1`）。
- **打开文档**：`switch_to` 统一设 `main_view = Document`；`open_document` 遇到同一篇且当前在宫格时也切回文档视图。
- **拆分**：`open_gallery_for_dir` / `sync_sidebar_to_gallery` 放在 `gallery.rs`（sidebar.rs 保持 600 行内）；
  `workspace_root_for` 在 `workspace.rs`，`document_trail` 复用它。
- **文档**：roadmap Q-028 结单；CHANGELOG 一节；本卡重写。

## 验收证据（分级，不混用）

- **passed（真机截图，2026-12-05）**：临时工作区 `tmp/probe`（docs/guide/a.md、docs/b.md、notes.md），8 步：
  启动文档页路径展开 → 点根行整行：收起 + 宫格根 → 再点：展开 + 宫格根 → 点 docs：展开 + 宫格 docs
  → 宫格点 guide 卡：宫格 guide、侧栏展开到 guide → 点面包屑 docs：宫格 docs、侧栏 guide 收起
  → 点侧栏 docs（已展开）：折叠 + 宫格 docs → 点 notes.md：文档页打开并高亮。逐张截图核对。
- **passed（所有者目测，2026-12-05）**：整行点击、目录跳宫格、面包屑回退收侧栏、点文档切回均确认通过。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked` 全过
  （135 个测试，本轮无新增单测——改动是交互接线；`workspace_root_for` 由既有 document_trail 单测覆盖）、
  check-size（sidebar.rs 回到 600 内）、check-secrets（Git Bash 绝对路径）。
- **not run**：暗色主题下的联动视觉（上一轮同机制图标已确认，未重新截图）；窄窗口侧栏自动隐藏时的点击联动。

## 上一轮（Q-027 品牌图标 / Q-026 文档面包屑）

- **Q-027**：品牌图标 `L` 托 `M` 连字，深墨底 `#12151B` + 蓝色 `#42A5F5`，SVG / PNG / ICO；
  再生成脚本 `scripts/export-icons.mjs`。
- **Q-026**：`document_trail.rs` 路径链（最长前缀工作区、工作区外回落父目录）；文档页面包屑移出
  `WindowControlArea::Drag` 并逐级可点；`open_gallery_to(root, dir)` 保留完整面包屑链；删宫格图标与文案。

## 下一步（按优先级，注明阻塞项）

1. **等所有者目测 Q-027 品牌图标**；认可后再决定窗口图标 / 打包资源 / README 引用接线
   （窗口图标需先核实 gpui-kit 0.12 的窗口图标 API）。
2. 可选（均有触发条件，不主动做）：`+` 新建文档 / 拖文档进文件夹 / 拖动排序、40+ 卡滚动压测、
   列表视图、缓存淘汰、流式进度、DPAPI、导出确认。
3. 图标映射的后续格式（图片 / PDF / 其它文档）等产品决定支持哪些后缀后再加，不预先铺。

## 坑与注意

- **侧栏目录点击的顺序**：先记录 `was_open` → `open_gallery_for_dir`（内部 sync 会展开整条路径）
  → 原来已展开才 `toggle_directory` 收起；反过来会被 sync 重新展开，点击无法折叠。
- **`sync_sidebar_to_gallery` 会收回路径外目录**：它把 `expanded` 整体替换为宫格 `stack`，旧目录进
  `collapsing` 播动画；任何新的宫格导航入口都必须调用它，否则侧栏与宫格会脱节。
- **打开文档统一在 `switch_to` 设 `main_view = Document`**；`open_document` 的同文档早退分支也要切回，
  否则从宫格点当前文档不会离开宫格。
- **顶栏 `WindowControlArea::Drag` 会吃掉子元素点击**：可点面包屑必须放在 Drag 区之外。
- **GPUI 的 SVG 是单色描画**：`svg()` 用 `style.text.color` 作为整体颜色，SVG 内部的 `fill` 不保留——
  带颜色的文件图标必须把颜色放进 `RowIcon.tint`（或 `text_color`）。品牌图标同理，界面里用 `Icon`
  画 `loommd-icon.svg` 会把蓝白一起单色化。
- **`RowIcon.path` 可以是任意 AssetSource 路径**；自定义图标直接构造 `Icon::default().path(...)`。
- **自定义资产要包 `AssetSource`**：`AllAssets.load` 找不到时返回 `Err` 而不是 `Ok(None)`。
- **`AnyView::cached` 是宫格滚动达标的必要条件**：不缓存时 4 张可见卡每帧全量重排（8KB 42ms）。
- **`gpui_kit::div()` 不是 flex 容器**：要 `v_flex()` / `h_flex()` 才能让 `flex_1` 生效。
- 截 8KB 前缀按字节时必须回退到 UTF-8 字符边界（中文 3 字节会被切开）。
