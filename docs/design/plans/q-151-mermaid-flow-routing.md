# 方案：Q-151 Mermaid 流程图连线正交圆角化（完整版）

- 状态：已实施，待所有者实机目测验收（2026-12-17；设计定稿 → AI 自检 passed，见 roadmap Q-151）
- 日期：2026-12-17
- 关联：[Phase-3 W3 Mermaid 设计稿](../specs/phase-3/03-w3-mermaid-svg-images.md) · [visual-baseline](../ui/visual-baseline.md) · [roadmap Q-151](../roadmap/00-roadmap.md) · 参考实现：ArcMD Mermaid（路径见 `local/paths.md`，只参考算法与视觉参数，不复制代码）
- 何时读：实施 Q-151（Mermaid 流程图布局/连线路由/绘制）或改 `preview/mermaid/` 的折线路径之前

## 1. 需求与目标

所有者 2026-12-17 要求：**Mermaid 图表渲染的线条做成圆角曲线化**，以 ArcMD 的流程图为视觉基准，作为完整 Q 任务一次做完善（不是临时补丁）。

现状对比（截图 `排版语法演示.md` 流程图）：
- 我们：节点分层正确，但连线是从源节点边界到目标节点边界的一条**直线**——菱形分叉到两分支是斜线，
  两分支合并到底部节点也是斜线；没有端口分散、没有绕节点走线、没有圆角转弯；边标签位置随点在
  平均中点。
- ArcMD：连线一律**正交折线 + 圆角转弯**——从源节点端口垂直（或水平）引出，在层间通道
  以圆角折向目标端口；分叉时两路在通道内各走一段再各自折向目标；合并时同理；箭头严格沿末段
  方向指向端口；标签压在选定线段上（带页面底色遮线）；长边/回边/同层边/自环/平行边/子图标题
  都有明确的让位规则。

目标：
- 流程图连线在拓扑允许范围内**全部正交折线 + 圆角转弯**（不出现斜线；同层边/回边/自环也走
  正交折线），视觉与 ArcMD 一致，暗色/浅色/缩略图（仍静态模式）一致，`reduce_motion` 不影响
  （Mermaid 本就静态）。
- 支持全部现有 flowchart 语法能力：四种方向（TD/TB、BT、LR、RL）、子图、所有节点形状、实线/
  虚线/加粗、单向/双向/无箭头/圆头/叉头、边标签、多重边、同层边、回边、自环、`X & Y --> Z`
  展开多边。
- 质量目标：完美完善——路由几何有单测锁定（正交性/圆角/端口/避让/标签/确定性），并有离屏
  `shot` 截图与所有者实机目测两层验收。

不在本任务范围（避免膨胀）：
- sequenceDiagram / classDiagram / stateDiagram / erDiagram / pie 的连线样式不变（本任务只把
  「圆角折线」能力加进公共绘制层，后续需要可复用）。
- 新 Mermaid 图类型、语法扩展、交互（hover/点击节点）、动画。
- 图片覆盖精修（所有者另行单独开版）。

## 2. 现状审计（实施前必读）

| 文件 | 现状要点 |
|---|---|
| `preview/mermaid/flow.rs`（526 行） | `layout_flow`：节点尺寸 + `compute_ranks`（DFS 跳回边 + 拓扑最长路径）+ 按层居中排布；边只算 `boundary_point` 直线两端；标签取所有点平均；自环固定右侧 4 点折线；子图框按成员包围盒 + `cluster_pad` + 24 标题高。已接近 600 行上限，必须拆。 |
| `preview/mermaid/parse/flow.rs` | `Flow { dir, nodes, edges, groups }`；`Edge { from, to, label, line, head, tail, span }`；`Line::{Solid,Dotted,Thick,Hidden}`、`Head::{None,Arrow,Circle,Cross}`、`Shape` 14 种。 |
| `preview/mermaid/layout.rs`（554 行） | `DrawItem::{Fill,Outline,Polygon,Lines,Text}`；`Lines` 只有直线段；`bounds` / `fit_scale` 等按 DrawItem 枚举匹配；`DiagramLayout { width,height,scale,items }`。 |
| `preview/mermaid/paint.rs` | `Lines` 用 `Path::move_to/line_to` + `stroke_path`；无圆角/二次曲线；无虚线描边（虚线目前是 layout 拆成小直线段）。 |
| `preview/mermaid/graph.rs` | class/state/er 共用 `layered`/`edge_points`/`push_edge_line`（直连）；本任务不改其行为。 |
| `preview/mermaid/tests.rs` | 解析/三类图绘制/缓存/class/state/er/错误测试；没有路由几何断言。 |
| `preview/typography.rs` `DiagramSpec` | `font_size 14 / edge_label_size 12 / node_pad 12×8 / radius 6 / node_gap 28 / layer_gap 44 / margin 8 / edge_width 1.25 / cluster_pad 12 …`，随字号 `z` 与缩略 `scale` 缩放。 |

## 3. 目标几何规格（实现口径）

坐标用「主轴 primary（沿层方向）」与「交叉轴 cross」抽象计算，再映射到 x/y：
- `Down`：x=cross, y=primary；`Up`：x=cross, y=总长-primary；`Right`：x=primary, y=cross；
  `Left`：x=总长-primary, y=cross。
- `reversedAxis = dir ∈ {Up, Left}`，主轴前进方向 `dirSign = +1/-1`（在 canonical 坐标里始终
  +1，映射阶段统一翻转，避免路由里到处乘方向）。
- 单位均为逻辑像素（`spec` 字段已含阅读字号 `z`；布局结果再乘 `DiagramLayout.scale`）。

### 3.1 图模型扩充（flow 子模块内部）

```
FlowNode { id, rect/center, shape, rank, order, size }
FlowEdge { from, to, label, line, head, tail, reversed, same_rank, self_loop,
           dummies: Vec<usize>, label_size: (w,h) }
FlowItem { Node(idx) | Dummy{edge, rank} }   // 分层排序与坐标分配的单元
```
- 边的分类（按节点 rank）：
  - `self_loop`：from==to；
  - `back`：`rank[to] <= rank[from]` 且非自环（含同层边；同层单独走侧向 lane，跨层回边走外侧
    corridor，语义上都不参与正向层序）；
  - `forward`：`rank[to] > rank[from]`。
- 多级正向边（rank 跨越 >1）：在中间每个 rank 插入一个**虚节点 Dummy**（宽/高取极小值 1 或按
  0 计，不画节点体；参与层排序与交叉轴定位），`dummies` 按 from→to 顺序记录。
- 边标签尺寸 `edge_label_size` 经过 `wrap_text(label, spec.edge_label_size, 120.0*z, system)`；
  需要时在层间距预留高度/宽度（见 3.3）。

### 3.2 层序与交叉最小化

- rank 分配沿用现有 DFS 跳环 + 拓扑最长路径，但需显式标记 DFS 回边/所有 `rank[to]<=rank[from]`
  的边，保证 forward 边至少相差一层；虚节点按中间 rank 插入。
- 初始层内顺序 = 输入顺序（节点、虚节点按边输入次序追加）。
- Barycenter 扫描（确定性）：做 4 轮「向下 + 向上」扫描——某层元素按相邻层邻居的 `order`
  平均值排序（无邻居保持原相对位置），并列用原始序号稳定 tie-break；每轮后做相邻交换检查
  （只交换能减少交叉的对）。复杂度 O(轮数 × (V+E log N))，远低于 500 边上限。
- 排序结果写回 `order` 并决定层内从左到右（或上到下）顺序。

### 3.3 主轴尺寸与层间通道

- 每层主轴厚度 = 该层真实节点最大高度（竖向）/宽度（横向）；虚节点厚度 0。
- 基础层间距：竖向 46、横向 52（*可复用 `spec.layer_gap` 44 作基线，差 2px 可接受；若追求与
  ArcMD 截图逐像素一致，使用 46/52 并在 `DiagramSpec` 记录常量，随 `z` 缩放*）。
- 标签增高：对每条带标签的边，若相邻层（或中间层通道）需要放标签：
  `rank_gap[r] = max(rank_gap[r], label 主轴厚度 + 44)`（竖向取 label 高，横向取 label 宽）。
- 子图标题：竖向流程图中，子图顶部标题占 24 + 8 间隙；若子图跨越某层间通道，将该通道
  `rank_gap` 抬高到 `header + label + 44` 以避开标题；横向同理可按标题宽预留。
- 通道边界（用于弯折位置）：`ch_start[r] = rank_center[r] + dirSign * thickness[r]/2`，
  `ch_end[r] = rank_center[r+1] - dirSign * thickness[r+1]/2`；通道跨度 =
  `|ch_end - ch_start|`。
- 外留白 `outer_pad = 16`（现有 margin 8 可保留作为画布外留白，通道另算）。

### 3.4 交叉轴坐标分配

- 每层先按 `order` 计算自然宽度（节点尺寸 + `spec.node_gap=28` 间距；含虚节点为 1 宽）。
- 目标：层内相邻元素不重叠（最小间距 = `node_gap +` 子图边界附加），同层尽量以父/子中心
  对齐减少长折线。
- 算法（实现确定性 PAV / 简单迭代均可）：
  1. 初始放进该层居中区间，保持等间距；
  2. 迭代 4 轮：每个节点目标 center = 相邻层邻居 center 的平均（无邻居保持在层内相对位置）；
     用池相邻违例（Pool Adjacent Violators）在保持最小间距的约束下向目标靠拢；虚节点参与
     对齐并约束最小间距 4；
  3. 每轮后做层内整体平移回中心；最后整体外包围盒平移到 `margin` 起点。
- 子图框：按成员（含虚节点不参与框）包围盒外扩 `cluster_pad`，顶部再留标题 24；同一子图
  若有多个节点分布在不同 rank，框覆盖整个 rank 范围；子图之间/子图与节点之间至少留
  `cluster_pad` 间隙（必要时在层内间距加附加 gap）。
- 尺寸 `width/height` 由最终包围盒 + margin 计算；若某方向总尺寸超过可用宽，仍走现有
  `fit_scale` 等比缩小（不要改 `DiagramLayout` 接口）。

### 3.5 端口分配（避免多条线挤在节点中心）

- 每个节点把「正向出边」归一组按目标 cross 升序排序，「正向入边」按来源 cross 升序排序；
  回边/同层边另按需从节点侧边出入口（见 3.6）。
- 端口偏移 `port_offset(shape, horizontal, k, total)`：
  - `total <= 1` → 0；
  - `sideLen` = 竖向出边取节点宽、横向取节点高；
  - 可用跨度 `usable`：菱形 `sideLen*0.44`、圆 `0.50`、六边形/胶囊/圆柱
    `max(0, min(sideLen-16, sideLen*0.56))`、其余 `max(0, min(sideLen-18, sideLen*0.64))`；
  - `step = min(usable/(total-1), 26)`；偏移 = `(k - (total-1)/2) * step`。
- 端口落点 `port_point(node, horizontal, outgoing, offset)`：在节点朝向侧边上偏移对应坐标，
  并按形状求边界交点——矩形/Round/Subroutine 取边；菱形按线性收窄 `half*(1 - |off|/half)|`；
  圆按 `sqrt(r²-dy²)`；胶囊按半圆端点；六边形按 `min(14, w*0.18)` 斜边收窄；平行四边形按
  斜边线性插值；上下左右镜像。
- 端口点是边折线的起点/终点，节点填充绘制在连线之上（已有顺序：连线 → 节点，保持）。

### 3.6 连线路由（所有情形必须正交）

所有路径先得 canonical 坐标点列，最后映射到最终方向并做 `compact`（去重共线点/极小段）。
路径点列交给 `DrawItem::Polyline` 做圆角绘制（见 3.7）。

1. **同层对齐（相邻层端口 cross 相等，|sp-ep|<1）**：
   - 无平行边：直接两端口直线（竖直/水平）。
   - 平行边（同一对节点多条 or 同一源多目标同列）：以 `parallel_bow = (idx-(total-1)/2)*14`
     做小折弯：`sp → (通道内 12 处, sp.cross+bow) → (通道内 12 处, ep.cross+bow) → ep`。
2. **相邻层非同轴**：两折正交折线，折点放在通道内：
   - 若「源出度 == 1 且 目标入度 > 1」（多合一）：折点靠近目标端
     `bend = ch_end - dirSign*elbow_inset(span, inIdx, inTotal, ep.cross < sp.cross)`；
   - 否则折点靠近源端
     `bend = ch_start + dirSign*elbow_inset(span, outIdx, outTotal, ep.cross < sp.cross)`；
   - `elbow_inset(span, index, total, negative)`：`first = min(14, span/4)`；
     `step = min(7, (span/2 - first)/max(1,total-1))`；`first + stagger(index,total,negative)*step`
     （stagger 让并列分支左右错开 `±`，避免多条线共享同一竖/横段，具体符号规则实现时按
     `k` 奇偶/侧别交替，必须保证不同边不重合）。
   - 点列：`sp → (bend, sp.cross) → (bend, ep.cross) → ep`（竖向；横向交换两轴）。
   - 标签落点 `label_anchor`：取通道段中点（竖横规则随 bend 所在通道：`(bend+ch_end)/2` 或
     `(ch_start+bend)/2` 按 ArcMD 口径，一般放在长横段/竖段中点）；渲染时以 anchor 为中心，
     text 底色 = `page_bg` 遮线。
3. **正向跨多级（有 dummies）**：
   - 首段：`sp`，若 `sp.cross` 与首 dummy cross 相差 ≥1，在源层通道内折一次到 dummy 中心；
   - 中间每个 dummy：沿其中心经过；若相邻 dummy cross 变化 ≥1，在两层中间 `mid = (ch_start[r]
     + ch_end[r])/2` 处做竖直/水平折线段连接（阶梯绕开中间层节点）；
   - 末段：末 dummy 到 `ep`，若 cross 相差 ≥1，在目标侧通道折向 `ep`；最终 append `ep`；
   - 标签放最长可行段中点（或 label dummy 位置；简化版可先放 `polyline_midpoint`，但必须
     带底色且不旋转）；建议在中间层为带标签边插入 label dummy 占一个极小高度，使标签落在
     通道/中间层空档，避免压在节点上。
4. **同层边（非自环，rank 相同）**：
   - 在层的外侧 lane 绕行：竖向时 `side_x = max(右边界) + 24 + lane_index*14`，路径
     `(u.right, u.cy) → (side_x, u.cy) → (side_x, v.cy) → (v.right, v.cy)`（若目标在左也可用
     左外侧，取更近/更少穿越的一侧）；横向交换轴；
   - 标签放 lane 中点。
5. **回边（rank 倒退）**：
   - 计算涉及 rank 范围内所有节点/子图的 cross 极值 `outer_min/outer_max`；
   - 选择让位更少的一侧（源/目标在层内的 order 是否在边缘），在 `outer_min - 24 - 20*min_count`
     或 `outer_max + 24 + 20*max_count` 设外侧 corridor；带标签时额外按标签宽/高留 0.4 余量；
   - 起止端：若节点在对应侧未被挡住，直接从节点侧边端口到 corridor；若被邻节点挡住，先从
     节点上/下侧（横向则左/右侧）引出到自身通道中线，再折向 corridor；
   - 路径沿 corridor 走外侧，回到目标侧；标签放 corridor 中点。
6. **自环**：
   - 第 k 个自环外扩 `off = 28 + k*18`；竖向取节点左/右侧引出 4 点小回环
     `(side, cy-8) → (side±off, cy-22) → (side±off, cy+22) → (side, cy+8)`（节点在层边/首列时
     选外侧，否则右侧），横向用上/下侧镜像；标签放回环外侧。
7. **线型/箭头/标签通用**：
   - `Line::Thick` width = `edge_width*2`；`Dotted` 在 3.7 用虚线样式；`Hidden` 不画；
   - 起点/终点箭头复用 `push_head`，方向取路径首段/末段向量，端点用端口点；必要时末段缩短
     约 5px 防线头戳出箭头（按 ArcMD 行为，视觉自查）；
   - 边标签用 `wrap_text`，带 `Some(page_bg)` 底色圆角 3（已有 `push_centered_block` 路径），
     位置按上面各情形；标签不能落在节点内部，分支标签（是/否）应在分支段附近且不互相重叠。

### 3.7 圆角路径绘制（公共绘制层）

- `DrawItem` 新增 `Polyline { points: Vec<(f32,f32)>, radius: f32, width: f32, color: Color,
  dash: Option<(f32, f32)> }`（或等价 `Curve` 命名；**不要**把曲线塞进 `Lines`，`Lines` 仍给
  节点边框/虚线内部线用）。
- `layout.rs` 的 `bounds`/`fit_scale` 两处 `match DrawItem` 加该分支（按 points 包围盒）；
  其他图类型不生成该变体，行为零变化。
- `paint.rs` 新分支：
  - 构造 `cpui::Path`：`move_to(p0)`；对每个内部点 `cur`：取前后单位方向 `u1,u2` 与段长
    `d1,d2`；若 `d1,d2 >= 2`，`r = radius.min(min(d1,d2)*0.35)`，`line_to(cur - u1*r)`，
    `quad_to(cur, cur + u2*r)`；否则直接 `line_to(cur)`；最后 `line_to(last)`；
  - `stroke_path(&path, StrokeStyle::new(width.max(0.5)), color)`；
  - `dash=Some((dash,gap))` 时用 `StrokeStyle::new(width).dash(&[dash,gap], 0.0)`（若 cpui
    曲线虚线有栅格异常，改为把圆角折线采样成小直线段再走 `Lines`/dashed_lines，并补视觉验证）。
  - 所有坐标/半径/宽度/虚线长 × `layout.scale`。
- 圆角半径：加入 `DiagramSpec.edge_corner_radius = 8.`（随 `from_reading`/`scaled` 缩放），
  `DrawItem::Polyline.radius = spec.edge_corner_radius`（实际取 `min(radius, min(d1,d2)*0.35)`）。
- 层与层内标签/箭头仍按现有 DrawItem 绘制顺序：先连线 → 箭头/标签（标签底色盖线）→ 子图/节点
  （子图框在连线下面，保持修饰关系正确：建议顺序：子图框 → 连线 → 箭头/标签 → 节点 → 节点文字）。

## 4. 落点与文件拆分（≤600 行硬约束）

`flow.rs` 现 526 行，本任务必然超限。改为目录模块（`mod.rs` 的 `mod flow;` 自动解析）：

```
crates/aimio-app/src/preview/mermaid/flow/
  mod.rs       入口 layout_flow：尺寸测量 → 构建图 → 调 graph/route → 组装 DrawItem
  graph.rs     回边分类、rank、虚节点、层序 barycenter、通道/层间距、交叉轴 PAV、子图框计算
  route.rs     端口分配、6 类路径路由、标签 anchor、圆角折线数据生成
  node.rs      节点尺寸/形状绘制（从原 flow.rs draw_node/node_size 迁入）
  (tests 放 mermaid/tests.rs 或 flow/route_tests.rs)
```
- 每个文件 ≤400 行为宜，绝不超过 600；`graph.rs` 名字与已有 `mermaid/graph.rs` 不冲突（不同
  目录）但注意 `super::` 引用清晰。
- `layout.rs`：新增 `DrawItem::Polyline` 与两处 bounds 分支；`paint.rs` 增绘制；`typography.rs`
  `DiagramSpec` 加 `edge_corner_radius`（默认 8.），`from_reading`/`scaled` 同步乘 `z`/`s`，
  `document_theme.rs`/`typography_tests.rs` 如断言 DiagramSpec 则补断言。
- 不改 `parse/`、`sequence.rs`、`class.rs`、`state.rs`、`er.rs`、`pie.rs`（仅共用的 `DrawItem`
  加分支不改变它们输出）。
- 如发现现有 `layout.rs` 的 `DiagramLayout` 缩放/缓存键需要包含新常量：`MermaidCache` 键由
  source/theme/available 组成，`edge_corner_radius` 随 typography 推导（由 theme/配置决定），
  不新增缓存键字段；若字号参与布局，缓存键已包含可用宽度/主题（确认 `mermaid/mod.rs` 现状）。

## 5. 实施切片（新会话按此顺序）

1. **Slice 0 绘制底座**：`DrawItem::Polyline` + `paint.rs` 圆角/虚线 + `DiagramSpec.edge_corner_radius`
   + bounds 分支；用一条手工折线单测/离屏确认圆角与虚线可用；跑现有 mermaid 测试确保零回归。
2. **Slice 1 图模型与布局**：拆分 `flow/` 目录；实现回边分类、虚节点、barycenter 层序、层间距
   （标签/子图标题预留）、PAV 交叉轴定位与子图框；补布局单测（层序确定、无重叠、虚节点位置）。
3. **Slice 2 路由**：端口分配与 shapes 边界；6 类路径（直连/相邻弯/多级/同层/回边/自环）+平行
   边；标签 anchor 与底色；箭头端点；`compact` 去共线；接入 `DrawItem::Polyline`。
4. **Slice 3 测试与验收**：补齐第 6 节全部测试；生成/检查 `排版语法演示.md`、自写多种方向与复杂图
   的离屏图；更新 roadmap Q-151 状态与 CL、visual-baseline（Mermaid 行）、CONTEXT；全量门禁；
   所有者实机目测后才把 Q-151 关行。

## 6. 验收与测试清单

单元/结构测试（`mermaid/tests.rs` 或 `flow/route_tests.rs`，不放像素金图）：
- `flowchart_edges_are_orthogonal_rounded_polylines`：示例图（Screenshot 的「开始编辑→预览模式?
  →实时渲染 Widget/源码高亮→导出 HTML→结束」）中每条可见边对应 `DrawItem::Polyline`（或
  route 层几何返回）：相邻段坐标差至少一轴为 0（误差 <0.01）→ 全部正交；内部转角点存在圆角
  半径 >0；不再有斜直线段；箭头方向等于末段方向；标签 anchor 存在且不在节点 rect 内。
- 四方向：TD/TB、BT、LR、RL 同一图分别布局，主轴前进单调、无 panic、节点按方向反转；虚拟
  节点/回边方向正确。
- 端口：一源两出边端口 cross 不同且都在节点可用边内；一目标两入边同理；菱形/圆/胶囊/六边形
  端口点落在对应形状边界（误差 1px 内）。
- 长边/回边/同层/自环/平行边：
  - `A --> B --> C` + `A --> C`：A→C 经过中间层 dummy，路径不穿过 B 节点 rect；
  - `A --> B` + `B --> A`（回边）：走外侧 corridor，所有点不进入任何节点/子图标题区；
  - 同层两节点边：走外侧 lane，不与节点重叠；
  - `A --> A` 两自环：外扩不重叠；
  - 同对两平行带标签边：路径分离，标签不重叠；
  - 虚线/粗线/双向头/圆头/叉头保留对应 style 与端点。
- 标签：带标签边底色绘制在文字下面且标签框不覆盖端节点；分支标签在对应分支附近。
- 确定性：同输入连续布局两次 `Debug` 输出相等。
- 规模/性能：20 节点/40 边、含子图与回边的图在毫秒级完成（不做硬时间阈值防 flake；可加
  `items.len()` 有界与不含 NaN/无限大坐标的断言）；`MAX_EDGES=500` 错误路径不变。
- 回归：现有 `mermaid` 解析/绘制/缓存/class/state/er 测试全过；`tests/diagrams_images.rs`、
  `tests/smoke_pages.rs` 通过；缩略图（`still` 静态 Mermaid）正常缩放。

视觉验收（standards/10）：
- `排版语法演示.md` 的流程图在亮/暗主题下与 ArcMD 截图同观感：竖直主干 + 圆角折线分叉/合并、
  端口分散、箭头贴节点边、`是/否` 标签贴线带底色、无斜线。
- 自写测试图覆盖：LR/RL/BT、回边、同层边、自环、平行带标签边、子图、虚线/粗线、多边形节点。
- 离屏 `cargo run -p aimio-app --example shot -- --page document --path <测试md> --out tmp/shots/...`
  自查；最终所有者实机目测通过才关行 roadmap。

## 7. 风险与注意

- **范围控制**：只改 flowchart；别顺手改 sequence/class/state/er 的 `edge_points`/`push_edge_line`，
  避免截图回归与工作量膨胀；公共 `DrawItem::Polyline` 为未来复用留口。
- **算法复杂度**：ArcMD 的完整布局含 PAV/交叉最小化/回边变体，直接翻译会超 600 行且难维护；
  按第 3 节自研简化但完整的确定性版本（barycenter + PAV + 通道/虚节点 + 端口 + 6 类路由），
  先保证截图场景与全部测试场景，再迭代边角。
- **边界情况**：`wrap_text` 空标签；`X & Y --> Z` 展开的多边；同对平行边 index 需要全局 map；
  子图标题区域避让；节点多行标签高度；缩略图 `scale` 很小时圆角/虚线宽度下限（0.5px）；
  `Hidden` 边/无 head；节点旋转方向镜像后端口方向别镜像错（canonical 坐标统一算）。
- **文件体量**：flow 拆 4 文件；新增 `DrawItem` 分支注意 `layout.rs` 已有两个 match（bounds/
  fit_scale）与 tests 里模式匹配；check-size 每个 ≤600 行。
- **已知门禁**：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`（36 目标；`layout::translation_refills_translated_text` 偶发
  并行超时，单跑通过后全量重跑）、Git Bash `scripts/check-size` / `scripts/check-secrets`。
  文档改动同步：`docs/design/specs/phase-3/03-w3-mermaid-svg-images.md` 路由（若需要）、
  `docs/design/ui/visual-baseline.md` Mermaid 行、roadmap Q-151 状态、CHANGELOG、CONTEXT。

## 8. 交接说明（新会话从这里开工）

- 当前状态：设计已定稿，**Q-151 未实施**；从 `roadmap` Q-151 行与本文件开始。
- 先读：本文件 → `preview/mermaid/flow.rs`、`layout.rs`、`paint.rs`、`parse/flow.rs`、
  `typography.rs`（DiagramSpec）→ 参考 `ArcMD/internal/mermaid/flowchart.go`（路由/端口/虚节点）
  与 `svg.go` `writePath` 的圆角公式（只参考参数/行为，不搬代码）。
- 实施顺序按 §5 四刀，先跑通 Slice 0 再动布局；每刀结束跑 `cargo test -p aimio-app --lib
  preview::mermaid` 与 `--test diagrams_images`；所有测试绿 + 自检截图后再更新文档与提交。
- 所有者已确认：本任务按完整 Q 任务做（不拆 Phase）；图片覆盖精修另行单独开版；当前会话上下文
  过长，只做规划设计，不开始写码。
