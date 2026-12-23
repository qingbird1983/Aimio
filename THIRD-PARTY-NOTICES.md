# Third-Party Notices

本项目包含或计划适配以下第三方组件；完整许可证文本随仓库保存。除下列条目外，仓库内代码为项目自有。

## plinth（Apache-2.0）

- 来源：https://github.com/DEEIX-AI/plinth （2026-12-15 快照）
- 许可：Apache License 2.0。完整 LICENSE 与 NOTICE 见 `licenses/plinth/`。
- 使用方式：Phase-3 W1 已复制/裁剪适配其 `plinth-syntax` 词法高亮到
  `crates/aimio-app/src/preview/highlight/`（每个文件保留来源与许可文件头；剥离 plinth-core/ropey）；
  W2 已适配 `plinth-markdown` 的 math 解析器与 `plinth-typeset` 的 math 盒子布局到
  `crates/aimio-app/src/preview/math/{tex,layout}/`（保留来源/许可文件头；替换为 cpui 度量、
  绘制项与 KaTeX 字体栈）；W3 已适配 `plinth-markdown` 的 mermaid 解析器（裁剪为 flowchart/
  sequenceDiagram/pie）到 `crates/aimio-app/src/preview/mermaid/parse/`（保留来源/许可文件头），
  布局参考 `plinth-typeset` diagram 思路自研为 cpui 绘制项；按 Apache-2.0 保留版权、许可证与
  来源说明。
- NOTICE 中的上溯归属（Winc、Quiet MD）随 `licenses/plinth/NOTICE` 一并保留。

## KaTeX 字体（SIL OFL 1.1）

- 来源：KaTeX（Khan Academy 等）；字体文件与 `OFL.txt` 位于 `crates/aimio-app/assets/fonts/katex/`。
- 许可：SIL Open Font License 1.1。完整文本见 `crates/aimio-app/assets/fonts/katex/OFL.txt`。
- 保留字体名：KaTeX_Main, KaTeX_Math, KaTeX_AMS, KaTeX_Size1 等（以 OFL.txt 为准）。

## cpui（Apache-2.0）

- 来源：https://github.com/DEEIX-AI/cpui，`v0.4.3`（commit `1ae45c625a4f63c00e7c4814a406711393dda7bc`，2026-12-21）。
- 许可：Apache License 2.0。完整 `LICENSE` / `NOTICE` / `TRADEMARKS.md` 见 `third_party/cpui/`。
- 使用方式：`third_party/cpui/` 内固定快照（四个 crate：`cpui` / `cpui-icons` / `cpui-render` / `cpui-test`），
  上游 0.4.3 原样、0 本地源码补丁；来源、快照形态与同步方式见
  `third_party/cpui/AIMIO-MD-SNAPSHOT.md`（决策见 ADR-0007）。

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
- **ArcMD**（MIT，https://github.com/Ciao1019/ArcMD）：仅参考阅读区排版规格与布局思路，未复制其 Go 代码。
