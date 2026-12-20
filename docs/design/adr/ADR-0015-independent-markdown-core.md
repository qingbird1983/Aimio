# ADR-0015：Markdown 后端核心独立成 crate 与分层分类契约

- 状态：生效（2026-12-21 所有者确认独立 crate、分层与分类覆盖方向）；实施：M1 已落 `crates/aimio-markdown`（`parse`/`document` 迁入 + 旧 crate 重导出门面 + `semantic`/`scene`/`ports` 骨架，见 [01 §10](../specs/phase-12/01-md-backend-layering.md)）
- 日期：2026-12-21
- 关联：[ADR-0014](ADR-0014-unified-markdown-base.md)（部分被取代） ·
  [ADR-0013](ADR-0013-rich-document-model-wysiwyg.md) ·
  [ADR-0004](ADR-0004-self-built-markdown-upgrade.md) ·
  [Phase-12 设计稿](../specs/phase-12/00-unified-markdown-base.md) ·
  [后端分层设计](../specs/phase-12/01-md-backend-layering.md) ·
  [语法覆盖矩阵](../specs/phase-12/02-syntax-coverage-matrix.md) ·
  [app 后端可独立清单](../specs/phase-12/03-app-backend-extraction-inventory.md) ·
  [CHANGELOG](../../../CHANGELOG.md) · [roadmap](../roadmap/00-roadmap.md)

## 背景

Phase-12 让阅读/翻译/缩略图共用 `md_base/`，但基座仍放在 `crates/aimio-app/src/md_base/`：
这是 app 内的排版模块，不是独立后端。它直接引用 `crate::preview::*` 86 处、`use cpui::*` 18 处
（旧 HTML 解析/主题/图片解码/代码/公式/表格列宽/字体等），输出类型也直接持 cpui 类型。

徽标排版问题暴露了结构后果：同一「行内图片」语义在模型里有 Markdown `Image/ImageRef`、链接 mark、
HTML `RawHtml` run（含 `OBJECT_CHAR` 占位）及块级 `HtmlBlock` 多种表示；行内图片分组/可见文本/流式排布
规则分散在 `layout_paragraph_with_images`、`layout_mixed_paragraph`、`layout_html` 等入口。先是
`f4aa767` 修 Markdown 写法，随后仍漏原始 HTML 徽章，`8234d26` 再修另一入口。每次只补一个入口，
无法保证下一语法或下一视图不漏；这是分层、分类与出口未收口的工程问题，不是测试数量问题。

所有者判断：解析/渲染/排版应是独立于 `aimio-app` 的 Markdown 后端核心能力；UI 只知道在什么位置
显示什么（绘制/交互指令），不知道 Markdown 语法；语法覆盖按类别分组在对应层补齐，出口不分散。
「不新增 crate」的旧约束会把能力锁死在 app 内并诱发补丁，应取消。

## 决定

1. **总后端 crate `aimio-markdown`**：新增零 UI 依赖的逻辑层 crate `aimio-markdown`，作为整个
   Markdown 后端的总分组/总 crate；内部按类组织：`parse` 类（承接原 `aimio-md` 的 AST/原文偏移/大纲）、
   `document` 类（承接原 `aimio-richtext` 的 `RichDoc`/往返/编辑事务）、`semantic`/`render`/`typeset`/
   `media`/`scene`/`query`/`ports`。不再把解析/模型/排版拆成多个顶层后端 crate；迁移期旧 crate 名只
   作重导出 shim，完成后删除（`aimio-translate` 等外部依赖改走 `aimio-markdown` 的公共类）。本决定
   取代 ADR-0014 中「`md_base` 留在 `aimio-app`」「不新增 crate」「以 `cpui` 只在 app 为由禁止独立
   逻辑 crate」的相关表述；ADR-0014 的单一基座、`RichDoc` 真源、显示参数化、整页编辑态与分批迁移
   继续有效。app 内其它可独立后端域（工作区/文件、编辑器、媒体/探测/翻译无头编排）的盘点与排序见
   [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md)，按需归入 `aimio-markdown` 或
   新后端分组，不为每个模块造 crate。
2. **核心内部分层，同一方向数据流**：
   `RichDoc` → **L1 语义归一**（`SemanticDoc`）→ **L2 渲染样式**（`StyledDoc`）→
   **L3 排版几何**（`LaidDoc`）→ **L4 出口场景**（`Scene`：绘制指令/命中区/无障碍节点/媒体状态）。
   每层只依赖前一层输出；L1 是唯一解析/归一 Markdown 内联与 HTML 片段的地方，L2 只产出样式片段与
   文案，L3 只产出自身几何（不解析源码、不碰主题色字面值、不做 IO），L4 只给出 UI 可映射的原语。
   排版只允许一个行内流引擎与一个块流引擎，禁止再按「段落含图片/HTML 混排」分叉出平行入口。
3. **出口契约与 UI 边界**：`aimio-markdown` 用自有几何/颜色/字体角色/绘制指令类型；UI 适配层把
   `Scene` 翻译成 cpui 绘制（文字/位图/矢量/路径/裁剪/图标）并转发命中事件，覆盖层只能画自己的
   叠加物（光标/选区/IME/查找高亮/菜单）和使用基座提供的查询几何，不得解析 Markdown/HTML、不得
   重算块高/行盒/列宽/折线或另写块外观。允许 UI 知道交互角色（链接、脚注、任务、图片放大、复制、
   滚动区等）与载荷，但不知道语法形态。
4. **端口（trait）与所有权**：核心不依赖 `cpui`、`aimio-app`、`preview` 或任何 UI 状态。
   文本测量/字形/字体回退走注入的 `TextEngine`；媒体获取/解码/光栅化走注入的 `MediaProvider`
   （本地读取、data URL、位图/GIF/SVG 解码与远程读取；网络请求仍只由 `aimio-update`/已有远程缓存
   适配器承担）；绘制由 app 的 `PaintBackend`。图片的**分类、尺寸/缩放/圆角策略、媒体状态机、
   占位与排版槽位**归核心；I/O 与像素解码适配归 app/端口。
5. **分类优先的覆盖制度**：建立按域分组的语法覆盖台账（[02-syntax-coverage-matrix.md](../specs/phase-12/02-syntax-coverage-matrix.md)）：
   块族 + 行内语义节点 + 正交属性轴（来源形态、链接、格式、呈现角色、状态等）。多种语法先归一到同一
   语义节点（如 Markdown 图片/链接包图/引用图/HTML `<img>`/`<picture>`/`<a><img></a>` 统一为
   `Image` 节点 + 属性），再经唯一渲染/排版路径；「徽标」是行内图片链的呈现类别，不是独立图片格式。
   新增/修复覆盖必须落到对应分组与唯一层，并补**等价写法归一测试**；禁止在 app/覆盖层按语法打分支。
6. **迁移与门禁**：先以 [分层设计](../specs/phase-12/01-md-backend-layering.md) 与覆盖矩阵定稿，
   再按批次迁移（`aimio-markdown` 骨架+parse/document 类收拢+语义归一 → 渲染/排版+适配器并切换内部
   调用 → 图片/徽标/分类收口 → W4/W5 在核心上收口并删除旧 `preview`/`md_base`）。迁移期保留现有
   双路径截图/行为/性能门禁与内部回退开关，`aimio-markdown` 不以任何形式引用 `crate::preview`/app 或
   `cpui`；旧 `preview` 只接受致命修复，不再新增样式/块能力。`aimio-app` 内其它可独立后端按
   [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md) 分优先级分批收盘。原文只由
   保存写回、不改 `aimio-md` 解析语义与 `RichDoc` 往返/事务语义、不改 cpui、不引入外部渲染库、不复制
   Winc 代码等红线保持。

## 否决的备选

- **留在 app 内加目录隔离**：仍可随手引用 `preview`/cpui 与旧主题，依赖方向无强制力，重复入口和补丁
  会继续生长；所有者明确否决。
- **独立 crate 但继续依赖 cpui**：后端核心只在 app 内可用、无法独立测试与复用，等于换个目录放 UI 层。
- **一次性全量重写**：规模大且丢失 W2/W3 已验证的截图/交互/性能基线；改为分批迁移并用现有门禁守。
- **继续按案例补丁 + 多写测试**：不解决多表示、多入口、出口不统一的根因。

## 后果

- 需要新增总后端 crate `aimio-markdown` 与自有类型/端口/场景契约，先补设计再改代码；旧 `aimio-md`/
  `aimio-richtext` 作为类并入后旧 crate 名最终退役；`aimio-app` 变为薄适配与覆盖层，`md_base/`、
  `preview/` 旧排版与主题/解析纯逻辑逐步迁出并退役；工作区/编辑器等其它后端域按 03 清单分批下沉。
- 迁移期有双轨与临时重复，只在旧路径冻结范围内存在；每批须过依赖守卫、等价归一测试、全量测试、
  双路径截图/交互门禁与 200KB/1MB 性能门禁，未过不进下一批。
- 长期收益：新增语法/图片类别只需在对应域归一、渲染、排版各一处补齐，UI 出口不再分散；阅读/翻译/
  编辑/缩略图共享同一语义与几何，新增视图不再复制排版。
