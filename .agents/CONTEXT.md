# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-07（会话主题：**Q-051 / Q-052 行与卡片的右键菜单 + 文件操作**）

## 当前状态（对照 roadmap 看板）

- **Q-051 / Q-052 ✅ 2026-12-07（所有者验收通过）**：
  三类目标（工作区根 / 文件夹 / 文档）× 四个入口（侧栏右键、侧栏「…」、宫格卡右键、
  宫格卡「…」）共用一份菜单定义；文件操作含重命名 / 删除到回收站 / 新建文档与文件夹 /
  移动到工作区目录 / 文档副本。设计见 `docs/design/plans/phase-9-context-menus.md`。
- **Q-044 ✅**：目录页边浮层（左 / 右切换、一级缩进、滚动跟随）；所有者已验收。
- Q-040~Q-043 ✅（飞书文档主题、frontmatter、代码高亮、公式、Mermaid，所有者验收）。
- Q-039 ✅ 待所有者手验免费源真实翻译；Q-038 🔄 余项（模型别名、按模型连通性）；
  Q-031 ✅ 另存为 / 导出到的系统落盘待手验。
- Q-045~Q-050 ✅（窗口最小尺寸、宫格两列、扩窗、缓存治理、更名 Aimio、新图标；
  窗口图标仍未接线）。
- git：main 已推送到 `origin`（GitHub `qingbird1983/Aimio`，HTTPS；2026-12-07 首次推送）。
  **提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-051 / Q-052）

- **`menu.rs`**：`MenuTarget` / `RowMenu { target, origin, corner, from }` / `MenuAction` /
  `MenuEntry` / `MenuState` / `MenuUi { menu, hovered_row, opened, focus }`；纯函数 `menu_items`
  （三类目标三套项）、`map_path`（路径前缀映射）；
  打开（`open_menu_at`：指针处，右键与「…」同一路径）、关闭（还焦点给编辑器）。
- **`menu_view.rs`**：`render_menu_layer` —— `deferred(anchored().snap_to_window_with_margin(8))`，
  复用「更多」菜单的 `row` / `hairline` / `Tone`、宽 208 / 项高 30；点外、`Esc`、再点同一「…」
  关闭；菜单打开时焦点在菜单上（`key_context("aimio-menu")`），`Esc` 绑定在 `boot.rs`。
- **`menu_actions.rs`**：导航类动作（在宫格中打开 / 刷新 / 打开 / 翻译这篇 / 导出译文 /
  另存为 / 复制路径 / 从侧栏移除）+ `reveal`（Windows `/select,`）。
- **`file_ops.rs`**：名称生成（`未命名 2` / `新建文件夹 2` / `主名 副本 2`）、文件名校验、
  改名（文档保留扩展名、仅大小写变化走两步 rename）、删除（`trash` 进回收站）、新建、
  移动（同名不覆盖、跨盘提示）、路径前缀迁移（当前文档 / `Document.name` / workspaces /
  recent / expanded / collapsing / 宫格栈 / 译文缓存）。
- **`prompts.rs`**：重命名输入、删除确认（`AlertDialog`）、移动目录列表（点目录即移动）。
- **`sidebar_row.rs`**：行渲染、行尾「…」与文件夹行 / 根行的「+」（从 `sidebar.rs` 拆出）；
  行尾两段 22px 区域判定点击，hover 行 / 按钮时显示（`hovered_row` + 按钮自身 hover 兜底）；
  「+」有「新建」气泡，点开只有「新建文档 / 新建文件夹」（`RowMenu.new_only`）。
- **接线**：侧栏根行 / 目录行 / 文档行的右键与行尾点击；文件夹行与根行多一个「+」（`sidebar.rs`）；
  宫格文件夹卡右下「…」+「+」、文档卡右上「…」（`gallery_card.rs`，原 `reveal` 迁出）。
- **状态**：`document.rs::clear_document`（删除当前文档回空态）、
  `gallery.rs::GalleryState::invalidate`；`app.rs` 加 `menu_ui` 并在渲染末尾挂层。
- **依赖**：`trash 5.4.0`（MIT）已登记 `standards/02` 附录 A。
- **i18n**：32 条双语文案（菜单项 + 对话框 + 失败原因 + 默认文件名）。

## 验收证据（分级，不混用）

- **passed（门禁）**：`cargo fmt --all`；`cargo clippy --workspace --all-targets -- -D warnings`；
  `cargo test --workspace --locked`（含新增单测：`menu_items` 三类、`map_path`、名称校验、名称递增、跨盘判定）；`check-size`；`check-secrets`。
- **passed（启动冒烟）**：`aimio.exe tmp/samples/sample.md --mock-translator` 存活 8s 无崩溃。
- **passed（真机 + 所有者验收，2026-12-07）**：侧栏工作区根 / 目录 / 文档三类右键菜单；侧栏行尾「…」点击开菜单；
  宫格文档卡右上「…」开菜单且按钮高亮；同一文档在侧栏与宫格逐项相同；当前文档 / 非当前文档 / 文件夹
  三套项不同；重命名对话框（预填主名）；删除确认框（「移入回收站」）；菜单从指针处展开、贴边；
  行尾「…」随行 hover 显示、移开消失，鼠标直接落在行尾也能点；根行折叠三角紧跟目录名；
  文件夹行 / 工作区根 / 文件夹卡显示「+」（气泡「新建」），点开是「新建文档 / 新建文件夹」面板；
  宫格页顶栏「+」在当前目录建空白文档并打开、其后「…」给出文件夹菜单。
- **passed（所有者验收，2026-12-07）**：Q-051 / Q-052 整体验收通过（菜单三类四入口、
  文件操作的完整流程）。
- **not run**：暗色主题下的菜单观感、窗口底部菜单贴边（未单独截图）、macOS / Linux。

## 下一步

1. 手验遗留：Q-031（另存为 / 导出到落盘）、Q-039（免费源真实翻译）。
2. 菜单第二版候选：行内改名、文件夹副本、菜单键盘导航 / 子菜单、长菜单滚动（backlog）。
3. 发布线：窗口图标接线、LICENSE、README 与打包（仓库已公开，见 backlog）。

## 坑与注意

- **右键与「…」只差锚点**：新增入口只写 `menu_ui.menu`，不要复制菜单项列表；
  项集合只在 `menu_items` 一处（同类型在侧栏与宫格必须逐项相同）。
- **行内子按钮收不到点击**（gpui：行的打开动作先命中）：侧栏「…」用**行尾 44px 区域判定**、
  宫格卡用**右上 / 右下角 24px 区域判定**（`on_mouse_down(Left)` + `stop_propagation`），再由
  `menu_just_opened()`（300ms）抑制同一次 click 打开文档 / 目录。不要在行 / 卡里挂按钮自己的 on_click。
- **「…」用行 hover 显示**（hovered_row），按钮自身 .hover 兜底：鼠标直接落在按钮上时行
  hover 可能没赶上；按钮始终渲染（opacity 0），点击由行尾区域判定，不依赖按钮 on_click。
- **gpui `Context` 没有 `stop_propagation`**：元素事件要用普通闭包（`&mut App`）或
  `cx.listener` 里改用 `cx.listener` 的回调参数——见 `sidebar_row.rs` / `gallery_card.rs`。
- **改名 / 移动必须走 `rewrite_path_prefix`**：`Document.name` 也是路径字符串（标题用它），
  只改 `document_path` 会出现「标题还是旧名」。
- **删除后 `drop_path_prefix`**：当前文档 → `clear_document`；工作区根被删 → 工作区条目移除；
  宫格栈截断到最近未命中父级。
- **600 行硬上限**：`app.rs` 现在 599；再进任何方法就超，往 `menu*.rs` / `file_ops.rs` 放。
- **删 / 改文件失败不静默**：`trash` 失败、重名、跨盘、只读都走 `message`，原文件不动。
- **目录是页边浮层，不占正文布局**：默认停靠时正文列不移动；`reading` = content + layer。
- **目录开关不在顶栏**：开目录的图标画在正文左上 / 右上角（与面板头部收起按钮同一条线，随左右镜像、
  图标也水平翻转）；平时贴边，hover 前移 10px 到收起按钮的位置。
  目录展开时它隐藏、面板自己的「收起」接管；层在正文之上，正文滚到边也不会盖住它。
- **窗口最小 480×480**：顶栏收缩顺序：面包屑 → 布局组 → 翻译；左栏切换与窗口控制保留。
- **展开左栏会扩窗**：`open_sidebar` 在窗口 < `sidebar_need()` 时 `window.resize`；
  阈值必须与 `sidebar_visible` / 自动收起共用 `sidebar_need()`。
- **滚动跟随靠轮询**：`TextView` 不派发滚动事件，`logical_scroll_top()` 是唯一稳定来源
  （目录 220ms / 窗口化翻译 400ms）。
- **`outline_list` 换文档要 reset**：`document.rs` 重建 `OutlineList`，否则旧条目数残留。
- **快捷键唯一来源**：`shortcuts.rs` 的 `DEFS`（动作 id / 文案 / 默认键 / 动作构造），
  `config.shortcuts` 覆盖默认；菜单、气泡、设置页都经 `App::shortcut`，改键不会三处不同步。
  设置页点键帽录制，保存后 `rebind`（过滤旧绑定再整体写回）；录制时空转所有动作 handler，
  否则 Ctrl+S 会先保存。新键位先在编辑器里试——编辑器上下文会吞 Ctrl+N 一类。
- **视觉基准**：UI 与文档标题最高 500（MEDIUM），不用 600/700；视觉任务先读
  `docs/design/ui/visual-baseline.md`。
- **构建**：多重 tree-sitter feature 时 `$env:RUSTC_WRAPPER=""`（P-024）；
  `bash scripts/check-size` 在本机要用 Git Bash（`C:\Program Files\Git\bin\bash.exe`）。
- **发行包**：`cargo build --release -p aimio` 后跑
  `C:\Users\42527\AppData\Local\Programs\Inno Setup 6\ISCC.exe installer\aimio.iss`，
  产物 `dist/aimio-<版本>-setup.exe`（dist/ 不入库）。release 用 `windows_subsystem` 隐藏控制台，
  debug 保留；exe 图标与版本由 `aimio/build.rs`（winresource）嵌入。
