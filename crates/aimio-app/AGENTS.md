# aimio-app —— UI 层区域规则

cpui 接触面**全仓唯一**在本 crate。改本区域前先读根 `AGENTS.md` 与本文件;视觉类改动另读
[visual-baseline](../../docs/design/ui/visual-baseline.md) 并过 [standards/10](../../docs/design/standards/10-ui-delivery.md) 交付循环。

**官方文档与同类先例先行（每轮设计/实现前必做）**：先精读相关官方文档并研究透彻——cpui 从
[官方中文指南](https://cpui.io/zh-cn/guides/guide/) 进入，按需读布局、主题、自定义组件、无障碍、输入法等，
并对照快照源码 `third_party/cpui/`；**设计前同时主动查 Winc / plinth 的同类实现**（`local/paths.md`；它们是
技术实现思路的先例与样板，不要闭门造车、不要等所有者提醒；Winc GPL 只读思路禁抄代码，plinth Apache-2.0
可参考并保留声明）；先查官方全部入口与推荐写法，再决定怎么用，不要只查一个 API 就下“框架限制”结论（P-043）。
官方优先：现成组件 → 官方其它机制 → 应用层自定义组件/画布 → 最后才最小快照补丁并登记上游候选。

1. **immediate-mode**:状态平铺在 `app::App` 结构体上,每帧由 `ui()` 重新声明界面;不用 Entity/回调持有状态。
2. **借用纪律**:children 闭包先取文案/数据再构建(闭包不能再借 `App`);模态确认用 take-then-restore;
   mpsc 事件 drain 到 Vec 后处理;树渲染用解构取 disjoint 字段。
3. **后台模式**:后台工作 = `std::thread` + `mpsc` + `ui.waker()`;切换文档清事件通道(代次失效);禁 tokio。
4. **体量**:单文件 ≤ 600 行(scripts/check-size 硬卡);超限先拆模块再提交。
5. **视觉纪律**:颜色/字号/间距走 cpui theme 与本仓 document_theme 常量,禁裸值;四态(空/载/错/禁用)齐备才算 L2。
   **全局焦点环统一 1px accent 蓝色发丝线**（原生/自定义/自研一样；指针焦点不显环，输入框保留 1px accent 边框），
   禁止页面手写 `Style::ring`；**组件选型按阶梯**：原生 → 微调评估 → 自定义（原生原子件组合）→ 自研，
   全部遵守统一属性/动作/状态（[component-standards](../../docs/design/ui/component-standards.md) / ADR-0022）。
   **输入框一律走 `ui::input::TextField`（复合输入框 `frame` + `frameless`）**；禁止页面直接调用
   `ui.text_input` / `ui.textarea`（`tests/structure_guard.rs` 双守卫卡住）。
   **文字/图标/布局/动效/悬停/面板/动作归一**：严格按 `docs/design/ui/` 下权威文档（标准体系地图见
   `component-standards.md` §0）：字号仅 {11,13,17,20}、界面字重仅 400（禁止 `font_medium/bold`，品牌字块例外）；
   行悬停/选中只用 `tokens::row_fills`/`nav_fill`；面板形态按 §5；动效只经 `ui::motion`（禁止手写
   `Motion::new`/`animate_with`；守卫唯一白名单 `ui/motion/mod.rs` 出口自身）；新动作/菜单/快捷键/CLI 必须按 `action-standards.md` 注册。

## 目录分区(2026-12-14,Q-100)

`src/` 按产品领域分 10 组 + 入口层(全貌、替换接缝与动效边界见
[docs/architecture/02-app-modules.md](../../docs/architecture/02-app-modules.md)):

| 组 | 职责 |
|---|---|
| `shell/` | 顶栏、菜单、快捷键、文件对话框、toast |
| `ui/` | token、通用控件、动效原语与预设 |
| `workspace/` | 侧栏、文档、正文区容器、大纲、状态栏、扫描；Phase-14 起扫描/路径/侧栏行模型/面包屑/过滤/文档会话规则/链接解析/大纲提取纯逻辑归 `aimio-workspace`，此处重导出入口并保留 UI 适配 |
| `preview/` | 阅读/译文/编辑/缩略共用的支撑适配：阅读主题与排版门面（`document_theme`/`typography`/`diagram_theme`）、字体（`fonts`）、SVG 绘制适配（`svg_paint`，解析在核心 `media::image::svg`）、高亮门面（`highlight`）、图片 lightbox（`lightbox`）；旧 `md_image`/`math`/`mermaid`/`footnote`/`body_width` 已迁核心并删除（Phase-18），不得回潮 |
| `md_base/` | Phase-12 Markdown 基座门面（M2c 后薄适配：核心负责排版/Scene/查询；本目录保留 `LayoutCache` 端口转发、`PaintBackend`（`CpuiPaint`）cpui 绘制与图片/GIF/SVG 元素、`paint_ops`/`paint_media`、`CpuiText`/`CpuiCodec`/`Strings` 端口实现、`remote` 线程/waker 适配（状态机在核心 `media::image::remote`）、本地化门面/类型重导出、远程媒体需求从核心结果派生；**M4c-2** 删除旧预览回退，阅读/译文/缩略无条件走基座；**M4d** 编辑页显示统一走 `LayoutCache`/`scene`/`paint_ops`/`paint_media` 与阅读一比一（见 [设计稿](../../docs/design/specs/phase-12/00-unified-markdown-base.md)、[M4c 报告](../../docs/design/specs/phase-12/m4c-report.md)、[M4d 报告](../../docs/design/specs/phase-12/m4d-report.md)） |
| `editor/` | 选区命令、查找替换（共享查找条外壳与源码命中状态）；Phase-15 P2 起源码模型/行布局/高亮/查找状态/命令计划/源码框纯计算/富文本查找状态归 `aimio-editor`，此处重导出并保留视图、命令门控/执行与输入适配 |
| `richtext/` | 所见即所得编辑页（Phase-10/11 交互能力；**Phase-12 M4d 起只保留编辑覆盖层**）：显示层统一走基座 `LayoutCache`（`editing=true`）→ `scene` → `md_base::{paint_ops, paint_media}`，与阅读页一比一（图片/网络图/徽标/代码/表格/callout 等按预览渲染；仅公式/Mermaid 保留源码+渲染同显）；本组只含 `mod`/`bridge`/`overlay`（选区/光标/IME）/`input`（基础文本输入/导航；Phase-20 M1 输入辅助接线、M3 被占用 Named 块移动快捷键消费）/`input_source`（公式/Mermaid 源码框）/`clipboard`/`command`（格式/块转换）/`find`（查找替换，复用共享查找条与核心 query）/`links`（M1b 链接面板，核心 `link_context` + `apply_link`）/`inline_edit`（M1b 行内公式浮层与图片/引用图面板，命中来自 `Scene.hits` 锚点）/`selection_toolbar`+`popup_list`+`command_choices`（M1c 选区工具栏/弹层列表/转换·插入候选）/`context_menu`+`lang_bar`（M1c 右键菜单/代码语言条）/`slash_menu`（M1c 斜杠命令，Phase-20 M2 起容器内段落/标题可用）/`blocks`（M2a 编辑页交互态 `UiState` + `Scene.hits` 操作按钮/复制反馈/横滚/表格菜单执行）/`callout_bar`（M2b callout 类型/标题顶部面板）/`block_handle`（Phase-20 M3 顶层块手柄与块菜单：上移/下移/复制 Markdown/删除块，几何只消费 `LaidDoc` 块顶）/`block_drag`（Phase-20 M4 顶层块拖拽排序：阈值/落点指示线/边缘自动滚动/Esc·右键取消，几何只消费 `LaidDoc` 块顶与 `theme.accent`）/`tests*`；第一轮基础文本类编辑，属性块只读后期重设计；可编辑判定与导航在核心 `query::caret`（见 [ADR-0017](../../docs/design/adr/ADR-0017-editor-display-uses-base.md) / [M4d 报告](../../docs/design/specs/phase-12/m4d-report.md)） |
| `translate/` | 翻译会话、视图、导出；Phase-15 P3 起窗口/目标选择、导出/缓存清理判定、会话线程调度与缓存节流、探测/目录、文档解析成单元归 `aimio-translate`，此处保留视图、事件循环与通知适配 |
| `settings/` | 设置页、探测、配置写回 |
| `files/` | 文件动作、保存编排与确认（纯磁盘动作/路径映射/原子写与另存规则归 `aimio-workspace`） |
| `gallery/` | 宫格、列表视图（Phase-16，不加载缩略图/不跑宫格布局状态）、显示菜单与排序、卡片、转场、离开宫格后的空闲工作集回收（Q-166）；Phase-15 P4 起卡片模型/目录装配/前纸、缩略预算与任务规划、缩放规格归 `aimio-gallery`，Phase-16 起排序规则/列表行模型/时间格式同归 `aimio-gallery`，此处保留渲染/转场/缩略缓存与预取会话 |

入口层:`lib.rs` / `app.rs` / `boot.rs` / `i18n.rs` / `single_instance.rs`（Phase-15 P4 起互斥/命名管道 IPC/路径转发归 `aimio-platform`，此处保留 `MessageBoxW` 与路径落工作区适配） / `paint_layer.rs`（`custom_area` 位图分发）。界面文案在
`crates/aimio-i18n/locales/<tag>/*.ftl`（`t!` / `tr`），`i18n.rs` 只做语言应用与
provider 错误映射；不新增第二套文案表。新文件先归既有组;确需新组时
先改 02-app-modules 并登记。组根统一 `mod.rs`,组内模块 `pub(crate) mod`,跨组引用
`crate::<组>::<模块>`。
