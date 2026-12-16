# Phase-7 W0：卡片矢量缩略可行性验证与排版尺寸审计

- 状态：定稿（2026-12-16）
- 关联：[Phase-7 方案](../../plans/phase-7-gallery-vector-thumbnails.md) ·
  [ADR-0009](../../adr/ADR-0009-gallery-vector-thumbnails.md) ·
  [gallery-cards.md](../../ui/gallery-cards.md)
- 何时读：改宫格缩略渲染、阅读排版规格或给渲染环节增加新固定尺寸时

## 1. 技术验证结论

- **同管线可行**：`Typography::scaled(scale)` 把内容规格与页面框同乘任意浮点缩放系数；
  正文渲染函数（`render_document` + 各块）只消费 `ReadingStyle`/`Typography`，可直接在卡片纸内
  的缩略容器（宽 = 缩略区宽，`s = 缩略区宽 / (正文列宽 + 2×页边距)`）运行。
- **首屏裁剪**：初版复用 `render_document`/`BlockWindow` 回填块高；实机反馈长文档卡顿后定位
  根因——缩略容器 `overflow_hidden` 使块包装的响应矩形恒为 0（P-024），高度表全被写成 1px，
  计划区间逐帧扩大直至把整篇文档逐块渲染。修正为专用 `preview/md_thumb.rs::render_thumbnail`：**不回填
  高度表**，按缩放后正文宽度估算每块行数，仅声明页首约 1.35 屏顶层块；不依赖响应矩形。长文档
  只读取/解析前 64KiB 前缀（`parse_document` 按 UTF-8 边界截断，非法字节仍走占位卡）。
- **卡内叠层可行**：纸张/阴影仍由 canvas 自绘；缩略正文以绝对定位元素树叠在缩略区
  （`overflow_hidden` + 容器 `disabled(true)`，圆角由纸面几何保证；文件夹前纸只显示口袋上缘
  `0.49h + lean` 以上的可见条带）。
- **极小字号**：标准列宽 820（页面宽 868）缩到约 208px 宽时 `s ≈ 0.24`，正文约 3.84px、
  H1 约 8.2px；`shot` 亮/暗样张可辨标题层级、代码高亮、表格与列表；无回退字体异常。
- **性能**（`cargo run --release -p aimio-app --example perf_gallery -- <dir> --cold`，
  1400×900，稳态 40 帧；2026-12-16 实机反馈修正后复测）：

  | 样本 | cold 首 10 帧 | 稳态 p50 | p95 | max |
  |---|---|---|---|---|
  | 13 张普通文档卡 + 文件夹卡（w0-bench） | 2.4~2.8 ms | 2.5 ms | 2.5 ms | 2.6 ms |
  | 12 张 205KB 长文档卡（w0-big，修正前 112 ms/帧） | 3.1~3.4 ms | 3.1 ms | 3.2 ms | 3.4 ms |

  低于 16.7 ms 帧预算，无需退回位图；解析前缀 64KiB + 路径/mtime 内存 LRU（128 篇）+
  仅可见卡片不超 1.35 屏块；转场快照复用实时 `ThumbState`（线程内借用）并只画视口内行。

## 2. 硬编码尺寸审计清单与处置

审计范围：`crates/aimio-app/src/preview/` 全部渲染环节（排除 `typography.rs`/测试）。
默认 `z = colors.typo.body.size / 16`；仅缩略静态模式（`ReadingStyle.still`）消费的额外口径另注。

| 环节 | 固定值发现 | 处置 |
|---|---|---|
| `md_inline.rs` | 行内码底 `bg_radius 4 / pad_x 4`；`==高亮==` 圆角 2；kbd 圆角 4.5 / pad_x 3.5 | 全部 × z（亮/高亮/键帽随字号比例） |
| `md_extra.rs` | frontmatter 行 gap 4、元数据 gap 2 / 列 gap 8 | × z；缩略静态只显示摘要行（不声明界面按钮） |
| `footnote.rs` | 脚注定义行 gap 6 | × z |
| `html/mod.rs` | HTML 块/段落 gap 6、图片流 gap 8、换行块高 4、kbd 圆角 4.5 / pad_x 3.5 | × z |
| `md_image/mod.rs` | 图片/占位 gap 2/4/6/8、pad 8、圆角 8、阴影 10/2；缩略中图片自然尺寸未随排版缩小 | 间距/圆角/阴影 × z；缩略静态下图片自然尺寸与 HTML px 宽度规格 × z，SVG 绘制比例含 z；占位图标缩略时 × z |
| `mermaid/mod.rs` | 失败/解析回退块 gap 6 | × z（图内布局走 `DiagramSpec` 已随 z） |
| `code.rs` | 卡片阴影 blur 8 / offset 1.5；卡片边框与内缘 1px | 阴影 × z；1px 边框按设计保持固定 |
| `table.rs` | 规格全走 `TableSpec`；边框 1px；复制胶囊为交互控件 | 缩略静态 `hovered=false`（不出现复制胶囊）；1px 边框固定 |
| 公式（`math/*`） | 字号/线宽/留白由 `MathSpec` 与字号比例驱动 | 已比例化；行内公式画布缩略静态禁命中 |
| SVG（`md_image/svg`） | 绘制按图像缩放系数；文本按 `size * scale` | 随图片 `scale` 含 z 同缩 |
| 段落/标题/列表/引用/分隔线/表格/代码卡/公式块 | 走 `Typography`/`CodeSpec`/`TableSpec`/`MathSpec`/`DiagramSpec` | 已比例化（`scaled` 覆盖全部字段） |
| 保留固定 | 1px 边框、`Font` 最小栅格提示、`SVG viewBox` 内部坐标、主题色 | 设计上不随缩略缩放 |

## 3. 原型样张（AI 自检，不入库）

- `tmp/shots/phase7-w0-gallery-light.png` / `-dark.png`：文档卡 + 文件夹卡（亮/暗）。
- `tmp/shots/phase7-final-light.png` / `-dark.png`：13 文档 + 文件夹多卡稳态。
- `tmp/shots/phase7-w2-placeholder.png`：空/不可读文档的固定样式占位卡。
- `tmp/shots/phase7-w2-large.png`：`+reading-large` 偏好下缩略跟随重排。

## 4. 结论

W0 通过：同管线矢量缩略技术路线成立，性能在预算内，进入 W1~W2 接入；极小字号观感与
硬编码清单随本文件定稿，后续新块若新增固定 px 必须走 `Typography`/`z`。

**实机反馈修正（2026-12-16）**：缩略渲染不再走 `BlockWindow`（避免 P-024 响应矩形归零的
测量陷阱，也去掉每帧全量块前缀和）；`render_thumbnail` 按估算直接截断首屏块。文首一级标题
在缩略中跳过（卡片/B 前纸已用文件名作标题，避免两层重复；内容从第二个顶层块起显示）。实测
12 篇 205KB 长文档稳态从 112 ms/帧降到 3.1 ms/帧，冷启动首帧 3.4 ms。
