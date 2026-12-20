# ADR-0016：UI 层零纯逻辑——所有与 UI 无关的能力归后端分组并暴露入口

- 状态：生效（2026-12-21 所有者确认架构原则）
- 日期：2026-12-21
- 关联：[ADR-0015](ADR-0015-independent-markdown-core.md)（补充） ·
  [ADR-0014](ADR-0014-unified-markdown-base.md)（部分被取代） ·
  [ADR-0001](ADR-0001-cpui-replatform.md) · [ADR-0011](ADR-0011-self-built-source-editor.md) ·
  [后端分层设计](../specs/phase-12/01-md-backend-layering.md) ·
  [app 可独立后端清单](../specs/phase-12/03-app-backend-extraction-inventory.md) ·
  [standards/11 后端优先](../standards/11-backend-first.md)（执行规范） ·
  [roadmap](../roadmap/00-roadmap.md) · [CHANGELOG](../../../CHANGELOG.md)

## 背景

2026-12-21 所有者复盘：app 里业务/算法/IO 越多，界面越复杂，出入口越无逻辑可循，就会重演
「补东漏西」——徽标连续两次补丁（`f4aa767` 补 Markdown 写法、`8234d26` 补原始 HTML 锚包图）只是
表象；`aimio-app` 已达约 8.4 万行，混有解析片段、HTML/TeX/Mermaid/SVG 解析、高亮、排版几何、
模型状态机、文件系统、目录扫描/过滤、文档加载、文件动作、预取调度、探测线程、翻译会话编排等大量
与 UI 无关的代码。只要纯逻辑寄居在 UI crate，边界只能靠自觉，入口自然分散，UI 必然继续膨胀。

所有者口径：**所有与 UI 无关的纯逻辑能力都做成后端核心并暴露入口；层级分明、谁调用谁有迹可循；
app 只做界面、适配与编排。** 后端按域分组（Markdown 为 `aimio-markdown` 总分组，其它域同理），
不要求每个文件一个 crate，但纯逻辑不得留在 app；调用只能经过后端公开入口。

## 决定

1. **`aimio-app` 只保留 UI 与适配编排**：允许——cpui 控件/画布绘制适配器、输入/IME/菜单/弹窗/
   剪贴板/焦点/滚动等瞬态界面状态、交互覆盖层、事件转发、按后端公开模型组织的页面视图装配，
   以及 UI 控件/卡片/窗口自身的布局与动效；**禁止**——解析（Markdown/HTML/TeX/Mermaid/SVG）、
   领域模型/状态机、业务算法、文件系统/网络/进程/缓存/调度、校验/归一、文档/Markdown 排版几何/
   折行/列宽/命中/选区计算、前端自存第二份业务数据。若文件现在混合 UI 与纯逻辑，先按接缝拆出
   逻辑再改 UI。
2. **后端按域分组，必须有唯一公开入口**：
   - `aimio-markdown`（总后端，ADR-0015）：`parse`/`document`/`semantic`/`render`/`media`/
     `typeset`/`scene`/`query`/`ports`——Markdown 解析、RichDoc、语义归一、渲染/高亮、媒体策略与
     解码、排版/缓存/查询、出口场景；
   - `aimio-workspace`：工作区扫描/路径规范/格式过滤/树模型/文档会话/缓存目录/文件动作/保存写盘/
     链接解析/大纲提取/面包屑；
   - `aimio-editor`：源码编辑器模型/行布局/高亮状态/命令/查找替换/撤销；富文本编辑会话命令/
     查找/导航/剪贴板变换（文档真源仍在 `aimio-markdown::document`）；
   - `aimio-translate`（扩展现有）：无头翻译会话/任务调度/行分组/窗口估算/导出编排/提供商探测与目录；
   - `aimio-config`/`aimio-i18n`/`aimio-update`（现有维护）：配置保存/校验/迁移、文案、更新与
     远程下载/缓存；
   - `aimio-gallery`（按域收口，可先作为 workspace 同组模块）：卡片/目录数据装配、缩略图任务状态机、
     预取调度/缓存策略（输出任务与状态，渲染由 app 调 `aimio-markdown` + 媒体端口）；
   - `aimio-platform`（平台域，可先为模块）：单实例互斥/IPC/文件转发等 OS 无头能力（消息框等
     界面提示由 app 适配）。
   这些是**域分组**而非每文件一 crate；每个分组/子模块只经公开 facade 暴露命令、查询、事件/数据
   结构；App 不 import 其后端私有模块、不把逻辑再包一层写在 App 方法里。
3. **依赖与调用方向单一**：`aimio-app → 后端 crates`，后端之间只按公开 API 调用、依赖图登记且无环；
   后端 crate 一律零 `cpui`/零 `aimio-app`/零 UI 状态、不直接操作窗口或画布。后台线程/异步用
   `std::thread` + `mpsc` + 可注入的事件/唤醒端口（App 适配 `ui.waker()`），后端不依赖 UI 循环。
   网络只在 `aimio-translate`/`aimio-update`（与既有红线一致）；原文只由保存写回。
4. **入口契约即文档与门禁（执行规范 [standards/11](../standards/11-backend-first.md)）**：每个后端
   分组维护入口表（模块/公开 API/输入输出/调用方/测试），并先做新能力后端归属判定；新能力先归域
   并在后端实现，再在 App 适配显示；禁止先写 App 分支后补后端。结构守卫检查：
   App 禁引后端私有模块/出现解析/几何/IO/领域状态实现；后端禁引 cpui/aimio-app；每批迁移保持
   现有 Harness、双路径截图、性能与行为门禁全绿。
5. **分批迁移，不一次性重写**：按 [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md)
   排期：P0 `aimio-markdown`（M0~M4）→ P1 `aimio-workspace` → P2 `aimio-editor` → P3 扩展
   `aimio-translate`/`aimio-config`/`aimio-update` → P4 `aimio-gallery`/`aimio-platform`（可先同组
   模块）。每域搬迁前先补入口/等价测试，旧路径只接受致命修复；不改变用户可见行为。

## 否决的备选

- **纯逻辑留在 App，只按目录分组/自觉约束**：依赖方向无强制力、入口仍在 UI 层，随着功能增长必然
  再次膨胀和补漏；所有者明确否决。
- **每个文件/工具函数都拆独立 crate**：crate 碎片化、跨包内部类型胶水暴增；应按域分组、组内按
  模块/类分层并只暴露入口。
- **先把所有域一次性重写/搬完**：风险集中、丢失 W2/W3/Phase-9/10/11 已验证行为与性能基线；改为
  按域分批，每批过后门禁全绿。
- **后端只提供通用 `run`/任意回调给 App 拼**：App 仍需理解领域流程、入口形同虚设；后端应暴露
  命令/查询/事件类型的语义入口。

## 后果

- 正面：App 薄且只依赖公开入口，调用链路可从 crates/模块图直接追踪；某域能力/覆盖缺口在唯一
  后端口补齐，不再在多个视图/UI 文件里打补丁；可独立测试后端、强制零 UI 依赖、为未来多视图/多
  入口复用。
- 成本：需要定义各域 facade/数据结构与端口、拆分混合文件，短期迁移期保留旧依赖/临时双轨；
  每批需跑全量门禁与性能基准；需同步 `architecture/02-app-modules.md`、根 `AGENTS.md` 仓库地图、
  `standards/01 §2` crate 表、ADR INDEX、roadmap、CHANGELOG、CONTEXT。
- 长期：`aimio-app` 只做 cpui 展示与交互编排；新增功能默认落对应后端域并暴露入口，UI 复杂度
  不再随逻辑增长，层级与责任可循。
