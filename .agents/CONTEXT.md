# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Phase-12 M4d（编辑显示层统一基座，删除编辑专用排版层/ADR-0017）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 核心 M0~M4 已完成**（2026-12-21）：W0~W3、M0~M3、M4a（`43c8bdf`）、M4b（`9f27eb8`）、M4c-1（`bf4857c`）、M4c-2（`daaef81`）、门面退役登记（`8f90ea6`）、**M4d（本轮，ADR-0017，全门禁通过）**。
- **M4d ✅ 本轮完成（2026-12-21）**：
  - 方向修订：编辑页不得自造渲染排版，显示必须与预览页一比一；图片/网络图/徽标/代码/表格/callout/列表/引用/HTML/frontmatter/脚注全部走基座预览渲染（图片不再隐藏成源码框）；仅公式/Mermaid 保留现有「源码 + 渲染同显」编辑显示态（后期细化）；第一轮只做基础文本类编辑（段落/标题/列表项/引用正文）+ 公式/Mermaid 源码框编辑，属性块只读、后期重设计；编辑器只提供编辑能力。
  - 删除：核心 `crates/aimio-markdown/src/edit/` 整个目录（18 文件 5,273 行）与 `pub mod edit`；删核心测试 `m4b_edit_layout.rs`/`m4c_show_markup.rs` 与 dependency_guard 的 edit 守卫（现 6 条）。app `richtext/` 删 `geometry`/`media`/`preview`/`chrome`/`chrome_ui`/`find`/`menu`/`menu_groups`/`slash`/`toolbar`/`table_scroll`/`callout_panel`/`inline_panels`/`link_panel`/`navigate`/`popup` 及旧测试；删 `preview/md_image/cache.rs`（`ImageCache`/`CacheLookup`）与 `App.image_cache`；`paint_layer` 去编辑位图分支（只留转场）；`settings` 移除显示标记开关（`Config.show_markup` 字段保留、暂不生效）；`ui/menu_system` 删未用 `is_open_on`/`custom_item`。
  - 基座：`typeset/source_box.rs` 仅保留 MathBlock/Mermaid 源码+渲染同显（删 HTML/Image/frontmatter 源码框）；`layout.rs` 删 HTML 编辑源码框分支；新增 `md_base::paint_media`；新增核心 `query/caret.rs`（可编辑判定/选区范围/点击命中/左右上下/Home/End/光标框，只消费 `RichDoc`+`LaidDoc` 不排版）。
  - app 编辑页：`richtext/` 收敛为 `mod`/`bridge`/`overlay`/`input`/`input_source`/`clipboard`/`command`/`tests`；渲染走 `LayoutCache`（`editing=true`）→ `scene` → `paint_ops` + `paint_media`，列宽/页边距/远程图与阅读一致；基础输入/导航/格式命令按 `query::caret::editable_selection` 门控；跨只读块选区拒绝编辑；公式/Mermaid 源码框经 `edit_source_block` 编辑。
  - 测试/守卫：核心 `tests/m4_edit_display.rs` 4 条；app `richtext/tests.rs` 6 条；app `structure_guard` 重写 `richtext_uses_base_scene_and_has_no_self_layout`（共 5 条）；核心 `dependency_guard` 6 条。
  - 证据：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（app lib 329 + `structure_guard` 5；核心 lib 47 + `dependency_guard` 6 + `m4_edit_display` 4 + 其余全过）、`bash scripts/check-size`（既有 briefs/tmp 提醒）、`bash scripts/check-secrets`（246 文件）全绿；离屏截图 `tmp/shots/m4d/` 对照 `翻译演示.md` 编辑页与预览页一致（本地不入库）。
  - 文档：新增 [ADR-0017](../../docs/design/adr/ADR-0017-editor-display-uses-base.md) 与 [M4d 报告](../../docs/design/specs/phase-12/m4d-report.md)；同步 `01 §11`、`02` 矩阵、`00-unified`、合同、m4c-report 历史注、roadmap（Phase-12 M4d + 风险/backlog/决策日志）、`architecture/{overview,02-app-modules}`、根/app `AGENTS.md`、`crates/aimio-markdown/README.md`、CHANGELOG。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机走查与验收（无阻塞）**：亮/暗主题编辑页 vs 预览页一比一（图片/网络图/徽标、代码块/表格/callout/列表/公式源码+渲染/Mermaid 源码卡+渲染）；基础文本编辑手感（点击落光标/拖选/双击选词/IME/撤销重做/复制剪切粘贴/方向键 Home End 上下行/格式与块转换快捷键）；只读属性块点击不落光标。
2. **验收合格后**：按红线主动构建安装版 `cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（不升版本号、不推送）。
3. **backlog 按所有者排期恢复**：属性块编辑重设计（代码/表格/callout/图片/HTML/frontmatter/脚注，基于基座 `Scene` 命中 + `query` + `RichDoc` 事务）；公式/图表细化；显示 Markdown 标记（基座 `typeset` inline 以 `ModelMap::Synthetic` 实现并恢复设置入口）；查找替换、链接面板、右键菜单、斜杠命令、选区工具栏、表格横滚、代码/表格悬停按钮、图片 lightbox 等。
4. **其它后端域**：按 [03 清单](../../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 与 ADR-0016 排期 P1 `aimio-workspace`、P2 `aimio-editor`、P3/P4。
5. **既有顺延**：迁移期门面 crate `crates/aimio-md`/`crates/aimio-richtext` 退役（所有者确认先保留，触发条件见 roadmap §3.3）；设置页返回入口宽度、远程图/data URL 后台解码等既有 backlog 不变；TeX/Mermaid/图片引擎仍留 `preview/` 端口适配。

## 已确认口径（红线，不重议）

- **ADR-0017 硬原则**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，与预览一比一；严禁编辑器再自造渲染/排版/绘制/场景/几何（核心 `edit/` 不得回潮；`structure_guard` 固化）；属性块编辑只能在基座交互能力（`Scene` 命中/`query` 几何/`RichDoc` 事务）上实现。
- 第一轮可编辑范围：基础文本（段落/标题/列表项/引用正文，callout 内只读）+ MathBlock/Mermaid 源码框；代码块/表格/callout/图片/HTML/frontmatter/脚注只读；`query::caret::{editable_pos, editable_selection}` 门控。
- 编辑器只提供编辑能力；`richtext/` 不再持有 layout/display/cache 拓扑/场景缓存；布局/媒体由基座 `md_base::LayoutCache` 输出。
- 解析/渲染/排版/场景/查询唯一基座；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene`/`query`/`render`/`typeset` 不读 `parse` AST；app 零纯逻辑（ADR-0015/0016）。
- 显示 Markdown 标记开关随 `edit/markup.rs` 删除暂不生效（`Config.show_markup` 保留、设置入口移除），后续基座恢复；公式/图表源码+渲染同显暂保留，后期细化。
- 原文只由「保存」写回；不改 `third_party/cpui`、无新依赖、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-secrets`。
- 守卫：app 源码禁止 `aimio_markdown::edit`/`EditLayout`/`DisplayBlock`/`EditEnv`/`edit::scene`/`edit::geometry`、旧自造排版符号、已删 `richtext/` 模块文件；核心 `src/edit/` 不得恢复、`typeset/source_box.rs` 不得恢复 Image/HTML/frontmatter 源码框；`richtext` 必须经 `md_base::scene`/`paint_ops`/`paint_media`/`query`。
- 测试基线：app lib 329（含 `richtext::` 6）+ `structure_guard` 5；核心 lib 47 + `dependency_guard` 6 + `m4_edit_display` 4 + `m3_image_pipeline` 6 + 其余；全仓 `cargo test --workspace` 全绿。
- `preview/md_image` 现只留 `decode`/`gif`/`remote`/`svg`/`ImageContent`；图片缓存由 `md_base::LayoutCache` 内置（旧 `ImageCache` 删除）；`paint_layer` 只处理转场画面；`richtext/` 不再有 `image_paints`。
- 离屏截图：`--page wysiwyg` 自动解锁编辑页（大文档加 `--wait-ms 2500`），`--page preview` 对照；本轮图在 `tmp/shots/m4d/`（本地，不入库）。
- PowerShell 5 无 `Set-Content -NoNewline`；中文文档改动用 edit/write 工具；`docs/architecture/02-app-modules.md` 为全量架构盘点，改区域职责须同步。
- 收尾后自测合格可主动 commit（英文 message、不推送）；安装版须所有者验收合格后主动执行。
