# 视觉基准

渲染验收的手检基准;块级元素与排版规则沿用原 Aimio(visual-baseline)与
document_theme 飞书配色,本文件登记 M4 基础渲染的范围与已知偏差。

## 文档区排版(沿用)

- 正文 16px/行高 26;H1 26 / H2 22 / H3 20 / H4 18;正文三档宽 820/1020/全宽。
- 飞书风格配色(`document_theme.rs`):text/caption/link/link_hover/marker/border/
  divider/quote_border/quote_text/code_bg/table_head,亮暗两套。
- 链接色随界面主题(`KitTheme` 等价物:cpui `set_theme`)切换后重放。

## M4 基础渲染范围(手检清单)

- 标题 H1-H6、段落、有序/无序/任务列表、引用、分隔线;
- 行内:粗体/斜体/删除线/行内代码/链接(`rich_text`);
- 代码块:mono + tree-sitter 高亮(md/json/js/ts/python/rust/bash/sql);
- 表格:canvas 画线 + 对齐;frontmatter 元数据表;
- 本地相对路径图片(远程图片与 HTML 子集属后续阶段)。

## 已知偏差(vs 原 Aimio)

| 项 | 原版 | 本仓库 |
|---|---|---|
| 侧栏 | DWM Acrylic 毛玻璃 | 纯色 + 透明度(rail_glass 保留待 cpui) |
| 编辑器 | gpui-kit Editor(tree-sitter 高亮/行号) | textarea(mono);自定义编辑器后续 |
| 宫格卡片 | 离屏排版快照 | 文本微缩卡(离屏渲染待研究) |
| 公式/图表 | KaTeX 自绘 / pele-rs Mermaid | 后续渲染升级阶段 |
