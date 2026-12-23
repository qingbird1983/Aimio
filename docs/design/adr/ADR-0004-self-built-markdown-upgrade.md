# ADR-0004:Markdown 能力升级改走自研/适配路线(取代 ADR-0003 的依赖路线)

> **2026-12-23 修订：决策 5/6 的“SVG 用子集自绘、不引 resvg”部分已被 [ADR-0021](ADR-0021-resvg-svg-rendering.md) 取代。**

- 状态:生效
- 日期:2026-12-15
- 关联:取代 [ADR-0003](ADR-0003-markdown-rendering-upgrade.md) ·
  [research/12 ArcMD 与 cpui 渲染适配评估](../research/12-ArcMD与cpui渲染适配评估.md) ·
  [Phase-3 合同](../plans/phase-3-markdown-upgrade.md) · [standards/02 附录 A](../standards/02-coding.md) ·
  [standards/03](../standards/03-security.md) · [02 app 模块分区](../../architecture/02-app-modules.md)

## 背景

ADR-0003 的路线是「保留 markdown-rs AST + preview 环节拆分 + 对齐原版引入
tree-sitter 8 语言 / katex-rs+quick-xml / vendored pele-rs / resvg」。所有者 2026-12-15
重新定调:**项目定位与原版 UI 设计已复刻完成,功能加强不必跟原版走;不想引入过多依赖,
优先参考 ArcMD 的自研思路、Winc(cpui 原生来源,技术安全基准)与 plinth(cpui 同类 CPU 渲染经验)。**

调研(research/12)确认:原版的 tree-sitter 与 resvg/usvg 实际由 GPUI 框架带入,原版 exe 61.6MB/
lock 899 包;本仓 cpui 已有 harfrust 0.16.2/skrifa 0.50/zeno 的 shaping 与 `FontSystem` 测量、
`canvas` 文本/`Path`/`stroke_path`、`Bitmap::from_rgba`、`FontSet` 自定义字体;resvg 0.49 却依赖
harfrust 0.12/skrifa 0.44 并带约 70 包闭包,会把第二套字体 shaping 栈编进产物;pele-rs 是约 9.9 万行
vendored 源码。Winc 用 cpui-render 0.3 + 自研 winc-syntax/typeset/preview,无 tree-sitter/katex/
resvg;plinth(Apache-2.0)有完整的自研高亮/公式/图表可适配(其 `plinth-cpui` 是自建 CPU UI 层,
不是 cpui crate);ArcMD 证明好排版来自视觉规格 + 自研块级排版 + 成熟文字整形后端。

## 决策

1. **保留 ADR-0003 第 1、2 条**:`aimio-md` 继续用 markdown-rs AST 与原文偏移(只做 math/
   `==高亮==`/脚注与引用解析扩展);`preview/` 按 02-app-modules 目标态拆块分发器 + 环节模块,
   环节以「源码 → spans / 布局项 / 绘制指令 / 位图」为稳定接口;不引 plinth-typeset 模型、不增 crate。
2. **代码高亮自研**:从 `plinth-syntax`(Apache-2.0)复制/裁剪适配静态规则词法高亮(Rust,行首状态
   缓存,常用语言含原版 8 种);不引 tree-sitter 家族与 C grammar。
3. **公式自研 TeX 子集**:参考/适配 plinth 的 math 解析与盒子布局,直接输出 cpui `canvas` 绘制;
   随包 KaTeX 字体(SIL OFL 1.1,保留 OFL 文本);子集外命令回退源码/原文;不引 katex-rs/quick-xml。
4. **Mermaid 自研高频子集**:先 flowchart + sequence(可选 pie),参考/适配 plinth diagram 布局算法,
   直接画在 cpui canvas;不引 pele-rs / resvg;子集外回退源码 + 错误原因。
5. **图片/远程**:本地 png/jpeg/webp 用 cpui 已有解码;GIF 首帧引 `gif`;SVG 用 `roxmltree` 解析
   + cpui canvas 基础元素子集自绘,子集外回退占位;远程图片继续走 `aimio-update` 的 ureq + 代理 +
   磁盘缓存,不引 resvg/image 大包。
6. **只引必须的成熟小库**:新增依赖仅 `gif`、`roxmltree`(先登记 standards/02 附录 A);不新增 crate;
   不改配置 schema;网络红线不变(只在 translate/update)。
7. **排版规格对齐 ArcMD/Quiet.md**:`document_theme` 收敛为单一排版规格表(字号/行高/标题间距/
   首 H1/表格/代码卡片/引用/列表/列宽页边距等),由所有者目测定稿;所有块级样式与交互自持可改。
8. **许可纪律**(standards/03):Winc(GPL-3.0)只读思路,**不复制/不翻译/不结构性照搬**;
   plinth(Apache-2.0)复制适配保留版权/许可证/来源说明;ArcMD 只参考规格与思路;KaTeX 字体
   SIL OFL 1.1 随包保留声明;原版自家代码可迁入。

## 后果

- 仓内自有渲染代码增加(高亮约 8k 行可裁剪、公式约 2~3k、图表子集约 2~4k、SVG 子集约 1k,
  另有排版/表格/HTML 等);大部分可由 plinth Apache-2.0 适配,块与实现完全可改。
- 新增外部包约 4~5 个(`gif` 3 + `roxmltree` 1~2),无 C grammar、无第二套 shaping 栈、
  二进制增量小(仅字体资源),启动/构建保持轻量;全走 cpui 自身 shaping/glyph 缓存。
- 接受的功能边界:TeX/Mermaid/SVG 为常用子集,子集外回退源码/占位;后续按 backlog 扩展。
- 性能纪律不变:内容哈希缓存 + 后台线程 + `ui.waker()`,长文档 16.7ms 预算与既有窗口化不回归;
  新增块在 immediate-mode 下的 runs/绘制成本由基准与所有者目测验收。
- 全部 W0~W5 在本轮完成,不以砍项/顺延作为减负方案。
