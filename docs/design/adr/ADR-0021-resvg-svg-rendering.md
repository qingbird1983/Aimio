# ADR-0021：SVG 图片改用 resvg 完整解码并光栅化（修订 ADR-0004 决策 5/6 与 ADR-0020 的不引 SVG 渲染库条款）

- 状态：生效
- 日期：2026-12-23
- 关联：[ADR-0004](ADR-0004-self-built-markdown-upgrade.md) · [ADR-0020](ADR-0020-self-built-first-minimal-deps.md) ·
  [调研 31](../research/31-svg-rendering-gap.md) · [standards/02 附录 A](../standards/02-coding.md) ·
  [standards/03](../standards/03-security.md) · [Q-196 看板](../roadmap/00-roadmap.md)
- 何时读：实施/评审 Markdown 图片与 SVG 渲染、依赖与许可证登记、改动 `media::image::svg` 前。

## 背景

2026-12-23 所有者以 `briefs/222` 对比 ArcMD README 实机截图（Aimio-MD vs plinth）指出四项问题：
图片四角方点暗影、徽章显示不完整、GitRanks 贡献墙底色/头像错误、Star History 文字与线条重叠。
前一项是图片容器使用 cpui 元素 `.shadow` 的方角残影；后三项经采样 shields.io、Awesome MyGo、
GitRanks、Star History 等 SVG 并查 [调研 31](../research/31-svg-rendering-gap.md) 确认：真实徽章与图表依赖
渐变、`<image>` 内嵌位图、`clipPath`/`mask`、滤镜、`@media`/`display`、`textLength`/tspan/旋转文字等；
旧“纯色路径 + 定位文字 → cpui Painter 每帧直绘”的自研 SVG 子集（约 1.9k 行）从表达能力和渲染架构上
都承载不了，零散补丁无法根治。

首轮“自绘圆角微影”修复又把阴影铺到了透明图片下方形成灰底，被所有者否决并要求图片扁平无阴影。
同时，按 `cpui-docs` 官方文档，图片正确显示路径是 `ui.image(&Bitmap)`（扁平、无投影层），SVG 应在
后台解码成 `Bitmap` 再交官方 `image` 组件，而不是自造矢量绘制适配。

## 决策

1. **采用 `resvg 0.49` / `usvg 0.49` 在后台解码 SVG 并光栅化为 RGBA 位图**（`aimio-markdown::media::image::svg`
   模块，2× 固有尺寸、单边 4096/总像素 8M 上限；预乘转非预乘后作为 `RasterImage` 进入既有个媒体缓存与
   `SceneAsset::Raster` 路径，app 经官方 `ui.image` 显示）。支持渐变、裁剪、蒙版、滤镜、内嵌 data URL
   位图、CSS 样式与完整文本布局（tspan/`textLength`/rotate）。
2. **删除自研 SVG 子集与 app 的 `preview/svg_paint.rs`/`SceneAsset::Svg`/`ImageContent::Svg`**；直接依赖
   移除 `roxmltree`（不再作为本仓直接依赖）。安全边界：`usvg` 的 `resolve_string` 置空（不读本地文件、
   不联网），仅允许 data URL 内嵌位图；系统字体由 `fontdb` 一次性加载并回退无衬线 UI 字体。
3. **图片一律扁平显示，无阴影、无底色**（移除 cpui 元素 `.shadow` 与自绘阴影层；`visual-baseline` 图片
   规范同步改为无阴影）。圆角仍按图片容器裁剪。
4. **依赖与合规**：`resvg` 许可证 Apache-2.0 OR MIT；`licenses/resvg/` 与 `THIRD-PARTY-NOTICES.md` 登记。
   接受其带来第二套 `harfrust 0.12`/`skrifa 0.44` 字体栈与约 60 包闭包（ADR-0004 当时拒绝的成本现在低于
   继续维护错误渲染的自研子集）。
5. **仍未引入 plinth 当前 GPL-3.0 代码**（只读思路）；不掉头重写 Markdown/TeX/Mermaid/高亮等其它引擎。

## 后果

- 正：徽章 logo/渐变/圆角、GitRanks 头像/亮色主题、Star History 文本与曲线均可正确渲染；图像显示与
  cpui 官方 `ui.image` 路径一致；移除约 1.9k 行自研 SVG 解析/绘制代码。
- 负/边界：SVG 在解码时按 2× 光栅化，超大或 lightbox 3× 缩放下可能略糊；`@media (prefers-color-scheme)`
  目前按亮色（`@media` 块忽略、`.d{display:none}` 生效）；CSS `@font-face` 不加载，未知字体族回退 UI
  无衬线体；每次进程首次 SVG 解码需加载系统字体（后台线程，一次性）。
- 测试：新增 `media::image::svg` 单测（渐变 + `@media` + 本地路径拒绝）与坏 SVG 占位回归；全仓测试与
  `fmt`/`clippy`/`check-size`/`check-secrets` 通过；真实样本离线探针目测 shields/Awesome/GitRanks/
  Star History 通过，待所有者实机验收。

## 关系

- 修订 [ADR-0004](ADR-0004-self-built-markdown-upgrade.md) 决策 5（SVG 用子集自绘）与决策 6（不引 resvg）；
- 修订 [ADR-0020](ADR-0020-self-built-first-minimal-deps.md) 决策 1 中“不引 resvg”的现状依赖口径。
