# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 M4c-1（显示 Markdown 标记开关：配置/设置/核心 `edit::markup`/编辑页模型↔展示映射）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 进行中**：W0~W3、M0~M3、M4a（`43c8bdf`）、M4b（`9f27eb8`）已交付。
- **M4c-1 ✅ 已完成（2026-12-21，本次会话，全门禁通过；待 commit）**：
  - 配置：`aimio-config::Config` 增 `show_markup: bool`（默认 false；v7 缺字段靠 `#[serde(default)]` 补齐，不升 `FORMAT_VERSION`）；测试 `reading::tests::show_markup_defaults_off_and_round_trips`。
  - 设置/文案：设置 › 外观 › 文档在阅读偏好下方加「显示 Markdown 标记」开关（`app/settings/mod.rs::render_appearance`，`ui.switch(...).aria_label(...)` 写回 `config.show_markup` 并 `save_config`）；`locales/{zh-CN,en-US}/settings.ftl` 增 `settings-show-markup`/`-desc`；测试 `settings::reading::tests::show_markup_switch_updates_config_and_persists`。
  - 核心 `edit/markup.rs`：`DisplayBlock.markup: Vec<MarkupPiece>`（`collect_display` 末尾由块类型+行内 `runs` 合成：标题 `#`×level+空格、粗体 `**`/斜体 `*`/删除线 `~~`/高亮 `==`/行内代码反引号、链接 `[`+`](url)` 或 `][identifier]`；相邻 run 状态 diff 生成最少开闭；对象 run/独占图/代码卡/源码框/分隔线不叠加）；`MarkVisibility::Shown` 时 `inline_block_layout` 经 `markup::decorate` 把标记以 `DocumentColors.caption` 插入 `BlockLayout.display_text`；标记 span `model` 为空区间、`range` 指向展示标记；模型文本 `DisplayBlock.text`/模型偏移不变；隐藏态 `display_text == block.text`。`BlockLayout` 增 `display_text`/`markup_shown`；`StyleSpan` 增 `model: Range<usize>`。
  - 映射：`edit/markup.rs::{display_offset,display_range,model_offset}(block, shown, ...)`（Hidden 恒等，Shown 插入/跳过标记）；`edit/geometry.rs`：`caret_geom_in_block` 签名改 `(col_x, origin_y, layout, block, offset, measure)`，`caret_geom_state`/`hit_pos` 同步，新增 `line_model_range`/`line_width_for_offset`（返回 `line.x + width`，相对文本左缘右缘 x）/`hit_line_in_block`/`font_at_model`；`edit/scene.rs` 选区与查找高亮先 `markup::display_range(block, float.markup_shown, …)` 再 `measure_range(..., &float.display_text)`；`CachedLayout` 增 `mark_visibility` 并纳入 `fresh` 检查（开关切换自动重排）。
  - app 接线：`RichEditorState.show_markup` 每帧 `= app.config.show_markup`（`richtext/mod.rs::render`），`media::ensure_layout` 与 scene `EditEnv` 填 `mark_visibility`；`richtext/geometry.rs` 薄适配新增 `line_model_range`/`line_width_for_offset`/`hit_line_in_block`/`font_at_model`，`caret_geom_in_block` 改收 `block`；`navigate.rs` 上下行命中/行首尾、`overlay.rs` 光标字体、`toolbar.rs` 选区浮条行宽、`chrome.rs`/`chrome_ui.rs` 对象胶囊（`span.model.start`、`display_text`）改走新接口；阅读/翻译/缩略图仍 `DisplayOptions::default()`（固定 `Hidden`）。
  - 测试：核心 `tests/m4c_show_markup.rs` 3 条（隐藏默认/展示标记与模型文本不变、偏移映射/命中/行首尾/选区与查找高亮、开关切换缓存重排与恢复）；app `richtext/tests_m4c.rs` 2 条（设置驱动布局切换与关闭恢复、Shown 下 End/输入/退格按模型偏移）。
  - 证据：`cargo test --workspace --locked --offline` 全绿（app 库 434，`richtext::` 63 条 + `structure_guard` 4；三组双路径截图门禁/shadow/perf 通过；核心 `m4c_show_markup` 3 + `m4b_edit_layout` 4 + 既有全过）；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`scripts/check-size`（仅既有 briefs/tmp 提醒）、`scripts/check-secrets` 全绿。
  - 文档已同步：`01 §11` M4c 方案 + M4c-1 记录、`02 矩阵`、`03 清单`、roadmap、`crates/aimio-markdown/README.md`、CHANGELOG、`architecture/02-app-modules.md`、`crates/aimio-app/AGENTS.md`、CONTEXT。

## 上一轮完成了什么（3~5 条）

1. 在配置/设置/i18n 增「显示 Markdown 标记」开关（默认关，缺字段兼容，写回配置）。
2. 核心 `edit/markup.rs` 实现规范标记合成 + 展示文本装饰 + 模型↔展示偏移映射；`StyleSpan.model`/`BlockLayout.display_text`/`markup_shown`/`CachedLayout.mark_visibility` 落地。
3. `edit::geometry`/`edit::scene`/`edit::items` 全面按展示文本排布、按模型偏移交互，选区/查找高亮仍在文本之下。
4. app 编辑页接线 + 覆盖层薄改（导航、光标/IME、工具栏、对象胶囊），阅读/翻译/缩略图固定隐藏。
5. 核心 3 条 + app 3 条 + config 1 条新增测试与全门禁。

## 下一步（按优先级，注明阻塞项）

1. **M4c-2（下一批，旧预览清理/W5 + 阶段报告）**：删旧预览回退路径（`preview::md_view::render_document`、`base_reading.enabled`、旧 `md_base` 残片/旧对齐测试、预览回退开关）；结构守卫固化（app 不持几何/状态机、禁止第二套排版、排版层不直读 AST）；同步架构/AGENTS/roadmap；写 M4c 阶段报告；所有者验收。见 `01 §11` M4 表。
2. 其它后端域按 [03 清单](../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 排期（P1 `aimio-workspace`、P2 `aimio-editor`、P3 扩展现有 translate/config/update、P4 `aimio-gallery`/`aimio-platform`）。
3. 待所有者实机走查：W3 的 A6/A7；M4b/M4c-1 编辑页视觉验收（显示标记开关效果）；backlog：设置页返回入口宽度自适应、远程图/data URL 后台解码、Phase-1 §10 卸载核验、Phase-8 剩余。
4. 安装版：待所有者验收后按红线主动构建（`cargo build --release -p aimio --locked` → ISCC → `dist\aimio-md-{版本}-setup.exe`，不升版本号）。

## 已确认口径（红线，不重议）

- 解析/渲染/排版/场景/查询唯一基座；阅读/翻译/编辑/缩略图只是覆盖层；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene`/`query`/`render`/`typeset` 不直接读 `parse` AST（只经 `document`/`RichDoc`）；禁止 app 按语法分支与平行 layout/查询入口；L3 不读 `RawHtml`/`OBJECT_CHAR`/`InlineObject`/`BlockKind`/`HtmlBlock.raw`/`.runs`（只经 L1 `FlatInline`/`LayoutGroup`）。
- **ADR-0016 硬原则**：app 零纯逻辑；除 UI 适配/覆盖层/瞬态界面状态/平台界面适配外，所有 UI 无关能力归后端分组并暴露唯一入口。
- 编辑激活 = 整页所有块同时处于编辑态；`RichDoc` 真源（ADR-0013）；显示符号是全局设置参数（默认隐藏）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- L2 单一真源在 `aimio-markdown::render`；L3 在 `typeset`；编辑显示态排版/几何/场景/标记在 `aimio-markdown::edit`（顶层模块）；L4 阅读出口/查询在 `scene`/`query`；app `md_base` 仅端口适配/`PaintBackend`/类型重导出/远程需求派生；旧 `preview` 冻结只重导出/致命修复。
- M4b 口径：`edit` 核心 Scene 只输出 `ops`+`assets`（不输出 hits/a11y，编辑页命中/无障碍由 app 覆盖层负责）；`Scene.asset(AssetId)` 还原 `ImageContent`/`MathBox`/`DiagramLayout`；图片异步解码与视口 near 策略留 app `media::prepare_images` 写 `EditLayout.images`；编辑态代码卡 pill/复制按钮常显、复制反馈按 `(BlockId, until_ms)`；`EditLayout::ensure` 接 `env, source_bytes, viewport, caret_block, copied_code, now_ms, table_hscroll`。
- M4c-1 口径：显示标记是**编辑页专属**（阅读/翻译/缩略图固定 `MarkVisibility::Hidden`）；`DisplayBlock.markup` 总是计算（由块类型/runs 合成规范标记），布局在 `Shown` 时插入 `BlockLayout.display_text`、`Hidden` 时 `display_text == block.text`；映射函数必须传 `layout.markup_shown`（Hidden 恒等，否则位移错乱）；标记 span `StyleSpan.model` 为空区间、`model` 字段保留对应模型字节范围；缓存键 `CachedLayout.mark_visibility`；`line_width_for_offset` 返回 `line.x + 行展示宽`。
- M4c-1 已知边界：首期仅标题前缀 + 行内样式/链接标记（`**`/`*`/`~~`/`==`/反引号/`[text](url)`/`[text][id]`）；列表/任务/引用竖线/callout/代码卡/表格网格/脚注上标/源码框沿用既有图形显示态、不叠源码符号；不还原原文等价写法（`__`/`*` 等统一规范输出）；链接 title 不显示；对象胶囊不加额外标记。

## 关键证据 / 注意

- 命令（PowerShell）：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。核心 M4c：`cargo test -p aimio-markdown --test m4c_show_markup --locked --offline`；编辑页：`cargo test -p aimio-app --lib richtext:: --locked --offline`（63 条）。
- 2026-12-21 M4c-1 注意：`edit/markup.rs` 的 `build` 仅对 Paragraph/Heading/TableCell/CalloutHead/FootnoteHead/Frontmatter/Raw 合成（代码卡/源码框/分隔线/独占图不叠标记）；`decorate` 把原 spans 按插入点切分并平移到展示坐标、标记 span `model` 为空；`display_offset` 用 `at <= offset`（起点/光标），`display_range` 终点用 `at < end`（不包含行尾闭合标记）。
- 2026-12-21 注意：`richtext/chrome.rs::object_rect_state` 用 `span.model.start` 对比模型 `DocPos`；`chrome_ui.rs` 行内对象按钮 `DocPos.offset` 也取 `span.model.start`，不要用 `span.range.start`（展示坐标）。
- 2026-12-21 注意：`app/richtext/geometry.rs` 的 `caret_geom_in_block` 仍收 cpui `Font` 度量闭包并内部转 core；`line_width_for_offset`/`hit_line_in_block` 收 core `Font` 度量闭包（`navigate`/`toolbar` 的 `let measure = |font: CoreFont…|` 直接传）。`edit::geometry::line_width_for_offset` 已含 `line.x`，`toolbar::selection_line_end_x` 只加 `state.col_x + layout.text_x`。
- 2026-12-21 注意：`settings/reading.rs` 测试用 `harness.click(Role::Switch, label.as_str())`（开关 `ui.switch(&mut show, "").aria_label(t!("settings-show-markup"))` 才有可访问名）；`Config.show_markup` 加入后必须重新同步 `.agents/CONTEXT.md`/CHANGELOG。
- 2026-12-21 注意：`edit/items.rs` 596 行接近 600 上限；新增编辑项优先拆文件。PowerShell 5 无 `Set-Content -NoNewline`，批量替换会损坏中文，文本修改用 edit 工具。
- 收尾后自测合格可主动 commit（不推送）；M4c-1 全门禁已通过，可 commit；安装版构建须所有者验收合格后主动执行。
