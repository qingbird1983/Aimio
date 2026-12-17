# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Phase-9 源码编辑器规划与设计定稿**——grilling 两轮完成，方案/设计稿/ADR/看板/CHANGELOG 落盘；未写实现代码）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成并验收；Phase-8 核心切片已所有者实机验收；Q-155~Q-157 已验收。
- **Phase-9 源码编辑器（进行中 · 规划与设计定稿，待实施）**：
  - 合同 `docs/design/plans/phase-9-source-editor.md`；设计稿 `docs/design/specs/phase-9/00-source-editor.md`（290 行，
    含 W0 原型验证清单与预案）；ADR `docs/design/adr/ADR-0011-self-built-source-editor.md`；看板 §1.1 已建行。
  - 方向（所有者 grilling 两轮确认）：文档源码页 cpui `textarea` 替换为 `aimio-app/src/editor/` 内**自研轻量
    Markdown 源码编辑器**（cpui 公开 `ui.canvas` / `Painter` / IME / 键盘输入 API；不改 cpui、不新依赖）；
    行号 + Markdown 语法着色（复用 `preview/highlight` 词法器，围栏内嵌套语言高亮，配色走
    `document_theme::colors(is_dark).syntax.of(kind)`）+ 滚动条贴页边（外层 `ui.scroll()`）+ 当前行/行号高亮 +
    Tab/Shift+Tab 4 空格缩进 + 自研撤销/重做（`EditGroup`，全部替换一步撤销）；默认软折行（行号只标逻辑行）、
    不加开关；文本真源仍 `App.editor: String` + 行索引（≤200KB 流畅、1MB+ 关闭着色降级，初值阈值 512 KiB）。
  - 保持：查找替换（匹配高亮改由编辑器自绘）、选区命令、选区翻译、右键菜单、翻译中只读冻结、dirty/保存/外部
    修改检查、分栏同步（`editor_response` 改为外层滚动容器 Response）、切换文档 `reset()`。
  - 外部直改 `app.editor` 的接线点（须经模型或 `invalidate`）：`workspace/document.rs` 载入/清空、`workspace/links.rs`
    任务勾选/恢复、`editor/editor_commands.rs` 翻译落地。
  - 顺延 backlog（grilling 未选）：列表/引用续行、自动配对、查找替换增强（正则/大小写/全词/计数）、软折行开关；
    WYSIWYG 富编辑器另列顺延。
  - **尚未实现**：无代码变更、未构建安装版、无新提交前门禁回归。
- Q-157（2026-12-18 已验收）：顶栏左上只留侧栏开关（「添加文件夹」只在资料库行尾 `+` 与 Ctrl+Shift+O）；
  `title_bar::bar` 左侧内边距 侧栏展开 10 / 收起 52；验收后已重建安装版 `dist/aimio-md-0.1.0-setup.exe`（0.1.0 未升）。
- Q-156（2026-12-18 已验收）：设置页「显示」分区 + 资料库格式筛选（`config.display.library.formats`，缺字段默认 `[md]`、
  空数组保持全不选；`workspace::filter::ensure_visible` 缓存 key = `scan_epoch` + formats + keep_dirs + locators）；
  未来多格式时格式选择器改「按钮 + 弹窗分类列表（文档类/图片类/代码类）」（backlog）。

## 下一步（新会话从这里开工）

1. **实施 Phase-9：先做 W0 可行性原型**（设计稿 §10 验证清单）：`ui.scroll()` 内大高度 canvas、paint 时滚动偏移与
   重绘、裁剪、`canvas.ime()` 中文输入/候选窗、`Tab`/`Shift+Tab` 与焦点导航优先级、键位（Undo/Redo/Word/Copy/Paste）
   读取、鼠标坐标→字节（缩放 1 与 1.5）。不可绕缺口先停下报所有者，不私改 cpui。结论回填设计稿 §10。
2. W0 通过后按 W1（model/layout/highlight 纯逻辑+单测）→ W2（view 替换 `render_editor_pane` 并接线）→ W3（行号/
   着色/当前行/匹配/选区/滚动条视觉 + 亮暗 shot）→ W4（Tab 多行缩进、200KB/1MB 基准与降级、selfcheck、报告验收）。
3. Phase-8 剩余（待所有者安排）：布局/页面 UI 精修、50k 性能实测、阶段报告。
4. 新规则：功能/优化/修复经所有者验收合格后**主动构建安装版**（`cargo build --release -p aimio --locked` →
   `ISCC.exe installer\aimio-md.iss`），无特别要求默认不升版本号。
5. 悬挂项：图片覆盖精修另行开版；权限门禁/只读模式与设置页只读｜读写选择顺延至知识库阶段；多格式查看与
   「显示格式选择器弹窗分类列表」待多格式落地时一起做；Q-098 CI/更新通道等外部条件。

## 未决问题 / 已知边界

- Phase-9 待 W0 回填：canvas 在滚动容器/IME/Tab 键/键位读取的实际行为；若需最小 cpui 公开 API 补丁须所有者批准。
- Phase-9 已知限制：无多光标/折叠/LSP；屏幕阅读器编辑语义仅 canvas role/label；> `HIGHLIGHT_LIMIT` 无着色；`\t` 按
  4 空格宽显示。
- Q-156 已知边界：当前扫描只收 Markdown，取消 `.md` = 资料库/树全隐；外部单文档不进资料库、只写 `config.recent`。
- 安装器运行需 UAC；不静默改系统默认 `.md` 程序。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、滚轮滑行手感、阅读固定像素不随系统文本缩放。
- 2026-12-18 文档轮发现既有 flaky：`gallery::thumb::state::tests::thumbnail_image_area_still_clicks_open_the_document`
  在 `cargo test --workspace --locked` 下两次失败、单跑通过（与本轮文档改动无关；已记 roadmap §3.1 待办）。
- 审计 18 有意保留：`==` 未配对 O(N²)；API key 明文（DPAPI 产品决策）。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **Phase-9（改源码编辑必读）**：
  - cpui `textarea.highlight(range, color)` **只是字后背景色**，不能做前景语法着色；`unframed` 内边距为 0（滚动条贴不到
    页边）；无行号/当前行/Tab 缩进；撤销栈是控件私有。要行号+着色+贴边必须自研（P-038）。
  - 文本真源是 `App.editor: String`：任何直接改 `app.editor` 的地方（document 载入/清空、links 任务勾选/恢复、
    翻译落地）必须同步 `source_editor.reset/invalidate`，否则布局/高亮/撤销错位。
  - `dirty` 用统一编辑入口置位（`editor != saved_text`），不要再依赖控件 `response.changed()`。
  - 选区命令/选区翻译不再走 `ui.text_selection/replace_text/select_text`（那是 cpui textarea API），改读
    `source_editor.cursor` 并走模型 `replace/select`；`find_replace::highlight_current` 删除，匹配由视图绘制。
  - 分栏同步 `scroll_sync.rs` 依赖 `app.editor_response` 是滚动容器 response（`scroll_metrics` 可读），别存成 canvas response。
  - W0 前别把 canvas 方案当既成事实：设计稿 §10 的 7 项验证是前置；IR 中 Tab 焦点、IME、滚动偏移重绘任一不过先报所有者。
- **Q-156（改显示过滤/list 必读）**：读侧栏/宫格数据前必须先 `workspace::filter::ensure_visible(app)`；会令可见树失效的
  事件：扫描落地（`scan_epoch += 1`）、勾选变更（`scan_epoch += 1`）、新建目录（`keep_new_dir`）、当前定位目录变化、
  `remove_workspace`；`formats` 为空返回空树（UI 层按 `formats.is_empty()` 提示）。`ContentFormat` 严格反序列化，数组层
  `lenient_formats` 过滤未知；空数组必须保持为空。
- **Q-157（顶栏动作）**：顶栏左上固定动作只允许侧栏开关（`title_bar::left_actions`）；「添加文件夹」入口只在资料库分组行尾
  `+`（`sidebar/tree.rs`）与 Ctrl+Shift+O。
- **Q-155**：外部单文件入口只走 `boot::apply_startup` 文件分支与 `single_instance::poll_incoming` 的
  `App::open_external_file`，不要放回通用 `switch_to`。
- 体量：源文件 600 行上限；`app.rs` 598/600、`tree.rs` 584/600、`boot.rs` 575/600、`architecture/02-app-modules.md`
  300/300，再加内容前先拆/精炼。
- cpui 隐式 ID（P-032）：条件兄弟元素改后续 ID，占位容器/浮层始终声明；换文档 `set_scroll_offset(0)`；`aimio-md` 树深
  上限 256；宽容枚举统一 `aimio-config/src/lenient.rs`；`aimio-md` 无 UI 依赖；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；
  原文仅保存写回。
- 门禁：`cargo fmt --all`、`clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked`、
  Git Bash `bash scripts/check-size` / `check-secrets`（pwsh 里 `bash` 会落到 WSL，须用 `...\Git\bin\bash.exe`）。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls + check-size/check-secrets；提交在门禁全连后主动执行；推送/发布/改设置须所有者
  明确要求。本机启动脚本桌面 `Start-Aimio-Dev.bat`（先 `cargo build -p aimio`；运行中 exe 锁二进制，重启前先关窗口）。
