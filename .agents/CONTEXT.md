# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**Phase-2 规划落盘——动效标准库组件化与布局过渡 pilot**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1 UI 功能面已落地,所有者实机验收阶段
  (清单 `docs/design/specs/phase-1/acceptance.md`);宫格手感与审计 08 修复批次已验收。
- **审计 10(2026-12-15)**:按 `ponytail-audit` 技能完成第三轮全仓只读审查,报告落盘
  [research/10-ponytail-audit-2026-12-15.md](../docs/design/research/10-ponytail-audit-2026-12-15.md):
  5 Must + 10 Should + 5 Nice 合集;审计时门禁基线 test 273 / fmt / clippy / size / secrets 全绿。
- **Q-109~Q-112 已完成**(提交 `1e2d590`):5 条 Must 全修——选区翻译跨文档落地(清
  `selection_rx` + 内容快照校验)、config version 类型坏走 `.json.bad`、查找非重叠匹配、
  rename/move 后 `cache_file` 跟走(顺带修 `map_path` 尾分隔符哈希分叉)、`poll_translation`
  Disconnected 收尾;translate 库五处(prune 保护 fallback、坏缓存隔离 `.json.bad`、免费源
  字节口径统一、SSE error/4xx body 透出、1MB 上限);代理探测按状态码加严 + 输入防抖 +
  下载超限报错。门禁 test 318 全绿后提交。
- **Q-113 / Q-114 已完成**(未提交,工作树待本轮最终提交):性能五处(标题缓存 6 失效点、
  `same_path` 写法快速路径、字数挂变更点、宫格缓存按栈链回收、providers 免每帧 clone);
  精简批次(i18n 407→337 删 70 确死 key、`node_at`/`block_at` 收缩 `pub(crate)`、
  `Prepared` re-export 移除、缓存路径 Windows 归一、recent 归一键、rail_opacity 收敛、
  `fill` 注入修复、启动清 `*.aimio-tmp`、`root_label` 合一、快捷键冲突拒绝并提示、
  `catalog_loading` 漏清补全);**行数门禁拆分**:config/lib.rs 744→589+`paths`+`preset`,
  free/markup.rs 630→540+`markup/inline`(API 经 re-export 保持不变)。
- 本轮新增测试 30+ 个(复现测试先行,红→绿);pitfalls 新增 P-013(收割器自愈漂移)、
  P-014(路径派生状态不同步 + 尾分隔符哈希分叉)。
- 最终门禁:`cargo test --workspace --locked` 309 例全绿;fmt / clippy(0 告警)/
  check-size(通过,2 项既有提醒)/ check-secrets 通过。
- **Phase-2 规划定稿(2026-12-15)**:re-grilling 三轮收敛,方案落
  [plans/phase-2-motion-kit.md](../docs/design/plans/phase-2-motion-kit.md);
  范围 = W1 动效标准库组件化(`ui/motion/` 拆 `mod.rs`/`spring.rs`/`presence.rs`、宫格常数与
  `CardSpring` 归 `gallery/motion.rs`、Presence 接入侧栏/目录、`reduce_motion` 外观页开关)+
  W2 第二场景前置(卡片悬停按钮参数化、转场骨架按「视图键+快照渲染函数」解耦)+
  W3 布局过渡 pilot(`motion_lab` 原型由所有者目测定参 → `ui/motion/layout.rs` → 宫格接入)+
  W4 债务小批次(Q-115 i18n app 侧归一 / Q-116 删 `node_at`/`block_at` / Q-117 免费源 4xx body
  透出)。不做:仓库管理本身(Git/网络另立 ADR)、读 Windows 系统减动效偏好、发布与 Q-098;
  Phase-1 验收清单所有者并行收尾。
- 版本控制:本地 git(main);无远端;无 tag。最新提交见 git log。

## 上一轮完成了什么(3~5 条)

- 审计 10 报告落盘并登记 design/README.md(`73ec5b3`),看板建 Q-109~Q-114 六行任务单。
- 第一波三包并行(translate 库 / config+update / app 后台与数据完整性),验收后提交 `1e2d590`。
- 第二波 app 性能五处 + 第三波 i18n/md/translate 精简与 config/app 收尾小项,逐包验收。
- 行数门禁触发两文件拆分,按职责切分(API 不变,测试全绿)。
- 收尾:看板结单、CHANGELOG 批次条目、P-013/P-014 沉淀、本卡重写。

## 下一步(下会话从这里开工)

按 **Phase-2 合同** [plans/phase-2-motion-kit.md](../docs/design/plans/phase-2-motion-kit.md) 推进(开工前重读 §2 工作单元与 §3 方案要点):
1. **W1 动效标准库组件化**:`ui/motion/` 拆 `mod.rs`(规格表+预设)/`spring.rs`/`presence.rs`;
   宫格弹簧常数与 `CardSpring` 归 `gallery/motion.rs`;侧栏/目录接入 `Presence`;
   `reduce_motion` 配置 + 外观页可见开关 + 全链路即时终态。
2. **W2 第二场景前置**:`card_view` 悬停按钮动作集合参数化(可为空);
   `transition.rs` 按「视图键 + 快照渲染函数」解耦,Enter 360/Exit 340/Switch 280 与连点降级不回归。
3. **W3 布局过渡 pilot**:`examples/motion_lab.rs` 原型(含简化卡第二调用者)→ 所有者目测定手感参数 →
   `ui/motion/layout.rs` + 离屏布局测试 → 宫格接入(列数滞后带/窗口拉伸/增删卡/反向/滚动锚定)。
4. **W4 债务小批次**:Q-115 i18n app 侧归一 / Q-116 删 `node_at`/`block_at` / Q-117 免费源 4xx body 透出。
5. Phase-1 验收清单继续由所有者勾选(并行,不阻塞);Q-098 等外部条件;
   审计 10 修复批次实机抽验(翻译/查找替换/rename 缓存/代理自动检测)。

## 未决问题

- **Q-098 外部条件**:CI 仍 ubuntu + `F:/` cpui 路径;更新源仍指原项目仓库
  (`aimio-update/src/github.rs:15`,接线前必须改,否则会把用户替换成原版 Aimio)。
- **Phase-2 已接单**:i18n app 侧归一(Q-115)、删 `node_at`/`block_at`(Q-116)、
  免费源 4xx body 透出(Q-117)已从本未决区移入看板 §1.1;i18n 宏级 CI 消费检查仍在 backlog。
- cpui 的 `ui.image` 真实转场帧不渲染(已用 `custom_area` 绕过);Switch 场景树行 press 不可达。
- 翻译链路:分屏滚动同步、译文视图滚动目录高亮。
- 目录面板 docked 需 ≥1660 宽;models.dev 首次为空;预览 SVG / 远程图片网络策略。
- **设置页返回入口宽度固定 256**(设置导航固定 280):是否跟 `app.sidebar_width - 24` 走待所有者决定。
- **是否新增 crate**(workspace / document_trail / file_ops_fs → `aimio-workspace`):触发条件为
  第二入口 / 复用方 / 独立发布;批准前不做。
- **briefs 超软上限**(95 > 30)与 tmp/ 文件数(56 > 20):该开一轮对齐会话沉淀进 docs/ 后清理。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **收割器自愈(P-013)**:后台收割循环新增时对照 `grep TryRecvError`,Disconnected 分支必须
  清通道 + 清该链路**全部**在途标志(逐一数;`busy` / `catalog_loading` 曾两次漏)。
- **路径派生状态(P-014)**:新增派生字段必须在 `rewrite_path_prefix` 登记映射;路径进哈希前
  必须归一;禁止 `join("")`(尾分隔符让 PathBuf 相等、字符串哈希分叉)。
- **目录分区规则**:组根 `mod.rs`;组内 `pub(crate) mod`;跨组 `crate::<组>::<模块>`;
  组内相对引用优先 `super::`。新文件先归既有组(本轮 config 新增 `paths`/`preset`、
  translate 新增 `free/markup/inline` 均按职责挂组)。
- **图标**:官方 `IconName::More` 在 13~15px 不可见,组件层已替换为自绘三点(见 icon-system §3);
  不要删掉透明 1×1 占位位图——它撑住按钮盒与悬停区域。
- **自绘图标用 absolute 层**:`ui.column().absolute().left(0).top(0).w(盒).h(盒)` 内放
  `ui.canvas(Sizing::FILL, Sizing::FILL).pointer_events_none()`,绘制按 `p.size()` 居中;
  悬停色在闭包里读 `response.hovered()`(每帧重绘)。
- **动效归一判据**:≥2 场景调用 → 归一;单场景定制 → 留业务组。卡片动效属 `gallery` 组件
  (第二场景复用);`ui/motion` 不带业务参数。
- **动效两类驱动**:cpui `animate_with`(首帧终态、自动重绘、`theme.motion=0` 关闭);
  `Spring`(自管 dt clamp、未收敛 `request_repaint`、reduce 时直接到目标)。
- **转场快照 = 窄状态克隆 + custom_area/paint**(P-006);转场时钟用 `ui.elapsed` 帧时钟。
- **弹簧手感唯一真源 = gallery-cards §5.1**;调手感先改表再改常量;守门测试锁回落过冲 < -0.15。
- **provider 随配置重建**:配置写回必须走 `refresh_translation_engine`;防抖类输入
  (代理地址 0.3s)切页/关窗要有落盘兜底。
- **链接打开禁止回 shell**:仅 http/https/mailto,Windows 走 rundll32。
- **查找命中非重叠语义**:命中后跳到 hit_end;`FindState` 靠 `snapshot` 重算,切文档清空。
- **缓存落盘 2s 节流**:停止 / 末批 / 切文档 / 关窗 / 导出 / **rename/move 迁移前**立即写;
  坏缓存隔离 `.json.bad`(translate 与 config 同款惯例)。
- **解析 / 扫描单在途**:只置 pending,不覆盖 rx;落地补跑;Disconnected 自愈。
- **宫格行窗口化**:依赖上一帧 `gallery_scroll` 与 `row_stride`;改网格尺寸同步空行占位。
- **并行测试共享 static(P-010)**:转场快照是进程级 `SNAPSHOT`,测试用 `TRANSITION_LOCK` 串行。
- **诊断日志共用坑(P-008)**:`%TEMP%\aimio-md-debug.log` 实机与测试都写;分析前核对来源。
- **滚动条安全距离标准(layout-standards)**:内容页边距 ≥ 滚动条右距(6)+条最宽(10)+安全
  距离;全局最小 18、推荐 22–24。滚动条右距是布局实测定值,cpui 升级后按公式重算并更新表。
- **cpui 对话框的取消(P-012)**:`dialog_dismissed` 只在 dialog 声明的同一帧有效(每帧清空),
  必须在声明之后问;弹窗里的选项列表用普通按钮,`menu_item` 在菜单外不响应点击。
- **cpui 是 path 依赖(P-011)**:`F:/Warehouse/Github/cpui` 工作树被外部更新会直接改变构建;
  升级 cpui 走独立任务(核对 API diff → 改调用点 → 门禁),不要顺手更新。
- **后台纪律**:`std::thread` + `mpsc` + `ui.waker()`,禁 tokio。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
