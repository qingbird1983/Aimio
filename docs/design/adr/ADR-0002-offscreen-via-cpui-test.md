# ADR-0002:离屏渲染能力采用 cpui-test Harness

> **部分被 ADR-0009 取代（2026-12-16）**：宫格缩略快照管线不再采用位图快照，改为同管线矢量微缩；
> AI 自检 `shot` 用途保留。

- 状态:部分被 [ADR-0009](ADR-0009-gallery-vector-thumbnails.md) 取代（宫格缩略快照部分）
- 日期:2026-12-12
- 关联:[ADR-0001](ADR-0001-cpui-replatform.md)(缩略快照降级项被本 ADR 升级) ·
  [research/04 离屏渲染调研](../research/04-offscreen-render.md) · [Phase-1 合同](../plans/phase-1-ui-rebuild.md) W1b / W6

## 背景

ADR-0001 曾把「宫格缩略快照(离屏渲染)」登记为 cpui 能力缺口,降级为文本微缩卡;调研当时
未发现 cpui 的离屏途径。2026-12-12 所有者指示研究 rune(参考源码,MIT)——它能 headless
渲染 PNG 供 agent 自检。调研结论([research/04](../research/04-offscreen-render.md)):
rune 是 GPU(wgpu)栈,实现不可移植;但 cpui 官方测试 crate **cpui-test** 已提供完整的无窗口
渲染能力(`Harness`:自定尺寸 / 主题 / 字体、脚本化输入、`snapshot()` 公开帧像素、
`cpui_render::png::encode` 官方编码),research/02 的「无离屏渲染」结论被修正。

## 决策

1. **离屏渲染统一走 cpui-test `Harness`**,两条用途:
   - **AI 开发自检工具**(`crates/aimio-app/examples/shot.rs`):渲染任意页面 → PNG,
     AI 交付 UI 前先自检截图对照基准,再交所有者目测(standards/10 交付循环前置步骤)。
   - **宫格真快照管线**:后台 `std::thread` worker 逐文档离屏渲染首屏 → 下采样 → PNG →
     内容哈希缓存;卡片命中显示快照,未热回退文本微缩卡。
2. `cpui-test` 进入 aimio-app 依赖:examples / 快照管线用;**不进入逻辑层五 crate**(红线 1)。
3. ADR-0001 降级项修订:缩略快照**升级**(按原版对齐);毛玻璃 / 富编辑器 / tree-sitter 高亮
   维持降级不变。

## 后果

- 接受:**生产依赖一个测试定位的 crate**(publish=true、无 dev-only 约束)。若未来 cpui 提供
  正式离屏 API,把 Harness 用法收敛替换(接触面收在 aimio-app 一层,替换成本低)。
- AI 首次获得「看自己渲染结果」的能力——P-001 根因(AI 看不到 UI)得到机制级修复;
  standards/10 的交付循环新增 AI 自检截图前置(规范修订随 Phase-1 收尾复查走 standards/09)。
- 快照管线增加后台渲染开销:限 worker 1~2 个、只渲染首屏、哈希命中跳过(research/04 §4B)。
