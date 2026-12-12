# 04 — 离屏渲染与 AI 自检能力调研(rune → cpui-test,2026-12-12)

- 状态:定稿
- 日期:2026-12-12
- 关联:[research/02 cpui 能力矩阵](02-cpui-capability.md)(§1「无离屏渲染」结论**被本篇修正**) ·
  [ADR-0002](../adr/ADR-0002-offscreen-via-cpui-test.md) · [Phase-1 合同](../plans/phase-1-ui-rebuild.md) ·
  [research/03 §2.5 宫格快照](03-ui-gap-audit-2026-12-12.md)
- 何时读:实现离屏自检工具或宫格快照管线前;评估 cpui 渲染能力问题时

## 1. 调研缘起

所有者指示(2026-12-12):定稿 Phase-1 合同前,先研究 `rune`(参考源码,路径见 local/paths.md)——
它能让 AI 实现 UI 时自己后台截图;本项目后期也需要「后台异步抓预览缩略图」(宫格快照,
原版 Aimio 的离屏快照管线,ADR-0001 当时因「cpui 无离屏渲染」降级为文本微缩卡)。
看能不能移植或参考,先做初步设计;实现不了再商议工作流程配合方式。

## 2. rune 调研结论(MIT,© 2026 Anomaly)

rune 是独立的 **GPU(wgpu)渲染 UI 框架**(macOS/Windows/Linux/iOS/Android/Web),与 cpui(CPU 渲染)
**完全不同栈**。它的卖点恰好是我们想要的工作流:

> README:「Every app can run headless, so an agent can render to PNG, dump the element tree and
> drive it with scripted input.」「Have it start from examples/hello … then check its own work
> headlessly by rendering PNGs and inspecting the element tree.」

实现形态(供参考,未移植):`crates/rune/src/render.rs` 包装 `rune_render::RendererCore` 提供
offscreen/subtree-capture;`hot.rs` 的 `publish_snapshot` 把一帧渲染为 PNG + JSON 元素树落在旁边,
供 agent 读取;脚本化输入驱动交互。另注意 `rune-headless` crate 名字有误导——它是「无头行为原语」
(WAI-ARIA 控件),不是渲染 headless。

**结论:不移植 rune 代码**(GPU 栈,与 cpui 不兼容;MIT 许可但无用武之地)。其价值是
**工作流范本**:渲染 PNG + 元素树 + 脚本输入 = agent 自检闭环。这个闭环我们在 cpui 上用官方
能力搭建(见 §3),形态与 rune 对齐。

## 3. 重大发现:cpui 官方自带离屏渲染(`cpui-test` Harness)

research/02 曾结论「无离屏渲染」——**修正:cpui 的测试 crate `cpui-test` 官方提供完整的
无窗口渲染能力**,只是定位为测试工具而非宣传特性:

- 自述:「drive an app without a window, find widgets by role and name, and compare what it
  draws with reference images」(cpui-test/Cargo.toml description;`publish = true` 的常规 crate,
  不是 dev-only)。
- `Harness::with(Setup::new().size(w, h).scale(s).theme(dark), app)` —— 无窗口渲染任意 `App`;
  尺寸 / 缩放 / 主题 / 字体集(`Setup::fonts`,缺字回退机器字体)全可指定。
- `harness.snapshot()` → `cpui::Snapshot`(公开字段 `width` / `height` / `pixels: Vec<u32>`,
  RGBA);`harness.app` 是 `pub`,可直接构造 / 读改 app 状态。
- 脚本化输入:`click / click_at / scroll_at / key / shortcut / drag_at / hover / move_to …`;
  `resize` 改尺寸;`advance / settle` 控制时间与动效(motion 默认关)。
- 像素 → PNG:`cpui_render::png::encode(width, height, &rgba)`(官方编码;`png::decode` 亦有);
  cpui-test 的 `assert_snapshot` 内部就是这么做的(`snapshot.rs` 第 25~50 行:u32 → RGBA bytes
  → encode)。
- 元素树检查:`harness.all(Role)` / `find(Role, name)` / `Element` 携带可访问性信息——等价于
  rune 的 tree dump。

### 三条路线对比

| 路线 | 结论 |
|---|---|
| A. 移植 rune 实现 | ✗ GPU(wgpu)栈不兼容 cpui;不移植 |
| B. Win32 PrintWindow 抓真实窗口 | ✗ 只能抓已显示窗口,无法后台批量渲染文档;弃 |
| C. **cpui-test Harness 离屏渲染** | ✓ 官方 API、CPU 渲染线程安全、无窗口无 GPU;**采纳**(ADR-0002) |

## 4. 初步设计(两个用途)

### 用途 A:AI 开发自检工具(`shot`)——Phase-1 开发手段

- 形态:`crates/aimio-app/examples/shot.rs`;`cpui-test` 放 aimio-app 的 **dev-dependencies**
  (examples 用 dev-deps 编译,正式产物零新增依赖,分层红线不破)。
- 用法:`cargo run -p aimio-app --example shot -- --page settings --size 1400x900 --theme dark
  --out tmp/shots/settings.png`
- 实现:按参数构造 aimio-app 的 App 实例(mock 数据:样本文档 + `--mock-translator` 链路 +
  默认配置),`Harness::with(Setup …, app)` → `settle()` → 必要时脚本化交互(切页 / 打开对话框)
  → `snapshot()` → `png::encode` 写盘。
- 工作流变化(standards/10 交付循环升级):**AI 先自检**——每页实现后跑 shot,对照 briefs/111
  与 visual-baseline 自查修到接近,再交所有者目测;所有者目测仍是唯一升级判据(P-001 不变)。
  可选:`harness.all(Role)` dump 元素树辅助查结构。

### 用途 B:宫格真快照管线(ADR-0001 降级项升级回原版对齐)

- 后台 `std::thread` worker(红线 2:mpsc + `ui.waker()` 回主线程通知刷新):队列取文档 →
  `Harness::with(Setup::new().size(视口尺寸).fonts(与预览一致的字体集), 单文档渲染 App)`
  → 渲染 md_view 首屏 → snapshot → 下采样(盒滤波到卡片快照尺寸,scale≈0.28 观感)→
  `png::encode` → 写缓存目录(文件名 = 内容哈希,复用 aimio-translate 哈希逻辑;缓存与译文缓存
  同区,`AIMIO_MD` 缓存目录约定)→ 通知 UI 刷新。
- 宫格卡片:快照命中显示图片;未命中显示文本微缩卡(占位形态保留,即降级形态成为缓存未热时的回退)。
- 性能纪律:同屏并发渲染限 1~2 个 worker;超长文档只渲染首屏 viewport;哈希命中跳过。
- 字体一致性问题:快照用 `Setup::fonts` 注入与预览相同的字体集(实施时从 aimio-app 的字体加载
  处取同一来源),缺字回退机器字体可能与实机预览有细微差别——可接受,快照是缩略观感不是印刷品。

## 5. 对 Phase-1 合同的修订建议(已同步进合同草稿,待所有者定稿)

1. 新增 **W1b「离屏自检工具」**(W1 之后、W2 之前):shot 工具落地,后续每页交付循环以
   「AI 自检截图 → 对照基准 → 修 → 所有者目测」执行。这是对 P-001 根因(AI 看不到自己渲染结果)的
   机制级修复。
2. **W6 宫格升级**:卡片内容从「文本微缩卡」升级为「真快照管线(初版)+ 未热回退文本微缩卡」——
   ADR-0001 的降级前提已被 §3 推翻,按原版对齐目标升回。
3. ADR-0001 降级登记随之修订:缩略快照项升级;毛玻璃 / 富编辑器 / tree-sitter 高亮不受影响,
   维持降级。

## 6. 风险与边界

- **生产依赖测试 crate**:cpui-test 名义是测试工具,用途 B 把它用于生产快照管线——技术上成立
  (publish=true、无 dev-only 约束、内部就是标准渲染栈),语义上超出设计用途。已在 ADR-0002
  登记权衡;若未来 cpui 提供正式离屏 API,迁移路径是把 Harness 用法换成该 API(接触面收在
  aimio-app 一层)。
- 快照渲染开销:每文档一次全栈渲染(布局 + shaping + 光栅化),长文档限首屏;宫格打开时异步
  渐进填充,不阻塞 UI。
- cpui-test 输出的确定性(内嵌字体 / 时间可控)对**测试**是优点;对**快照**要注意用机器字体集
  (`FontSet` 注入)保证与实机观感一致。
- rune 后续版本演进与本项目无依赖关系;仅作工作流参考,不追踪其变更。
