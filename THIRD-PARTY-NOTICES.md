# Third-Party Notices

本项目包含或计划适配以下第三方组件；完整许可证文本随仓库保存。除下列条目外，仓库内代码为项目自有。

## plinth（Apache-2.0，仅限历史快照；新版已改 GPL）

- 来源：https://github.com/DEEIX-AI/plinth （2026-12-15 快照）
- 许可：Apache License 2.0。完整 LICENSE 与 NOTICE 见 `licenses/plinth/`。
  **上游 2026-12 起新版本已改为 GPL-3.0-or-later**（其 NOTICE 载明 v0.0.8 源码仍按 Apache-2.0
  保留原条款）：本节声明仅覆盖上述历史快照的既有复制，**此后不得再从 plinth 新版复制任何代码**，
  新版一律按「仅作参考、未复制代码」对待（见下节）。
- 使用方式：Phase-3 W1 已复制/裁剪适配其 `plinth-syntax` 词法高亮到
  `crates/aimio-app/src/preview/highlight/`（每个文件保留来源与许可文件头；剥离 plinth-core/ropey）；
  W2 已适配 `plinth-markdown` 的 math 解析器与 `plinth-typeset` 的 math 盒子布局到
  `crates/aimio-app/src/preview/math/{tex,layout}/`（保留来源/许可文件头；替换为 cpui 度量、
  绘制项与 KaTeX 字体栈）；W3 已适配 `plinth-markdown` 的 mermaid 解析器（裁剪为 flowchart/
  sequenceDiagram/pie）到 `crates/aimio-app/src/preview/mermaid/parse/`（保留来源与许可文件头），
  布局参考 `plinth-typeset` diagram 思路自研为 cpui 绘制项；按 Apache-2.0 保留版权、许可证与
  来源说明。
- NOTICE 中的上溯归属（Winc、Quiet MD）随 `licenses/plinth/NOTICE` 一并保留。

## KaTeX 字体（SIL OFL 1.1）

- 来源：KaTeX（Khan Academy 等）；字体文件与 `OFL.txt` 位于 `crates/aimio-app/assets/fonts/katex/`。
- 许可：SIL Open Font License 1.1。完整文本见 `crates/aimio-app/assets/fonts/katex/OFL.txt`。
- 保留字体名：KaTeX_Main, KaTeX_Math, KaTeX_AMS, KaTeX_Size1 等（以 OFL.txt 为准）。

## cpui（Apache-2.0）

- 来源：https://github.com/DEEIX-AI/cpui，`v0.5.0`（commit `9da2ac3e45f42eed85f79c1810d9879eb6d89a01`，2026-12-31）。
- 许可：Apache License 2.0。完整 `LICENSE` / `NOTICE` / `TRADEMARKS.md` 见 `third_party/cpui/`。
- 使用方式：`third_party/cpui/` 内固定快照（四个 crate：`cpui` / `cpui-icons` / `cpui-render` / `cpui-test`），
  上游 0.5.0 原样 + 2 组可复核的本地源码补丁（焦点环宽度 ADR-0022、运行时换字体 Q-225-B，共 12 文件）；
  来源、快照形态、补丁表与同步方式见 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`（决策见 ADR-0007）。

## resvg / usvg（Apache-2.0 OR MIT）

- 来源：https://github.com/linebender/resvg ，`resvg 0.49.0` / `usvg 0.49.0`（crates.io）。
- 许可：Apache-2.0 OR MIT；完整文本见 `licenses/resvg/`（LICENSE-APACHE / LICENSE-MIT）。
- 使用方式：`crates/aimio-markdown/src/media/image/svg/` 在后台把 SVG 解码并光栅化为 RGBA 位图，
  作为普通图片交给 cpui `ui.image` 显示（ADR-0021 / Q-196）；未修改其源码。

## crates.io 依赖

- `gif` 0.14（MIT OR Apache-2.0）— GIF 首帧解码。
- `resvg` 0.49（Apache-2.0 OR MIT）— SVG 图片完整解码（替代旧自研子集与 `roxmltree` 直接依赖）。
- `rfd` 0.15.4（MIT）— 应用层系统文件对话框（打开/另存/选文件夹；ADR-0012）。源码与许可证见 crates.io 包。仅 Windows 目标启用，`default-features = false`。
- 其余既有依赖见 `Cargo.lock` 与 `docs/design/standards/02-coding.md` 附录 A。

## 仅作参考、未复制代码

- **Winc**（GPL-3.0-or-later，https://github.com/DEEIX-AI/Winc）：只读参考架构与思路，**禁止复制、翻译或
  结构性照搬其代码**（`docs/design/standards/03-security.md`）。
- **plinth 新版**（2026-12 起 GPL-3.0-or-later，https://github.com/DEEIX-AI/plinth）：与 Winc 同级，
  只读参考机制与思路，**禁止复制任何代码**；其打包的 MingCute Icons v1.60 UI 图标资产为独立
  Apache-2.0 许可（MingCute Design 版权），如采用需保留其 Apache-2.0 声明（plinth 自创的 22 个
  图标随 plinth 仓库许可，不可取用）。
- **ArcMD**（MIT，https://github.com/Ciao1019/ArcMD）：仅参考阅读区排版规格与布局思路，未复制其 Go 代码。
