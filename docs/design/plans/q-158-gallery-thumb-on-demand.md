# 方案：Q-158 模型目录懒加载与宫格缩略图按目录按需加载

- 状态：实施完成，待所有者实机验收（2026-12-18；门禁/自检/内存压力测试 passed）
- 日期：2026-12-18
- 关联：[Q-145 缩略图预取与缓存释放](q-145-gallery-thumb-prefetch.md) · [Q-154 图片内存](q-154-image-memory.md) · [gallery-cards](../ui/gallery-cards.md) · [Phase-7 矢量缩略图](phase-7-gallery-vector-thumbnails.md) · [Q-146 转场](q-146-page-transitions.md)
- 何时读：改宫格缩略图缓存/预取/占位淡入、文件夹卡纸源、模型目录加载或转场离屏 target 生命周期之前

## 1. 背景

2026-12-18 实机诊断（见会话记录）：安装版 Aimio-MD 与 plinth 同时静止在宫格页时私有提交
33.8 MB vs 9.0 MB（工作集 52.4 vs 34.8 MB）。私有提交来源：

- 宫格缩略图链路 ~15–18 MB：`ThumbStore` 预取当前工作区全部文档（上限 128 篇）的解析 AST；
  `ThumbStore` 的 `CodeSession/MathCache/MermaidCache/ImageCache` 辅助缓存长期不释放（渲染刷新
  `last_used_at` 使 TTL 永不触发）；转场快照 `SNAPSHOT_TARGET` 离屏 target 转场后永久驻留
  （主区像素缓冲 3.86 MB + 独立 FontSystem）。
- `models.dev` 模型目录 ~9 MB：`App::new` 启动即读 7 MB 缓存并常驻整个 `Catalog`（10,184 模型）；
  解析瞬时峰值 ~31 MB。
- 基础（winit/cpui/扫描树/App）~6–7 MB。

plinth 仅 9 MB 是因为没有模型目录、没有跨目录预取、没有离屏快照 target 常驻。

## 2. 目标与口径（所有者确认）

### 2.1 模型目录懒加载

- 启动不读模型目录缓存；进入设置页的「模型」分区时才加载（首次），离开设置或切到其它分区即释放。
- 加载走后台线程（`std::thread` + `mpsc` + `waker`，复用 `settings_probe` 的目录结果通道），
  不阻塞进入设置页的首帧。目录加载/更新失败与空态的现有文案保持。
- 离屏自检 App 不读取真实用户缓存（目录视为空且不触发加载）。

### 2.2 缩略图只属于当前激活目录

- 激活目录 = 宫格内容页当前目录（`gallery_stack` 栈顶，仅 `MainView::Gallery` 且资料库内容层）。
  离开宫格、切换目录立即**原地清空** `ThumbStore` 的全部文档缓存与辅助缓存
  （`CodeSession/MathCache/MermaidCache/RemoteImages/ImageCache`），并取消在途任务
  （generation 自增 + 替换接收端）。其它目录、其它工作区一律不预取、不缓存。
- 作用域 = 当前目录视图所需内容：当前目录的直接子项。不递归收集子目录文档。
- 加载顺序（显式队列，不依赖界面遍历顺序）：
  1. 当前目录的**根文档卡**（直接 `.md`，按当前排序）；
  2. 当前目录的**文件夹卡**（各自的一份前纸，按卡片顺序）。
  同档内按目录显示顺序。进入子目录后按同一规则重排；深层卡片自然更晚（逐层进入）。
- 任务数量/内存上限兜底：单目录最多 128 篇、估算字节 ≤ 12 MiB（按文件长度上限 64 KiB 估算）；
  超出部分停在占位（不反复请求）。单篇仍只解析前 64 KiB 前缀。
- 目录内容变化（扫描代次/目录卡片列表变更/文件 mtime 变化，节流 1 s）时失效并重新入队。

### 2.3 文件夹卡纸源（修正 Q-145 之前的递归 mtime 规则）

- 文件夹卡只取 **该文件夹直接子项里、当前排序下的第一篇 `.md`** 作为唯一前纸
  （与宫格共用扫描树排序口径；未来排序设置接入后自动跟随）。不递归子目录；直接子项无
  `.md` 时无前纸（0 层纸叠）。
- 纸叠层数 = `min(直接子项中 .md 数量, 3)`，造型与层姿态不变。背层（第二层白卡、第三层
  露出的假横线）是纯装饰：不依赖任何文档数据，草图种子改为卡片路径哈希。
- 删除 `folder_docs_from_walk` / `collect_folder_docs` / `app.folder_docs` 整套递归 walk 与缓存；
  `GalleryEntry` 从扫描树直接派生 `front` 与 `layers`，卡片数据构建纯内存、无文件系统 I/O。

### 2.4 固定假缩略图占位 + 后台加载 + 渐隐渐显

- 缩略缓存未命中时**不再同步解析**：`ThumbStore::render` 只读缓存；未就绪渲染固定骨架占位
  （纯矢量、主题自适应、与真实缩略区同尺寸同裁剪，不读文档），后台线程解析成功后经
  `mpsc + waker` 回传插入缓存，记录就绪帧时钟 `revealed_at`。
- 就绪后交叉淡化：同一外层容器内，骨架层 `opacity(1-p)`、真实矢量缩略层 `opacity(p)`，
  `p = clamp((now - revealed_at) / 180ms)`，ease-out；动画期间 `ui.request_repaint()`；
  `reduce_motion` 直接 `p = 1`。不引入缩略位图。
- 离屏转场快照：`SnapshotApp` 复用同一 `ThumbStore`，但用主窗口帧时钟（`SnapshotState.now`）
  计算 `p`，`animate = !reduce_motion`，保证快照画面与主画面一致（不因离屏 Context 时钟停在 0
  而拍成骨架）。快照仍同步渲染。
- cpui 隐式 ID（P-032）：缩略外层固定声明骨架层 + 真实层两个兄弟容器，只用 opacity 驱动。
- 失败/空文档：保留现有居中图标占位（返回 false 由卡片绘制）。

### 2.5 转场离屏 target 空闲释放（顺带）

- `SNAPSHOT_TARGET` 保留复用，但记录最后使用时刻；`capture` 成功后预约 2 s 后一帧；
  帧首 `view_source` 检查空闲 ≥ 2 s 即释放 `Offscreen`（含主区像素缓冲 3.86 MB 与自带
  FontSystem/字形缓存）。再次转场需要时重建（一次性 ~18 ms 首帧，可接受）。

### 2.6 非目标

- 不引入缩略位图缓存；不改矢量缩略渲染管线与阅读排版比例；不做卡片拖拽/列表视图；不改图片
  `ImageCache` 内部状态机（只随目录清空）；不改设置页「显示」格式筛选；不新增依赖。

## 3. 实现落点

| 模块 | 改动 |
|---|---|
| `thumb/state.rs` | `ThumbStore` 增归属目录、`CachedDoc.revealed_at`；删除 TTL/空闲/`last_used` 续命逻辑与 `request_workspace`/同步 `load`；`render` 改状态机（骨架/真实淡入/失败）；`clear_all` 原地清文档+辅助缓存并取消在途；保留容量/字节上限与解析失败条目。 |
| `thumb/prefetch.rs` | 删除资料库展开/工作区递归预取分支；改为帧首绑定激活目录、比较期望任务列表、构建「根文档→文件夹前纸」有序任务并启动后台线程；收割结果写入 `docs`（设 `revealed_at=当前帧时钟`）；目录/列表变化与 mtime 节流失效重排。 |
| `thumb/skeleton.rs`（新） | 固定假缩略图骨架：纯矢量线条/块，主题 token 色，不依赖文档/标题；随 `ThumbParams` 的阅读样式缩放比例可选。 |
| `thumb/render.rs` / `scale.rs` | 真实缩略渲染保持；缩放不变。 |
| `thumb/mod.rs` | `ThumbLayer` 增 `now: Duration`、`animate: bool`。 |
| `gallery/card/mod.rs` | 文件夹卡缩略只画 `front`；`ThumbStore::render` 新签名；`ThumbLayer` 字段解构。 |
| `gallery/card/paper.rs` / `folder.rs` | `paint_folder` 按 `card.layers` 叠纸；`paint_paper` 前层取 `front` 标题，背层固定草图种子（卡片路径哈希），不接 `FolderDoc`。 |
| `gallery/data.rs` | `GalleryEntry` 携带 `front/layers`；`Card` 改 `front: Option<FolderDoc>` + `layers: u8`；删除 `collect_folder_docs/folder_docs_from_walk/walk_selected_files`；`card_data` 不再需要 `App`。 |
| `gallery/rebuild.rs` | `rebuild_cards_offline(entries)` 纯内存；不再写 `folder_docs`；`cards_for` 同步分支同步简化。 |
| `gallery/snapshot.rs` | `SnapshotState` 增 `now/animate`；`ThumbLayer` 新字段；`SNAPSHOT_TARGET` 记 `last_used`，`capture` 预约 2 s 后退场帧，`view_source` 帧首 `release_if_idle`；`CaptureFn`/`view_source` 取 `&mut Ui` 以能预约重绘。 |
| `gallery/mod.rs` | 构造 `ThumbLayer { now: elapsed, animate: !reduced }`；缩略图层调用参数同步。 |
| `app.rs` | 删除 `folder_docs` 字段与 `HashMap` 导入；新增 `catalog: Catalog`（初始空）+ `catalog_loaded: bool`（启动不读缓存，初始化行数控制在 600 行内）；上一轮 `App` 行数 599 需同步压行。 |
| `settings/settings_probe.rs` | 新增 `ensure_catalog_loaded(app, ui)`（后台读本地缓存走 `Slot::Catalog`）；`handle(Catalog)` 置 `catalog_loaded`；`poll` 在非「设置→模型」时释放 `catalog`（`catalog_loaded=false`）；保留现有刷新/断线复位逻辑。 |
| `settings/settings_provider.rs` | `render_models` 开头调用 `ensure_catalog_loaded`；加载中状态文案沿用现有 `catalog_loading` 状态（不新增文案）。 |
| `boot.rs` | `offscreen()` 不自动加载模型目录（`catalog_loaded` 置位为空目录，避免测试读真实用户缓存）。 |
| `examples/shot.rs` / `xtask/selfcheck.rs` | 宫格截图/自检等待后台解析与淡入完成（`--wait-ms` 驱动 `harness.advance`，帧时钟推进到淡入结束）；`perf_gallery` 先真实等待内容就绪再测稳定帧。 |
| 测试 | 重写 `thumb/state_tests.rs`、`thumb/prefetch.rs` tests；更新 `gallery` 相关行为测试等待后台；新增懒加载/离开释放/目录切换清空/顺序/文件夹前纸口径/骨架与淡入行为测试。 |
| 文档 | 本方案；`gallery-cards.md` §3.1/§3.3 纸源口径；`q-145` 标注被取代；roadmap 看板/决策日志；CHANGELOG；CONTEXT。 |

## 4. 边界与已知取舍

- 进入目录首帧全部卡片先显示骨架，随后按队列淡入；文件夹卡只在得到前纸路径后（扫描树同步给出）
  才入队，不会为了叠纸/缩略读其他文档。
- 切目录/离开宫格会清空当前目录缩略；再次进入重新解析并淡入（内存优先；单篇前纸重解析成本很小）。
- 骨架加载期间不做滚动预取（当前目录任务已按全目录直接子项排好）；超大目录超过上限的卡片停在
  骨架（后续滚动按需再排，记 backlog）。
- 淡入时间 180 ms 为初值，可随图像验收调；`reduce_motion` 直接显示。
- 模型目录首次进入「设置→模型」为后台加载，加载中沿用现有空目录文案与更新按钮状态（不新增 loading 文案）。
- `SNAPSHOT_TARGET` 空闲释放后再转场重建约 18 ms 一次性首帧；转场期间连续导航复用同一 target。

## 5. 自验与内存压力测试

1. 门禁：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
   `cargo test --workspace --locked`、`bash scripts/check-size`、`bash scripts/check-secrets`。
2. 新增/改写测试：
   - 缩略按目录：进入 gallery 首帧缓存为空+骨架；后台完成后只含当前目录根文档与文件夹卡前纸；
     子目录非前纸文档不缓存；进入子目录后旧目录缓存清空；离开宫格清空；切目录取消在途。
   - 顺序：解析任务顺序 = 根文档（当前排序）先于文件夹卡前纸；同一时刻根文档优先。
   - 文件夹卡：只取直接子项排序第一份 md（不递归）；叠层数 = min(直接 md 数,3)；背层不需文档。
   - 占位/淡入：未就绪画骨架且不请求动画帧；就绪后 progress 0→1 且动画期间请求重绘；
     `reduce_motion` 直接显示；快照用主帧时钟。
   - 模型目录：启动为空且不加载；进入「设置→模型」触发加载（单测用 `handle(ProbeEvent::Catalog)`）；
     离开设置释放；断线复位仍成立。
   - 转场 target：转场后空闲超时释放（`Harness::advance` 推进 2 s+ 后 Offscreen 槽为 None）。
   - 真实计时：`cargo run --release -p aimio-app --example shot -- --page gallery --wait-ms 1500 ...`
     截图自查；`cargo xtask selfcheck --shots --perf` 全通过。
3. 内存压力测试（`examples/mem_probe.rs`，离屏 Harness + 当前进程私有提交读取，不进发布产物）：
   - 场景：空页基线 / 模型页加载与离开释放 / Aimio-MD 目录宫格首帧与加载完成 /
     进入子目录与返回 / 连续 10 次进出目录与重绘 / 含多文件夹与大文档目录。
   - 输出每场景私有提交与工作集（MB）及帧耗时；断言：模型页离开后回落、反复进出不累积增长、
     稳定态私有提交不高于基线 + 阈值（记录实测值于本方案或报告）。
4. 所有者实机验收：安装版静止在宫格与 plinth 对比私有提交；进目录骨架→文档先→文件夹后淡入；
   切目录/回宫格清空后重新加载；进入模型页首次加载与离开回落。

## 6. 实施与实测记录（2026-12-18，AI 自检）

- 实现落点：`thumb/state.rs`、`thumb/prefetch.rs`、新 `thumb/skeleton.rs`、`thumb/mod.rs`、
  `gallery/{data,rebuild,snapshot,mod}.rs`、`gallery/card/{mod,folder,paper}.rs`、`app.rs`、
  `settings/{settings_probe,settings_provider}.rs`、`boot.rs`、`examples/{shot,perf_gallery,mem_probe}.rs`。
  模型目录：`App::new` 不读缓存；`render_models` 触发 `ensure_catalog_loaded`（后台读本地缓存，复用
  catalog 通道）；`settings_probe::poll` 在非「设置→模型」现场释放；`boot::offscreen` 目录视为已处理=空，
  不读真实用户缓存。
- 缩略：`ThumbStore` 绑定当前宫格目录；任务顺序 = 根文档（当前排序）→ 文件夹卡前纸（直接子项当前排序
  第一份，≤128 篇/12 MiB 预算）；切目录/离开宫格 `clear_all`（清文档+CodeSession/Math/Mermaid/Remote/
  ImageCache，generation 取消在途）；不再同步解析，未就绪固定骨架，就绪 180ms 交叉淡入（`reduce_motion`
  直接显示；快照沿用主画面帧时钟）；陈旧快照 target 2 s 空闲释放（每帧续约 `request_repaint_after`，
  收尾后由定时帧回收，释放约 3.9 MB 主区像素与离屏字体缓存）。
- 文件夹卡：`Card.front: Option<FolderDoc>` + `Card.layers`（直接 .md 数，≤3）；背层白卡/假横线草图
  种子 = 卡片路径哈希 + 层序号；删除 `folder_docs_from_walk`/`collect_folder_docs`/`app.folder_docs`。
- 新增测试：`gallery::thumb::prefetch`（根文档先→文件夹前纸、仅当前目录、进入子目录清旧缓存、离开宫格
  清空）；`gallery::thumb::state`（骨架不请求动画帧、180ms 淡入/reduce_motion、失败条目、retain/clear/
  字节上限）；`gallery::data`（直接子项排序第一前纸、不递归、层数≤3）；`settings_probe`（启动空/离开
  模型分区释放）；`gallery::snapshot`（空闲 target 释放、新鲜保留）。
- 门禁：`cargo xtask selfcheck --shots --perf` 全通过（fmt/clippy/check/test/check-size/check-secrets/
  长文 p95 1.7ms/宫格 steady p50 11.3 p95 12.5 max 12.7ms < 16.7ms/9 页离屏自检图）；离屏宫格自检图
  与 Aimio-MD 目录截图目测真实缩略图正常（文件夹卡前纸/白卡/假横线符合新口径）。
  首轮并行全量测试时既有 `layout::translation_refills_translated_text` 因 5s 等待超时失败 1 次；
  单跑与随后 `cargo xtask selfcheck` 全量通过（已有并行竞态/负载超时，非本轮改动引入）。
- 内存压力测试（release，`cargo run -q --release -p aimio-app --example mem_probe -- --all
  <Aimio-MD 工作区>`，离屏 Harness 私有提交 / 工作集 MB）：
  - `empty` 6.93 / 15.45；`gallery`（Aimio-MD 根目录，当前目录视图）14.89 / 26.63（较空页 +7.96）；
    `cycle`（40 文档根 + 40 文档子目录 × 10 次进出）root 11.50 → 稳态 inside 16.55→18.18、outside
    17.34→18.19、after_leave 17.44，**growth 0.66 MB（限值 2.5，PASS）**，10 次进出无持续累积。
  - 对比 Q-158 前同款离屏对照（无 catalog）：Aimio-MD 宫格 36.0–36.8 MB → **14.89 MB（约 −21 MB）**；
    模型目录懒加载另移出约 9 MB 常驻（启动峰值 31 MB 不再出现于启动/普通浏览）。
  - 限制：离屏 Harness 含整窗离屏缓冲且无真实窗口 renderer，绝对值不等同安装版；真实窗口对照
    （与 plinth 同屏静止私有提交）留待所有者实机验收。
