# Phase-18 设计 01：现状依赖与 plinth Apache-2.0 快照适配代码保留

- 状态：定稿（2026-12-23 所有者定稿：保留现状依赖与旧快照适配代码，不重写/不换库；
  后续引擎完善在现有适配代码基础上进行）
- 日期：2026-12-23
- 关联：[Phase-18 合同](../../plans/phase-18-backend-core-portability.md) ·
  [设计 00 内核下沉与可移植契约](00-core-extraction-and-portability.md) ·
  [设计 02 CLI 与 Agent 铺垫](02-core-cli-and-agent-groundwork.md) ·
  [调研 29](../../research/29-core-boundary-dependency-audit.md) ·
  [调研 30](../../research/30-plinth-markdown-research.md) ·
  [ADR-0004](../../adr/ADR-0004-self-built-markdown-upgrade.md) ·
  [ADR-0008](../../adr/ADR-0008-i18n-crate-aligned-with-winc-plinth.md) ·
  [ADR-0020](../../adr/ADR-0020-self-built-first-minimal-deps.md) · [standards/02](../../standards/02-coding.md) ·
  [standards/03](../../standards/03-security.md)
- 何时读：实施/评审本阶段依赖与 plinth 适配代码处置、后续引擎完善前。

## 1. 最终口径（2026-12-23 所有者确认）

1. **依赖保持现状**：不换 `markdown 1.0`，不自研 CommonMark/GFM 解析器；不删除 `gif`/`roxmltree`/
   `fluent-*`/`sha2`/`trash`/`unicode-segmentation` 等必要依赖；不设"依赖数量最少"目标。
2. **保留 plinth 旧快照适配代码**：本仓现有高亮/公式/Mermaid 适配来自 2026-12-15 的 Apache-2.0 快照
   （上游自 v0.1.0 / 2026-12-20 起改 GPL-3.0-or-later；v0.0.8 及更早仍为 Apache-2.0）。旧快照代码
   **可以继续保留并在其上改进**；保留 `licenses/plinth/`、文件头、`THIRD-PARTY-NOTICES.md`。
3. **当前 GPL-3.0 上游只学思路**：不得从当前 plinth 仓库复制/翻译/结构性照搬新代码/补丁；后续完善
   写在我们自己的 Apache-2.0 适配文件里，或按公开规范自行实现。
4. **自研/重写不再是本轮目标**：前期"clean-room 重写三引擎/去依赖/换 `pulldown-cmark`"的规划取消。
   本轮（Phase-18）只做**全量下沉 + UI 无关核心 + CLI 化/Agent 铺垫**；引擎完善（覆盖/观感）作为
   后续可排期项，在现有适配代码上改（见 §3）。

## 2. 依赖与来源决策矩阵（保留现状）

| 项 | 现状 | 决策 | 说明 |
|---|---|---|---|
| `markdown 1.0`（markdown-rs） | `parse` 解析库 + mdast 转换 | **保留现状** | 不自研 CommonMark/GFM、不换 `pulldown-cmark`；`catch_unwind` 兜底与深树处理保留 |
| `gif` 0.14 | GIF 帧解码 | **保留** | 通用编解码依赖；不做自研 GIF |
| `roxmltree` 0.20 | SVG XML 解析 | **保留** | 纯 Rust 小库；SVG 语义/渲染自研部分继续保留 |
| `fluent-bundle`/`unic-langid`/`sys-locale`（dev `fluent-syntax`） | `aimio-i18n` | **保留** | 保留 ADR-0008 与 `.ftl` 规范；不自研 Fluent 子集 |
| `sha2` 0.10 | `Sha256` | **保留** | RustCrypto 标准实现 |
| `trash` 5 | 系统回收站 | **保留** | 不迁 Win32 FFI；跨平台回收站语义保留 |
| `unicode-segmentation` + `icu_segmenter` | 字素/断行 | **保留** | 与 cpui 同版本线 |
| `serde`/`serde_json` | 配置/缓存 JSON | **保留** | schema/derive |
| `ureq` 3.5 | 唯一 HTTP（SSE/代理） | **保留** | TLS/代理不自研；网络红线不变 |
| `rfd` 0.15.4 | 系统文件对话框 | **保留** | 平台 UI 适配（ADR-0012） |
| `cpui`/`cpui-icons`（dev `cpui-render`/`cpui-test`） | UI 框架/图标/离屏 | **保留** | 固定快照（ADR-0001/0007） |
| `winresource` 0.1 | exe 资源（build-dep） | **保留** | Windows 构建资源 |
| plinth 高亮适配（`render/highlight/**`，14 文件 / 3,987 行） | 旧 Apache-2.0 快照 adapted | **保留；后续在本地文件上改进** | 保留文件头/许可；不拉取 GPL 上游新代码 |
| plinth 公式适配（`media::math/{tex,layout}`，8 文件 / 2,931 行） | 旧快照 adapted | **保留；后续在本地文件上改进** | 同上；当前覆盖为 TeX 子集 |
| plinth Mermaid 解析/布局适配（旧快照相关文件） | 旧快照 adapted（`parse/{mod,flow,sequence}`、`layout` 等；`class/state/er` 与部分图算法为自研） | **保留；后续在本地文件上改进** | 当前覆盖与观感问题继续作为后续改进项，不重写 |

- 原 Phase-19 重写/去依赖计划（高亮/公式/Mermaid clean-room、Markdown 解析器自研、去 GIF/XML/Fluent/
  SHA/回收站、换 `pulldown-cmark`）**全部取消**；相关文件保留为后续"引擎完善"规划（见 Phase-19 合同修订）。

## 3. 后续引擎完善（非本轮强制，基于现有适配代码）

> 目标保持不变：提高 Mermaid 覆盖与观感、公式/高亮质量；方式改为在现有 Apache-2.0 适配代码上修改，
> 不自研底层、不换依赖、不引入 GPL 上游代码。按所有者排期立项，不阻塞 Phase-18。

- **Mermaid（最高优先）**：在现有解析/布局文件上补覆盖（flowchart 子图/样式、sequence 帧/激活、
  class/state(复合)/ER/饼图等，按需扩图）与 `DiagramTheme` 视觉 token；可参考调研 30 的高层思路
  （共享分层图内核、子图边框点/局部坐标、正交路由轨道间距等）自行改本地代码；L2 走查验收。
- **公式**：在现有 TeX 解析/布局上扩命令/环境覆盖、错误呈现、度量与缓存优化；保持 `VectorAsset`
  输出与 `TextEngine` 端口。
- **高亮**：在现有 `LangSpec`/词法器/语言表上扩语言（参考 68 种覆盖面路线）与规则修正；保持公开 API。
- **测试护栏**：沿用现有回归，补真实文档语料与极端结构无 panic、几何断言与截图走查（见设计 00/02）。

## 4. 许可与合规（保留旧快照代码的前提）

- 保留 `licenses/plinth/LICENSE`、`NOTICE`、`THIRD-PARTY-NOTICES.md` 的 plinth 段与各适配文件头；
  Apache-2.0 要求保留版权/许可/来源说明，修改文件不删除声明（可在文件头补"本仓修改"说明）。
- **禁止**把当前 GPL-3.0-or-later 上游的代码/补丁复制、翻译或结构性照搬进本仓；只可阅读高层思路。
- 后续对本地适配文件的修改属于 Apache-2.0 的衍生修改，继续按 Apache-2.0 分发；如新增独立自研文件
  可独立声明，但不得夹带 GPL 上游内容。
- 代码来源审查：新增/修改文件头与本仓许可证记录一致；`scripts/check-secrets`、`THIRD-PARTY-NOTICES.md`
  与 `dep` 清单同步。

## 5. 与本阶段（Phase-18）的关系

- Phase-18 **不再包含**引擎重写/依赖替换/许可清理以外的自研任务；唯一强制交付是：
  1. 把 app 中所有 UI 无关纯逻辑全量下沉后端（设计 00，含公式/Mermaid/图片/脚注/几何/缓存/调色板等）；
  2. 核心自有类型 + 最小端口，零 `cpui`/`aimio-app`，可换任意 UI 栈；
  3. 下沉后的 MD 后端核心 CLI 化、机器可读、Agent 铺垫文档（设计 02）。
- 引擎完善（§3）与 Agent 接入本身不阻塞本阶段验收；本阶段先保证代码归属、类型边界与 CLI 契约到位。
