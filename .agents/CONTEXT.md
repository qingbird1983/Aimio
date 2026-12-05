# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-026 文档页面包屑完整路径 + 分级回退**；看板 Q-001~Q-026 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-026 ✅ 真机截图验证通过（2026-12-05）**：文档页显示 `probe › docs › guide › a.md`；
  每级目录可点，点 docs 进入该目录宫格且宫格面包屑保留 `probe › docs` 可继续回退；
  文档页右侧的「文档库」图标已删除。
- **Q-025 ✅ 所有者验收通过（亮 / 暗色均确认）**：侧栏 `.md` 显示 Material Icon Theme 的蓝色 M↓；
  目录悬停变三角；展开后父图标中心垂下 1px 引导线贯穿子项。
- **Q-018 ✅ 所有者验收通过**：文档库宫格；设计 / 探针 / 偏差见 `docs/design/plans/phase-2-gallery.md`。
- **Q-023 ✅ 真机三项全部通过**：stall 超时进失败列表、滑块拖动中不写盘 / 松手写一次、关窗重开缓存命中。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-026）

- **面包屑链**：新模块 `document_trail.rs`，`document_trail(document, workspaces)` 返回
  `[(显示名, 可点击目录)]`：工作区根 → 各级目录 → 文件名（`None`）。取**最长前缀**工作区作根；
  文档不在任何工作区时退回「父目录名 + 文件名」，父目录仍可点。
- **文档页顶栏**：面包屑改为完整路径，目录级 `cursor_pointer` + 悬停变亮，点击 `open_gallery_to`。
  面包屑因此移出 `WindowControlArea::Drag` 容器（父级 hitbox 会吃掉子元素点击），拖拽交给右侧空白区；
  提示文字留在拖拽区内。
- **分级回退**：`gallery.rs` 新增 `open_gallery_to(root, dir)`，按 root → dir 逐级建 `stack`，
  所以从文档页进子目录宫格后，宫格面包屑仍从**工作区根**起算，可继续回退。
- **删除**：文档页宫格图标（`LayoutGrid` 按钮）与 `gallery_root_for_document`；i18n `TooltipGallery` 文案。
- **测试**：`document_trail` 3 个单测（逐级链 / 最长工作区根 / 工作区外回落）。
- **文档**：roadmap Q-026 结单；CHANGELOG 用户视角一节；本卡重写。

## 验收证据（分级，不混用）

- **passed（真机截图，2026-12-05）**：临时配置（工作区 `tmp/probe` + `recent` 指向 `docs/guide/a.md`）
  下启动：文档页顶栏为 `probe › docs › guide › a.md`，无「文档库」图标；点 docs 进入宫格，
  宫格顶栏为 `probe › docs`，内容是该目录的文件夹卡。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked` 全过
  （135 个测试，新增 3 个）、check-size（`document_trail.rs` 独立，其余文件均在限内）、
  check-secrets（Git Bash 绝对路径）。
- **not run**：文档不在任何工作区时的回落路径（单测覆盖，未真机截图）；超长路径面包屑在窄窗口下的截断。

## 上一轮（Q-025 图标与树引导线 / Q-024 探针 / Q-023 真机 / Q-018 宫格）

- **Q-025**：`file_icon(path)` 按后缀返回图标与颜色；`.md` 用 Material Icon Theme 的 `markdown.svg`
  （MIT，来源记在 `assets/icons/LICENSE.md`），颜色取官方蓝 `#42a5f5`；目录悬停三角 + 展开引导线。
- **Q-024**：20 卡 × 4 列探针；不缓存 P95 17/31.8/44.1ms，行级 `AnyView::cached` 5.1/5.9/8.5ms。
- **Q-023**：stall 60s 超时进失败列表、滑块一次手势一次写盘、关窗重开缓存命中（mtime 未变）。
- **Q-018**：宫格卡（真实缩略 + 文件夹卡纸张 / 玻璃）、卡片级独立实体与弹簧悬停。

## 下一步（按优先级，注明阻塞项）

1. 可选（均有触发条件，不主动做）：`+` 新建文档 / 拖文档进文件夹 / 拖动排序、40+ 卡滚动压测、
   列表视图、缓存淘汰、流式进度、DPAPI、导出确认。
2. 图标映射的后续格式（图片 / PDF / 其它文档）等产品决定支持哪些后缀后再加，不预先铺。
3. Q-001~Q-026 已全绿，剩余只有 backlog（owner 决定方向）。

## 坑与注意

- **顶栏 `WindowControlArea::Drag` 会吃掉子元素点击**：可点面包屑必须放在 Drag 区之外，
  拖拽交给面包屑右侧的空白区；两个页面（文档 / 宫格）现在结构一致。
- **`open_gallery` 会把 root 重置为传入目录**：从文档页进子目录要用 `open_gallery_to(root, dir)`，
  它按相对路径逐级建 stack，面包屑才不会丢上级。
- **GPUI 的 SVG 是单色描画**：`svg()` 用 `style.text.color` 作为整体颜色，SVG 内部的 `fill` 不保留——
  带颜色的文件图标必须把颜色放进 `RowIcon.tint`（或 `text_color`）。
- **`RowIcon.path` 可以是任意 AssetSource 路径**（不一定来自 `IconName`）；自定义图标直接构造
  `Icon::default().path(...)`。
- **自定义资产要包 `AssetSource`**：`AllAssets.load` 找不到时返回 `Err` 而不是 `Ok(None)`，
  wrapper 必须先判断自家路径再回落到 `AllAssets`。
- **`AnyView::cached` 是宫格滚动达标的必要条件**：不缓存时 4 张可见卡每帧全量重排（8KB 42ms）。
- **`gpui_kit::div()` 不是 flex 容器**：要 `v_flex()` / `h_flex()` 才能让 `flex_1` 生效。
- 截 8KB 前缀按字节时必须回退到 UTF-8 字符边界（中文 3 字节会被切开）。
