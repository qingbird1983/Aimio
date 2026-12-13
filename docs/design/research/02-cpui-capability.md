# 02 — cpui 0.3 能力矩阵与 GPUI→cpui 映射

- 状态:定稿
- 日期:2026-12-12
- 关联:[ADR-0001](../adr/ADR-0001-cpui-replatform.md) · [03 UI 差距审计](03-ui-gap-audit-2026-12-12.md) · cpui 源码 `F:\Warehouse\Github\cpui`(路径见 `local/paths.md`)
- 何时读:写 UI 层代码前;遇到「原版有而 cpui 没有」的能力判断时;查 cpui API 正确用法时

## 1. 能力清单(实测过、可在本仓直接用)

| 能力 | cpui API | 状态 |
|---|---|---|
| immediate-mode 骨架 | `App` trait 每帧 `ui()`;状态平铺 struct | ✅ 已用 |
| 元素树 | `column/row/text/icon/button/image/scroll/grid/resizable/segmented/separator` | ✅ 已用 |
| 元素显示 | 链尾 Drop 自动 show;`children_with_response` 拿 Response(点击/右键) | ✅ 已用 |
| 树/虚拟列表 | `tree`(展开态可程序控制)/ KeyedList 变高 | ✅ tree 已用 |
| 弹层 | `dialog` / `alert_dialog` / `context_menu` / `menu_item` / popover | ✅ 已用 |
| 反馈 | `ui.toast(message).key(...).duration(...)` | ✅ 已用 |
| 富文本 | `rich_text` + TextRun(粗/斜/删/行内码/链接,`FontWeight(u16)`,`Color::hex`) | ✅ 已用 |
| 表格 | `ui.table(&TableColumn[..], rows)` + `row_height` | ⚠ 已用(样式待修,research/03) |
| 图片 | `Bitmap::from_png/from_jpeg`(Result);`ui.local_mut` 帧间缓存 | ✅ 已用 |
| 编辑器 | `textarea`(mono/placeholder/read_only/replace_text/select_text) | ⚠ 基础级(无高亮/行号) |
| 主题/语言 | `ui.set_theme(Theme::light()/dark())`;`ui.set_locale(Locale::zh_cn()/en())`(i18n feature) | ✅ 已用 |
| 窗口 | 单标题栏 = `Options::decorations(false)` + 自绘顶栏(非 macOS);`drag_window` / `minimize_window` / `set_window_maximized` / `window_maximized` / `window_focused` / `request_close` / `close_requested` | ✅ 用法已核实(research/02 §3 纪律 10;`integrated_title_bar` 仅 macOS) |
| 文件对话框 | `show_file_dialog` + `file_dialog_result`;Windows 文件用 `GetOpenFileNameW`,文件夹上游为 `SHBrowseForFolderW` | ✅ 已用;文件夹是本机补丁改 `IFileDialog`(见 §4) |
| 快捷键 | `actions!` + keymap `with_overrides`(可序列化→录制可持久化) | ✅ 已用 |
| 后台 | `std::thread` + `mpsc` + `ui.waker()`;节拍 `request_repaint_after` | ✅ 已用 |
| 帧间状态 | `ui.local_mut(id, init, f)` | ✅ 已用(图片缓存) |
| 动效 | `ui.animate` + Motion | 未用(Phase-1) |

## 2. 已确认缺口(与原版能力对照;降级决策见 ADR-0001)

| 缺口 | 影响 | 对策 |
|---|---|---|
| 无 Markdown 渲染器 | 预览需自建 | md_view(已做基础版;样式差距见 research/03) |
| ~~无离屏渲染~~ → **2026-12-12 修正:cpui-test Harness 提供官方无窗口渲染**(尺寸/主题/字体可设、脚本输入、`snapshot()` 公开帧像素、`png::encode`) | 宫格快照可做真快照管线;AI 可离屏自检 UI | 快照管线 + 自检工具 shot([research/04](04-offscreen-render.md) / [ADR-0002](../adr/ADR-0002-offscreen-via-cpui-test.md)) |
| 无窗口模糊(DWM acrylic) | 侧栏毛玻璃 | 纯色降级 |
| 无富文本编辑器(高亮/行号) | 编辑器降级 | textarea;自定义编辑器后续(参考 plinth-editor) |
| 无 FPS HUD | 性能预算量具 | 不复刻(GPUI 特供;cpui 无帧耗时探针,见 P-002);改用离屏基准 `examples/perf.rs` + [research/05](05-preview-frame-budget.md) |
| 无逐边 border(border_r/border_b) | 细节样式 | separator / vertical_separator 组合 |
| `Container::children` 返回 () | 拿不到 Response | 用 `children_with_response` |

## 3. API 使用纪律(实测陷阱,新代码必读)

1. **链尾 Drop 即 show**:不 `show()` 会消失;但闭包内先取文案再构建(cpui 元素借用冲突)。
2. `Color::rgb8` 不存在 → `Color::hex(0xRRGGBB)`;`FontWeight` 是 `u16` 包装(500 中黑,不是 700)。
3. `spinner().size()` 收像素(`.size(14.)`),不是枚举。
4. `ui.table` 第二参是 usize 行数;`TableColumn::new` 需 `&str`(enumerate + as_str)。
5. `read_only()` 无参 → `.when(running, |t| t.read_only())`。
6. `Bitmap::from_png` 返回 `Result` → `.ok()`;`IconName` 命名与 gpui-kit 不同
   (Close/Refresh/Edit/FolderOpen/Modules/WindowMaximize/Shrink/FileImage 等)。
7. `texts!` 宏不支持 `///` doc 注释 → 用普通 `//`。
8. sidebar_item 签名 `(current: &mut V, value: V, label)`——点击即改选中,当帧生效。
9. 变高列表用 `estimated_row_height`(会自动长高);固定 `h()` 会截断多行文本——
   **多行段落禁止手动定高**(research/03 的文字重叠根因即此类)。
10. **单标题栏(W1 核实)**:`Options::integrated_title_bar` **仅 macOS 生效**,其他平台保留系统
   标题栏;Windows/Linux 要单标题栏必须 `Options::decorations(false)` + 自绘顶栏
   (`.drag_window()` 拖动、`ui.minimize_window()` / `set_window_maximized` / `request_close` 自绘按钮)。
   关装饰后窗口仍可边缘缩放(Windows 缩放在窗口外侧)、有系统阴影与 Win11 圆角;
   `title_bar_insets` 非 macOS 返回 0。examples/overlay.rs 是官方用法样本。
11. **段落行高用文字自身**:`ui.rich_text(...).line_height(26)`——rich_text 默认 wrap,按行数
   自动长高;容器层 `.h(26)` 会把多行段落压成一行高度导致行间重叠(W1 修复方式)。
12. **窗口标题 ≠ `ui.title`**:`ui.title("…")` 绘制页面顶部的大标题元素;设置窗口标题用
   `ui.set_title(…)`(W1 修双标题栏时发现:误用曾在界面顶部多出一行全路径标题)。
   窗口标题文案只取文件名(`Path::file_name`),完整路径仍留在 `Document.name` 供改名映射。
13. **快捷键键名必须能被 `Shortcut::parse` 解析**:命名键表(backspace / delete / left… /
   enter / tab / space / escape / f1~f12)+ 单字符键;`mod-backquote` 这类长名非法,
   反引号写作 `` mod-` ``。`Keymap::bind` 在 debug 构建对非法键直接 `debug_assert` panic——
   **离屏 Harness 不解析 keymap,只有真实窗口启动才触发**(W5 后首次实机启动即崩)。

## 4. 与 gpui-kit 的映射速查

| gpui-kit | cpui 对应 |
|---|---|
| `Entity<T>` 状态体 | App struct `&mut self` |
| `cx.spawn` / Task | `std::thread` + mpsc + `ui.waker()` |
| `Editor`(高亮+行号) | textarea(降级) |
| `TextView`(Markdown) | 自建 md_view |
| `Theme` 语义 token | `ui.theme()` + document_theme 常量(token 纪律同 standards/10) |
| ListState 轮询滚动 | scroll_metrics / request_repaint_after 节拍 |
| Toast / Dialog / ContextMenu / Tree / resizable | 同名能力 ✅ |

> 结论:cpui 面积足够支撑复刻(弹层/虚拟化/主题/快捷键/后台模式齐);「离屏渲染」缺口已被
> research/04 修正(cpui-test Harness);模糊与富编辑器维持降级形态。UI 返工的关键不在框架能力,
> 在**组件层与视觉纪律**(research/03)。

## 5. 本地补丁记录(改动 cpui 源码,非配置绕过)

cpui 是 path 依赖(`local/paths.md`),允许本机打小补丁;补丁在 cpui 仓库单独提交,
升级上游时要重放/合并。补丁只改实现,不改 cpui 的公开 API。

| 日期 | cpui 提交 | 改动 | 原因 |
|---|---|---|---|
| 2026-12-13 | `6af22bf` | `popup.rs` 新增 `Ui::open_context_menu_at(target, at)` | 行尾「…」用 `dropdown_menu` 时按钮只在悬停渲染,鼠标移向面板即卸载 trigger、菜单消失;改为程序化打开同一份上下文菜单 |
| 2026-12-13 | `ca4adc6` | `cpui-icons/src/lib.rs`:`More` 三点半径从 0.01 改到 1.5 | 0.01 只靠描边宽度显形,15px 下三个点细到几乎看不见 |
| 2026-12-13 | `5fcb2b6` | `text.rs` 的 `Text` 默认色、`button.rs` 的 Ghost/Outline/Secondary 文字、`menu.rs` 与 `sidebar.rs` 的行文字:默认 `muted_foreground`,悬停/选中加深到 `foreground` | 界面字体按 plinth 口径统一为浅灰+交互加深,与图标同一套;输入内容与标题保持前景 |
| 2026-12-13 | `3c8d4cb` | `style.rs` 的 `Style::item`、`ui/button.rs` 的 Ghost 底色与图标色、`ui/menu.rs` 的菜单图标色:统一改成前景色低透明度叠加 / 浅灰→前景(浅色 4.5% / 7.2%,深色 6% / 10%) | 导航项、ghost 按钮与图标常坐在 `muted` 面板上,`muted` 或 `secondary` 的悬停底与面板同色;按钮图标原来直接用前景近黑色,与「图标浅灰」不符 |
| 2026-12-13 | `27dfec8` | `platform/windows/file_dialog.rs`:文件夹选择从 `SHBrowseForFolderW` 换成 `IFileDialog` + `FOS_PICKFOLDERS` | 前者是 Win7 风格的小树面板,不是用户期望的资源管理器;后者与「打开文件」同一套现代对话框 |

> 另:cpui 的 `ui.animate` 时长按数值跨度缩放(0→1 才等于 `theme.motion`),
> 用错了会慢几十倍——这是用法陷阱,不是 cpui 缺陷,见 `.agents/CONTEXT.md` 关键提醒。
