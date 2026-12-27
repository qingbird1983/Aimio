# Phase-6 阶段进度报告

- 日期：2026-12-16（所有者实机验收全部通过，A1~A8 passed）
- 本阶段目标（一句话）：把 Markdown 预览从「初步可用」升级到 ArcMD 纸面排版的「美观好用」，补齐
  backlog 中全部渲染/交互待办与阅读字号/行距/列宽偏好，并扩展 SVG / Mermaid / LaTeX 渲染子集。
- 合同：[phase-6-markdown-polish.md](../../plans/phase-6-markdown-polish.md)

## 完成了什么

### W0 地基与规格定稿

- 设计稿 [00-w0-foundation.md](00-w0-foundation.md) 所有者 grilling 两轮确认（C1=A 内容全按
  `z=字号/16` 等比缩放且页面框固定；C2=A 图注正文规格居中；其余目标值/色板全部采纳并保留语法
  高亮 21 token、Mermaid 配色、`==高亮==` 底色、自研表格智能列宽）。
- 排版比例化：`Typography::from_reading` + `ReadingStyle`（颜色 + 按偏好推导排版），全部渲染环节与
  译文预览（`translate_view` / `RowWindow` / `estimate_row`）同源消费；默认零漂移。
- 配置升 v7：`reading_font_size`（12–28）、`reading_line_height`（1.2–2.2，默认 1.625）、
  `BodyWidth::Narrow`（680）；迁移 6→7、越界收敛、单测。
- 文档修订：`visual-baseline.md` 换 ArcMD 纸面基准并记逆转变更；样本与 shot 基准补齐。

### W1 ArcMD 排版精修

- `typography.rs`/`document_theme.rs` 基线换 ArcMD 纸面与派生色；标题 400 / 粗体 600 / 表头 500、
  链接 Accent、行内码 0.875em/圆角 4、高亮圆角 2、引用 Caption、已完成任务 `task_done`+删除线、
  分隔线 25z、页尾 140、图片圆角/阴影/题注、表格派生色、公式 19.36/行内 1.1em、Mermaid 留白。
- `code.rs` 重写为 ArcMD 静态阅读态卡片（圆角 12z、阴影、卡头底色+分隔线+内缘高光、语言 pill 常显、
  复制/折行 pill 保留 Button 语义、行号锚点 38/代码左 56/右 18/底 14；回退卡片按 raw 口径）。
- cpui 本地补丁（ADR-0007）：run 级字号比例/基线偏移/背景圆角/pad/边框 + Button 胶囊覆写。
- 返工：代码卡外框被卡头底色覆盖 → 顶层 absolute 叠画外框/内缘高光 + 边框像素回归（`a06a5ef`）。
- 实施稿 [01-w1-typography.md](01-w1-typography.md)。

### W2 排版偏好设置 UI

- 设置 › 外观 › 文档：正文字号滑杆（12–28）、行距滑杆（1.2–2.2，步进 0.1，默认 1.625 不被吸附）、
  正文宽度四档（窄 680/标准 820/较宽 1040/全宽）；仅 `slider.changed()` 写回配置并落盘。
- 顶栏「更多」页宽同步四档；中英 `.ftl` 文案；cpui `Slider::label` accessible name 补丁。
- 离屏 `+translation`/`+both` 修正为文档就绪后真正进入译文/对照视图，新增 `+reading-large` 对照。
- 实施稿 [02-w2-preferences-ui.md](02-w2-preferences-ui.md)。

### W3 阅读交互补齐

- 任务列表自绘可点击方框（Role::CheckBox）：等长替换原文 `[ ]`↔`[x]`，同步编辑器标脏，保存才写盘。
- 表格悬停右上「复制表格」TSV（表头+数据，1500ms 成功态）。
- `#slug` 标题锚点跳转（GitHub slug 规则+去重）与相对 `.md#anchor` 文档链接（存在才打开，新文档
  解析落地后兑现锚点）。
- GIF 多帧合成（disposal/延迟/字节与帧数上限）+ 可见播放/不可见暂停/`reduce_motion` 停首帧。
- 修复位图圆角容器缺显式宽高被 `overflow_hidden` 裁切（P-027）。
- 实施稿 [03-w3-interactions.md](03-w3-interactions.md)。

### W4 细节补齐与提示块

- GitHub Callout 五调（NOTE/TIP/IMPORTANT/WARNING/CAUTION，ArcMD 色板、默认/自定义标题、内部子块）。
- 脚注：定义内多段/列表完整块级渲染；多次引用逐个 `↩` 回链并跳到对应引用块。
- HTML：`align` 跨 Markdown 顶层块传播（闭合边界）；`<table>` 解析为表格复用自研布局；
  `<kbd>` ArcMD 键帽；`<sub>/<sup>` 0.72em + 基线偏移（行内与 HTML 块）。
- 表格单元格行内公式自绘混排（实测行高）；大表（≥120 行）按阅读视口行虚拟化。
- 含行内公式段落自绘选区 + Ctrl/Cmd+C 复制原文（公式保留 `$...$` 原写法）。
- 实施稿 [04-w4-details.md](04-w4-details.md)。

### W5 渲染子集扩展

- SVG：`A` 圆弧、内嵌 CSS/`#id`、`<use>/<symbol>`、线性/径向渐变（首 stop 纯色近似）、`<marker>` 箭头。
- Mermaid：新增 `classDiagram`、`stateDiagram-v2`、`erDiagram`（自研解析/布局/绘制；节点/连线上限与回退）。
- LaTeX：对照 plinth 上游补齐约 200 符号与文本/重音/结构命令及 `smallmatrix` 等环境，保留子集外回退。
- 样本：`xtask/src/sample.rs` 补多段/列表脚注、HTML 表格、三种 Mermaid 新图；已重新生成 `tmp/samples/`。
- 实施稿 [05-w5-subsets.md](05-w5-subsets.md)。

## 未完成 / 已知限制

- 各实施稿 §3 列明的限制：公式选区部分选中强调/链接时的源字符映射与整段全选差异；表格虚拟化
  估算行高进入视口后可能轻微回填；SVG 渐变纯色近似与 CSS 选择器子集；Mermaid 三新图仅自上而下
  分层布局、ER 基数用文本标记；LaTeX `\cancel` 等少量命令仍回退；Callout 正文内任务框不回写；
  HTML 表格不处理 colspan/rowspan 且无复制按钮；kbd 键帽无底影。
- W1 未做：复制 pill 180ms 缩放脉冲、代码卡 hover 边框过渡动画、引用竖线底部 −8z 裁短。
- 明确不做：自定义富编辑器、整页缩放/纸张预设等阅读偏好扩展、Mermaid 其余图类型（见合同/roadmap §3.3）。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1 门禁（一票否决） | passed | `cargo fmt --check` / `clippy --workspace --all-targets -D warnings` / `cargo check --workspace --all-targets` / `cargo test --workspace --locked` / `scripts/check-size` / `scripts/check-secrets` 全绿 |
| A2 W0 地基 | passed | 设计稿所有者定稿；配置 v7 迁移/收敛测试；`ReadingStyle` 默认零漂移；译文预览接线；visual-baseline 修订；样本/shot |
| A3 W1 排版精修 | passed | 布局/像素/性能测试（preview p95 1.5ms）+ 所有者实机目测通过；返工代码卡边框已修（`a06a5ef`） |
| A4 W2 偏好设置 | passed | 设置页滑杆/四档读写与落盘、原文/译文/对照热更新测试 + 所有者实机验收通过 |
| A5 W3 交互 | passed | 任务勾选等长回写/标脏测试、表格 TSV 复制测试、锚点/相对链接测试、GIF 播放/暂停/reduce_motion 测试 + 所有者实机验收通过 |
| A6 W4 细节与 Callout | passed | Callout 五调/脚注多段多回链/HTML align·table/kbd·sub·sup/表格公式混排/虚拟化/公式选区复制测试 + 所有者实机验收通过 |
| A7 W5 子集扩展 | passed | SVG/Mermaid/LaTeX 新增能力单测与集成测试、失败回退保留、长文档 perf PASS + 所有者实机验收通过 |
| A8 回归与文档同步 | passed | 全 workspace 测试零回归；无新增依赖；A2~A7 全勾；本报告定稿；visual-baseline/pages/architecture·02/CHANGELOG/CONTEXT/roadmap 同步 |

## 体量与规范复查（standards/09）

- 单文件 ≤600 行：W4/W5 新增/改动过程多次拆模块（`html/align.rs`、`html/build_tests.rs`、
  `table_tests.rs`、`math/inline_{source,layout,select}.rs`、`md_list.rs`、Mermaid 新图分文件、
  SVG `css/gradient/marker/style/tests`）；`scripts/check-size` 全部通过。
- 文档分层：阶段过程产物在 `docs/design/specs/phase-6/`（00~05 实施稿 + 本报告）；架构模块树同步
  `docs/architecture/02-app-modules.md`；无新空洞分区。
- 依赖纪律：仅使用既有 `gif`/`roxmltree` 与自研代码；plinth Apache-2.0 适配的本地 TeX 表保留来源说明；
  无外部新依赖。
- 秘密/本地路径：`scripts/check-secrets` 通过；`local/paths.md` 不入库。

## 已知问题与风险

- 表格虚拟化复杂换行行高为估算，进入视口后实测回填，滚动中可能轻微跳动。
- 公式选区复制对部分选中的强调/链接按显示字符映射到源字符；整段全选包含全部 Markdown 标记。
- Callout 正文重新解析渲染，内部任务框点击不回写原文；HTML 表格不支持 colspan/rowspan。
- 译文/对照视图任务框不回写（避免译文局部偏移写入原文）。
- 150% 文本缩放下阅读固定像素（页边距/表格行高）未逐项实机核对（沿 Phase-5 已知限制）。
- cpui 本地工作树补丁（ADR-0007 清单）尚未提交外仓，推送/发布前需按 vendor 流程带入。

## 下一步

1. 解锁发布准备前的外部条件（Q-098、CI、安装包/文件关联，roadmap backlog 发布项，需所有者授权）。
2. 从 roadmap §3 现役 backlog 选下一批（设置独立窗口需先批准+ADR；滚轮滑行手感、源码页滚动条等顺延项）。
