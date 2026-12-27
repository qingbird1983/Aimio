# Phase-12 M4d 阶段报告：编辑显示层统一基座（删除编辑专用排版层）

- 状态：已完成、所有者验收通过（2026-12-21）
- 关联：[ADR-0017](../../adr/ADR-0017-editor-display-uses-base.md) · [01 分层设计 §11](01-md-backend-layering.md) · [roadmap](../../roadmap/00-roadmap.md)

## 1. 范围与结果

| 项 | 结果 |
|---|---|
| 编辑页显示层与预览一比一 | **passed**（离屏截图对照：`翻译演示.md` 编辑页与预览页布局/字体/代码卡/表格/callout/列表一致；`排版语法演示.md` 顶部/引用/列表/代码卡一致；图片/网络图片/徽标按预览渲染，不再显示源码框；公式/Mermaid 保留源码+渲染同显） |
| 删除编辑器自造渲染排版 | **passed**：核心 `crates/aimio-markdown/src/edit/` 整个目录（18 文件 5,273 行）删除；app `richtext/` 删除 17 个模块文件与全部属性块交互/测试模块；`preview/md_image/cache.rs`（旧异步解码缓存）删除；`paint_layer` 删除编辑页 `custom_area` 位图分支 |
| 基座成为唯一排版/绘制 | **passed**：编辑页 `render` 走 `md_base::LayoutCache`（`DisplayOptions{editing:true}`）→ `scene` → `paint_ops` + `paint_media`；媒体元素与阅读同源 `PaintBackend`；新增 `md_base::paint_media` 仅暴露媒体元素叠加 |
| 公式/图表源码+渲染同显保留 | **passed**：`typeset/source_box.rs::layout_editing_block` 仅保留 MathBlock 与 Mermaid（其余块族返回 `None` 走阅读路径）；`tests/m4_edit_display.rs` 保留 Math/Mermaid 源码框+预览断言，并把图片/HTML/frontmatter 改为与阅读一致的断言 |
| 基础文本类编辑 | **passed**：段落/标题/列表项/引用正文（非 callout）可编辑；输入/IME/退格/删除/回车/Tab/撤销重做/复制剪切粘贴/格式快捷键/块转换快捷键/双击选词/三击选块/拖选/滚动跟随保留；公式/Mermaid 源码框仍可编辑 |
| 属性块只读 | **passed**：`query::caret::editable_pos`/`editable_selection` 拒绝代码块/表格/callout/图片/HTML/frontmatter/脚注；点击只读块不落光标；测试覆盖代码块点击不可编辑、跨只读选区拒绝 |
| 门禁 | **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo test --workspace --locked --offline`；`scripts/check-size`（仅既有 briefs/tmp 提醒）；`scripts/check-secrets`（248 文件） |
| 所有者实机验收 | **passed**（2026-12-21 验收通过：亮/暗主题编辑页与预览对照、基础编辑手感、只读属性块） |
| 安装版构建 | **passed**：`cargo build --release -p aimio --locked`（3m06s）→ `ISCC.exe installer\aimio-md.iss` → `dist/aimio-md-0.1.0-setup.exe`（7,005,060 B，版本 0.1.0 未升；未推送） |

## 2. 删除 / 保留清单

**核心 `aimio-markdown`**

- 删除 `src/edit/` 整个目录：`boxes`/`cache`/`code`/`display`/`display_walk`/`estimate`/`geometry`/`image`/`inline`/`inline_query`/`items`/`layout`/`markup`/`mod`/`scene`/`scene_items`/`stamp`/`table`。
- 删除测试 `tests/m4b_edit_layout.rs`、`tests/m4c_show_markup.rs`；`tests/dependency_guard.rs` 删除 `edit` 层守卫（共 6 条）。
- 新增 `query/caret.rs`：`resolve_block`/`editable_pos`/`editable_selection`/`initial_pos`/`hit_editable_pos`/`move_horizontal`/`move_vertical`/`move_line_edge`/`normalize_caret`/`caret_box`（纯查询，输入 `RichDoc` + `LaidDoc` + `TextEngine`）。
- `typeset/source_box.rs`：仅保留 `append_source_card`/`layout_math_source`/`layout_mermaid_code`/`layout_editing_block`（Math/Mermaid）；删除 `layout_html_source`/`layout_image_source`/`layout_frontmatter_source`/`layout_frontmatter_summary_edit`/`append_image_preview`/`fit_text`；`typeset/layout.rs` 删除 HTML 编辑源码框分支。
- `tests/m4_edit_display.rs`：4 条（Math 源码+渲染；Mermaid 代码卡+预览/错误；图片/远程图片/HTML/frontmatter 编辑态与阅读一致；可编辑范围与光标导航/选区范围）。

**app `aimio-app`**

- 删除 `richtext/` 模块：`callout_panel`/`chrome`/`chrome_ui`/`find`/`geometry`/`inline_panels`/`link_panel`/`media`/`menu`/`menu_groups`/`navigate`/`popup`/`preview`/`slash`/`table_scroll`/`toolbar` 及旧测试 `tests_{align,m4c,phase11*,regression,w3,w4,w5}.rs`。
- 保留并重写为最小覆盖层：`mod.rs`（`RichEditorState` 持 `md_base::LayoutCache`/`LaidDoc`，`render` 走基座排版/场景/媒体/覆盖层）、`bridge.rs`、`overlay.rs`（选区 + 光标/IME）、`input.rs`（基础输入/鼠标/键盘/导航/滚动跟随）、`input_source.rs`（公式/Mermaid 源码框输入，改由 `RichDoc` 判型）、`clipboard.rs`、`command.rs`（格式/块转换；链接/查找替换提示暂不支持）、`tests.rs`（6 条基础行为测试）。
- `settings/mod.rs` 移除「显示 Markdown 标记」开关与 `settings/reading.rs` 对应测试；`Config.show_markup` 字段保留兼容（暂不生效）。
- `paint_layer.rs` 删除编辑页 `custom_area` 位图分支；`RichEditorState.image_paints`/`IMAGE_PAINT_TAG_PREFIX` 删除；`paint_layer` 只负责转场画面。
- 删除 `preview/md_image/cache.rs`（`ImageCache`/`CacheLookup`），`App.image_cache` 字段/初始化/`begin_frame` 移除；图片解码仍由 `md_base::LayoutCache` 内置 `LayoutImageCache` + `decode` 承担。
- `ui/menu_system.rs` 删除未再使用的 `is_open_on`/`custom_item`（右键菜单后续重新设计时按需加回）。
- 新增 `md_base::paint_media`（仅媒体元素叠加，与 `CpuiPaint` 共用图片/GIF/SVG 绘制）。
- `tests/structure_guard.rs`：`richtext_consumes_core_edit_layout_and_scene` 重写为 `richtext_uses_base_scene_and_has_no_self_layout`（旧模块/核心 `edit/` 不得回潮、`source_box` 仅 Math/Mermaid、`richtext` 必须经 `md_base::scene`/`paint_ops`/`paint_media`/`query`，禁止自造排版符号与 `EditLayout`/`DisplayBlock`/`EditEnv`）。

## 3. 暂缓 / 移交给后续迭代（roadmap backlog）

1. **属性块编辑重设计**：代码块、表格、callout、图片、HTML、frontmatter、脚注等如何编辑（基于基座 `Scene` 命中 + `query` 几何 + `RichDoc` 事务），第一轮只读。
2. **公式/图表细化**：保留现有源码+渲染同显，后续评估更贴近预览的公式/图表交互与行内公式/图片浮层。
3. **显示 Markdown 标记开关**：`edit/markup.rs` 删除后暂不生效；后续在 `typeset` inline 层以 `ModelMap::Synthetic` 实现并恢复设置入口。
4. **编辑器高级面板/交互**：查找替换、链接面板、右键菜单、斜杠命令、选区浮动工具栏、表格横滚、代码/表格悬停按钮与复制反馈、图片 lightbox、frontmatter 展开等按需基于基座恢复。
5. **公式/图表源码编辑**：当前保留顶层 MathBlock/Mermaid 的 `edit_source_block` 路径；嵌套/更多源码框待后期统一。

## 4. 证据说明

- 测试基线（本轮门禁）：app 库 329 passed（含 `richtext::` 6 条）；app `tests/structure_guard.rs` 5 passed；核心 lib 47；`dependency_guard` 6；`m4_edit_display` 4；`m3_image_pipeline` 6；其余全过。
- 离屏截图（本地自检，已生成于 `tmp/shots/m4d/`，`tmp/` 不入库）：`preview-translate.png` 与 `edit-translate.png`、`preview-syntax-wait.png` 与 `edit-syntax-wait.png` 目测布局一致；`edit-syntax-math.png` 显示 Mermaid 保留源码卡+渲染；公式/图表源码框保留。
- 未做/跳过：编辑页与预览页逐像素金图（编辑页覆盖层光标/悬停态不同，非显示层差异）；旧 `edit/` 删除后的属性块编辑体验（已登记移交）。
