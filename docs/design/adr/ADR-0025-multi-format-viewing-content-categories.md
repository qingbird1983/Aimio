# ADR-0025 多格式查看按类别建模与只读查看器分派

- 状态：生效
- 日期：2026-12-28
- 关联：[ADR-0016](ADR-0016-ui-only-app-backend-core.md) · [ADR-0017](ADR-0017-editor-display-uses-base.md) · [ADR-0021](ADR-0021-resvg-svg-rendering.md) · [Phase-28 方案](../plans/phase-28-multi-format-viewing.md) · [设计稿](../specs/phase-28/00-multi-format-viewing.md)

## 背景

Q-156 已为设置 › 显示与可见树预留 `ContentFormat`（仅 `Md`），Q-156 验收确认多格式落地时改为弹窗分类列表
（文档类/代码类/图片类）。`scan`/`dir_view`/`filter`/`gallery`/`open_document` 全部以 Markdown 为假设。
2026-12-28 所有者确认 Phase-28 首轮开放文本类与图片类（PDF 下一轮），文本/代码只读、图片缩略图卡 +
文本占位卡、新格式默认不勾。需要定格式模型与文档分派，供后续格式（含 PDF）沿用。

## 决定

1. **格式按类别建模**：`ContentFormat = { Md, Txt, Code, Image }`（配置值小写），每类对应一组扩展名与
   三个显示分组 `FormatCategory::{Document(类: Md,Txt), Code, Image}`。扩展名表与 `of_path` 是唯一真源，
   放 `aimio-config::display`；`scan`/`dir_view`/`filter`/`quick_open` 用它收「已开放格式」，未开放格式
   （bmp/ico/avif/tiff/heic 等未支持解码的图片、音视频、压缩包）不扫描不显示不列设置。
   `file_kind` 只管图标分类，不决定可显示性。后续 `Pdf` 作为新类别变体加入，不另起模型。
2. **默认显示只勾 `.md`**：`AVAILABLE` 列全部可选项，`DEFAULT_DISPLAY = [Md]`；全新与老配置都只默认勾
   Markdown，新开放格式须用户到设置勾选；不升配置版本（宽容读取跳过未知值）。
3. **非 Markdown 一律只读查看器**：`DocumentKind = { Markdown, Text, Image }` 由格式派生；Markdown 走
   现有四态文档管线（RichDoc/编辑/翻译/双栏/源码，不改）；Text/Image 进入只读查看器页，不 dirty、
   不可保存/翻译/双栏/编辑，菜单/快捷键/大纲/状态栏按只读谓词门控。本轮不做任何非 md 写回或编辑。
4. **复用现有后端，不新建 crate、不新增第三方依赖**：文本查看器复用 `aimio-editor` 的只读模型、软折行、
   `render::highlight` 高亮与查找（源码编辑器 `readonly` 路径已有）；图片查看器复用
   `aimio-markdown::media::image` 解码/GIF/SVG 与 lightbox 的适应/缩放/平移先例；文本/图片读取上限、
   文档类型分派与几何纯函数归后端（`aimio-workspace`/`aimio-markdown`），app 只做 UI 与编排。
5. **图片卡缩略图、文本/代码占位卡**：图片缩略独立于 md 矢量微缩管线（后台按卡尺寸解码）；文本/代码/
   后续 PDF 用类型占位卡；文件夹「项数」按所选格式计数，纸源仍只取 `.md`。
6. **PDF 顺延**：下一轮独立评估（系统 `Windows.Data.Pdf` 渲染需引入 `windows` 依赖，属资源/依赖决策，
   本轮不预建枚举值）。

## 备选与否决

- 按单个扩展名建模/勾选：设置列表数十项且配置值爆炸 → 否决，按类别。
- 新建 `aimio-viewer` crate / 另造文本渲染器：与既有 `aimio-editor`/图片引擎重复且违反最小依赖 → 否决。
- 非 md 可编辑保存：需脏状态、撤销、保存确认与编码策略，本轮只读 → 否决，需要时另立项。
- 首轮即纳入 PDF：新增系统渲染依赖与渲染线程模型，工期与风险过大 → 顺延。
- 新格式默认勾选：升级后资料库突然混入图片/代码文件 → 否决。

## 后果

- `ContentFormat`/`SectionDisplay::default`/`scan`/`dir_view`/`filter`/`gallery`/`quick_open`/对话框过滤
  按多格式扩展；`dir_view` 节点版本升 5（旧目录缓存自动重读）。
- app 增加只读查看器页与 `viewer` 会话状态；更多菜单/快捷键/状态栏/标题栏按只读谓词收口。
- 设置 › 显示改为按钮 + 弹窗分类勾选；`docs/design/ui/pages.md` 新增文本/图片查看器页条目。
- 后续扩展：新增格式只加 `ContentFormat` 变体 + 分派；PDF 另立 ADR/评估。
