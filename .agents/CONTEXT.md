# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-029 阅读区底部留白与渐隐**；看板 Q-001~Q-029 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-029 ✅ 所有者验收通过（2026-12-05）**：原文预览 / 译文滚到文末时底部留白约 24px；
  滚动中内容在视口底部 16px 内淡出，不再硬裁切。
- **Q-028 ✅ 所有者验收通过**：工作区根行整行展开 / 收起；点目录宫格跳到该目录；
  宫格卡 / 面包屑导航时侧栏展开路径并收起路径外目录；点文档右栏打开并切回文档视图。
- **Q-027 品牌图标：资产已交付，待所有者目测**：`crates/loommd-app/assets/brand/`（SVG ×2、PNG ×8、ICO ×7 帧）；
  接线（窗口图标 / 打包资源 / README 引用）在 backlog。
- **Q-026 ✅**：文档页显示完整路径 `probe › docs › guide › a.md`，每级目录可点逐级回退；文档页宫格图标已删除。
- **Q-025 ✅ 所有者验收通过（亮 / 暗色均确认）**：侧栏 `.md` 显示蓝色 M↓；目录悬停变三角；展开引导线。
- **Q-018 ✅ 所有者验收通过**：文档库宫格；设计 / 探针 / 偏差见 `docs/design/plans/phase-2-gallery.md`。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-029）

- **底部留白**：`panes.rs` 的 `render_right_pane` 给原文预览与译文两处 `TextView` 加 `.pb(px(24.))`。
  它缩短的是**滚动视口**，内容滚到最大偏移时末尾停在窗口底上方 24px。
- **底部渐隐**：右栏外层包一个 `div().relative().size_full()`，在 `bottom` 叠 16px 高的
  `linear_gradient(180°, background 0% → background 100%)` 遮罩；滚动中内容在底边柔和淡出，
  颜色取主题 `background`，亮 / 暗色自动跟随。
- **覆盖范围**：单栏预览、分栏右栏、译文视图共用 `render_right_pane`，三种入口一次生效；
  左侧源码编辑器不套阅读区遮罩。
- **文档**：roadmap Q-029 结单；CHANGELOG 一节；本卡重写。

## 验收证据（分级，不混用）

- **passed（真机截图，2026-12-05）**：临时配置打开 `docs/design/roadmap/00-roadmap.md`（长表格），
  鼠标在右栏滚动：中途截图确认底部文字柔和淡出（16px 遮罩）；继续滚到文末截图确认最后一行
  下方约 24px 空白、不贴窗底。滚动条 / 表格 / 正文宽度无异常。
- **passed（所有者目测，2026-12-05）**：文末留白、底部 16px 渐隐、滚动中不硬裁切均确认通过。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked` 全过
  （135 个测试，本轮无新增单测——纯视觉参数）、check-size（`panes.rs` 未超限）、check-secrets。
- **not run**：暗色主题下的渐隐观感（颜色走主题 `background`，机制同一套，未单独截图）；
  全宽档 820+ 阅读区的遮罩（同一函数，宽度铺满面板）。

## 上一轮（Q-028 联动 / Q-027 品牌图标 / Q-026 面包屑）

- **Q-028**：工作区根行整行点击；目录行展开/折叠同时宫格跳转；`sync_sidebar_to_gallery` 让侧栏
  展开宫格路径并收起路径外目录；`switch_to` 统一切回文档视图。
- **Q-027**：品牌图标 `L` 托 `M` 连字，深墨底 `#12151B` + 蓝色 `#42A5F5`，SVG / PNG / ICO；
  再生成脚本 `scripts/export-icons.mjs`。
- **Q-026**：`document_trail.rs` 路径链；文档页面包屑移出拖拽区并逐级可点；`open_gallery_to` 保留完整链。

## 下一步（按优先级，注明阻塞项）

1. **等所有者目测 Q-027 品牌图标**；认可后再决定窗口图标 / 打包资源 / README 引用接线
   （窗口图标需先核实 gpui-kit 0.12 的窗口图标 API）。
2. 可选（均有触发条件，不主动做）：`+` 新建文档 / 拖文档进文件夹 / 拖动排序、40+ 卡滚动压测、
   列表视图、缓存淘汰、流式进度、DPAPI、导出确认。
3. 图标映射的后续格式（图片 / PDF / 其它文档）等产品决定支持哪些后缀后再加，不预先铺。

## 坑与注意

- **`TextView` 的 `.pb()` 是视口内边距**：它不随内容滚动，只缩短滚动视口；要"文末留白"正合适，
  但不能再指望它给内容内部加间距。
- **底部渐隐要盖在滚动内容上**：`TextView` 在外层 `relative` 容器里，遮罩 `absolute bottom 0`
  后绘制；高度按所有者口径取 16px（48px 太宽）。
- **GPUI 渐变背景**：`div().bg(linear_gradient(180., stop(.., 0.), stop(.., 1.)))`，180° 是自上而下；
  颜色用主题 token（`cx.theme().background`）才能跟随亮 / 暗。
- **侧栏目录点击的顺序**：先记录 `was_open` → `open_gallery_for_dir`（内部 sync 会展开整条路径）
  → 原来已展开才 `toggle_directory` 收起；反过来会被 sync 重新展开，点击无法折叠。
- **打开文档统一在 `switch_to` 设 `main_view = Document`**；`open_document` 的同文档早退分支也要切回。
- **顶栏 `WindowControlArea::Drag` 会吃掉子元素点击**：可点面包屑必须放在 Drag 区之外。
- **GPUI 的 SVG 是单色描画**：带颜色的文件图标必须把颜色放进 `RowIcon.tint`（或 `text_color`）。
- **自定义资产要包 `AssetSource`**：`AllAssets.load` 找不到时返回 `Err` 而不是 `Ok(None)`。
- **`AnyView::cached` 是宫格滚动达标的必要条件**：不缓存时 4 张可见卡每帧全量重排（8KB 42ms）。
- **`gpui_kit::div()` 不是 flex 容器**：要 `v_flex()` / `h_flex()` 才能让 `flex_1` 生效。
- 截 8KB 前缀按字节时必须回退到 UTF-8 字符边界（中文 3 字节会被切开）。
