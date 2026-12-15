# ADR-0003:Markdown 渲染升级路线——保留 markdown-rs、环节拆分与新依赖

> **已被 ADR-0004 取代(2026-12-15)**

- 状态:已被 ADR-0004 取代
- 日期:2026-12-15
- 关联:[ADR-0001](ADR-0001-cpui-replatform.md)(渲染降级项) ·
  [research/11 Markdown 渲染基线与升级参考](../research/11-markdown-rendering-baseline.md) ·
  [Phase-3 合同](../plans/phase-3-markdown-upgrade.md) · [02 app 模块分区](../../architecture/02-app-modules.md) ·
  [standards/02 附录 A 依赖准入](../standards/02-coding.md#附录-a依赖准入表)

## 背景

ADR-0001 把 KaTeX / Mermaid / HTML 白名单 / 远程图片 / tree-sitter 高亮列为已知降级,**留待渲染升级阶段**。
Phase-3 启动时所有者定稿范围 = 原版 Aimio 基线 + 体验增强(调研事实见 research/11)。
需要决策:是否更换解析/排版模型、各能力的实现来源、新依赖路线与网络归属。

## 决策

1. **解析层保留 `aimio-md` 的 markdown-rs AST 与原文偏移**,只做扩展:开启 math 构造、
   `==高亮==` 行内标记、脚注与引用定义解析。不换 pulldown-cmark、不引 plinth-markdown。
2. **渲染层渐进拆分**:`preview/` 按 [02-app-modules](../../architecture/02-app-modules.md) 目标态拆成
   块分发器 + 环节模块(code / math / mermaid / html / image / footnote);复用既有窗口化与行内 runs;
   不引 plinth-typeset、不自建整篇排版引擎、不新增 crate。
3. **代码高亮**:tree-sitter + 8 个 grammar(markdown / javascript / typescript / python / rust /
   bash / sequel / json),对齐原版;高亮 spans 按块缓存后转 cpui `rich_text`;配色用
   `document_theme` 自建亮/暗 token 表(所有者实机目测定稿)。
4. **公式**:`katex-rs` + `quick-xml` 解析,移植原版 math 模块(含 quiet-md 的 katex.css 布局引擎)
   到 cpui 自绘(文本 / 边框 / 路径);随包 20 个 KaTeX 字体,实施前核对上游许可并随资产保留声明。
   失败回退:块级显示源码、行内回退原文。
5. **Mermaid 与 SVG/图片**:迁入原版 vendored `pele-rs 0.6`(13 类图 → SVG),用 `resvg` 栅格化为位图
   (`Bitmap::from_rgba`),后台线程 + 内容/宽度/明暗缓存;本地 SVG 图片复用 resvg,GIF 用 `gif` 解码首帧。
6. **远程图片**:下载放 `aimio-update`(复用 ureq 与代理检测),磁盘缓存 + 上限 + 原子写;
   `aimio-app` 只消费位图。网络红线不变(网络只在 translate/update)。
7. **体验增强**(原版没有,所有者本轮批准):代码块行号 / 复制 / 折行↔横滚(按块会话内记忆,
   不改配置 schema)、表格宽表横滚 + 单元格富文本、图片遮罩 lightbox、`==高亮==`。
8. **依赖与许可纪律**:新依赖先登记 standards/02 附录 A;plinth 不复制代码(仅参考);
   原版自家代码可迁入;pele-rs / KaTeX 字体保留许可声明;Winc 仍只读。

## 后果

- 新增依赖:tree-sitter 家族、katex-rs、quick-xml、pele-rs(源码入仓)、resvg、gif;构建体量与
  供应链面增大(满足 ADR 门槛:新依赖 + 跨阶段影响)。
- 性能纪律:公式 / 图表 / 远程图片走后台线程或内容哈希缓存;长文档 16.7ms 帧预算与既有窗口化不回归。
- 不做:编辑器行号与语法高亮(记 backlog);不改配置 schema;不新增 crate;
  不引入 plinth-typeset 或替换解析库。
