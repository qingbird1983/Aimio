# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**Phase-2 W3 布局过渡落地并通过所有者实机验收:槽位模型 / `ui/motion/layout.rs` + `gallery/layout.rs` / 手感很好**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1 所有者实机验收**通过**(§1~§10 基本通过;
  唯一未验 §10 卸载式清理 blocked——未安装过,暂缓;清单 `docs/design/specs/phase-1/acceptance.md`)。
- Phase-2 范围(2026-12-15 定稿):W1 动效标准库组件化、W2 第二场景前置、W3 布局过渡 pilot、
  W4 债务批次 Q-115~Q-117;不做仓库管理本身 / Windows 系统减动效偏好 / 发布与 Q-098。
  合同 [phase-2-motion-kit.md](../docs/design/plans/phase-2-motion-kit.md)。
- **Phase-2 进度**:
  - W1 ✅ `ae78437`:动效标准库拆 `ui/motion/{mod,spring,presence}` + `gallery/motion.rs`;
    侧栏/目录/设置导航接入 `Presence`;`reduce_motion` 配置 + 外观页开关 + 全链路即时终态;
    2026-12-15 所有者实机测试「减少动效」有效(关闭动效生效)。
  - W2 ✅ `c24772c`:卡片按钮 `CardButtons { new, more }` 参数化;转场骨架 `ViewKey` +
    `ViewSource { key, main, capture }` 场景无关;宫格快照来源移 `gallery/snapshot.rs`。
  - W3 ✅ **2026-12-15 所有者实机验收通过(手感很好)**:
    - 原型 `examples/motion_lab.rs` 经所有者实机确认「感觉对了」,定稿 **k=300 / c=40 /
      滞后带=24px**;无限画布式槽位模型:槽位按 `(col,row)` 存活,跨列断点既有槽位整体
      回缩/放大、新槽位右侧滑入、旧槽位右侧滑出;内容固定字号直排(无整卡缩放);同列排序/
      增删瞬时替换;仅文件夹↔文档类型切换做 0.18s 交叉淡化;`reduce_motion` 直接终态。
    - 实现:`ui/motion/layout.rs`(`LayoutSpec` + `hysteresis_cols` + `Slide`,`Spring::step_tol`);
      `gallery/layout.rs`(槽位状态机、单轴卡宽弹簧、可见行窗口化、类型淡化、`State` 挂
      `App::gallery_layout`);`gallery/mod.rs` 绝对定位槽位渲染 + 旧卡 ghost 按自身卡型
      高度底对齐;`gallery/card/mod.rs` 新增 `card_ghost`;`Card`/`FolderDoc`/`PreviewLine`
      派生 `PartialEq`。
    - 自检:`gallery/layout.rs` 单测 4 例(2→3 列滑入/滑出/文件夹→文档淡化、滞后带、reduced、
      同列排序瞬切);`tests/layout.rs::gallery_resize_across_columns_reflows_and_returns`
      (1440 4 列 → 800 2 列 → 回 4 列);原宫格布局/转场/悬停测试全绿。
    - 验收:所有者拖窗确认 2↔3↔4 列、反向、槽位回缩/滑入/滑出与滚动锚定正常,合同 A6 已勾选;
      阶段报告 `docs/design/specs/phase-2/report.md` 已定稿。
  - W4 ✅ `c4fe24f`:Q-115 i18n app 侧归一 / Q-116 删 `node_at`/`block_at` / Q-117 免费源 4xx body 透出。
- **当前门禁(2026-12-15)**:`cargo fmt --check` / `clippy --workspace --all-targets -D warnings` /
  `cargo check --workspace --all-targets` / `cargo test --workspace --locked`(app lib 91 +
  layout 31 全绿)/ `check-size` 通过(仅 briefs/tmp 既有提醒)/ `check-secrets` 通过。
- 版本控制:本地 git(main);无远端;无 tag。最新提交见 git log。

## 上一轮完成了什么(3~5 条)

- W3 真实宫格接入:槽位状态机 + 绝对定位渲染 + 右侧滑入/滑出 + 文件夹↔文档交叉淡化 +
  reduce_motion 即时终态。
- W3 验证:槽位状态机单测 4 例 + 真实宫格 resize 离屏布局测试 1 例,既有测试全绿。
- 文档同步:`architecture/03-motion-library.md`(实现落位/参数/验证)、
  `architecture/02-app-modules.md`(目录树)、`docs/design/ui/pages.md`(外观开关 + 宫格 W3)、
  `phase-2-motion-kit.md`(W3 落位/A5 记录/风险已定)、roadmap Phase-2 行、CHANGELOG,
  阶段报告 `docs/design/specs/phase-2/report.md`(已按所有者实机验收定稿)。

## 下一步(下会话从这里开工)

1. **W3 已验收完成**(A5/A6 通过,手感很好);若后续回归出现拉窗视口跳动,再在
   `gallery/layout.rs`/`gallery::render` 补显式滚动锚定(architecture/03 风险条)。
2. **Phase-2 已收尾**:合同 A1~A9 全部通过(A3 减少动效开关与 A6 宫格手感均经所有者实机确认);
   阶段报告已定稿。
3. **下一阶段规划**:Phase-2 可结项,具备进入 Phase-3 规划的条件;发布准备仍受 Q-098 外部条件
   (CI cpui 路径、更新源指向原项目)阻塞,需所有者决策。Phase-1 报告待补(不阻塞)。
4. Phase-1 验收清单继续由所有者勾选(并行);审计 10 实机抽验(翻译/查找替换/rename 缓存/代理)。

## 未决问题

- **W3 手感 / 滚动锚定已验收**:2026-12-15 所有者确认手感很好、拉窗与滚动后重排不跳;
  未写显式锚定,后续回归若跳动再补(architecture/03 风险条已记)。
- **Phase-1 卸载式清理**未验(blocked):本项目尚未安装过,待首次安装后补验,暂缓不判失败;
  Phase-1 报告仍待补(不阻塞 Phase-2)。
- **Q-098 外部条件**:CI 仍 ubuntu + `F:/` cpui 路径;更新源仍指原项目仓库
  (`aimio-update/src/github.rs:15`,接线前必须改,否则会把用户替换成原版 Aimio)。
- **W3 参数**:k=300 / c=40 / 滞后带=24px;`reduce_motion` 即时终态;不做 `Spring<N>` 多轴
  (单轴卡宽弹簧,纸高/行高按比例派生);不做卡片按 id 飞行/排序动画。
- i18n 宏级 CI 消费检查仍在 backlog;cpui `ui.image` 真实转场帧不渲染(已用 `custom_area` 绕过);
  Switch 场景树行 press 不可达。
- 翻译链路:分屏滚动同步、译文视图滚动目录高亮。
- 目录面板 docked 需 ≥1660 宽;models.dev 首次为空;预览 SVG / 远程图片网络策略。
- **设置页返回入口宽度固定 256**(设置导航固定 280):是否跟 `app.sidebar_width - 24` 走待所有者决定。
- **是否新增 crate**(workspace / document_trail / file_ops_fs → `aimio-workspace`):触发条件为
  第二入口 / 复用方 / 独立发布;批准前不做。
- **briefs 超软上限**(95 > 30)与 tmp/ 文件数(57 > 20):该开一轮对齐会话沉淀进 docs/ 后清理。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **布局过渡槽位模型**:槽位按 `(col,row)` 存活;同列排序/增删瞬时替换,仅 folder↔doc
  类型变化记 `fade_from`;跨列断点新槽位 `Slide::entering`、旧槽位 exiting 滑出;ghost 旧卡
  须按自身卡型高度底对齐;`LayoutSpec` 是参数唯一真源(与 architecture/03 同步)。
- **收割器自愈(P-013)**:新增后台收割循环对照 `grep TryRecvError`,Disconnected 必须清通道 +
  清该链路全部在途标志(`busy`/`catalog_loading` 曾漏)。
- **路径派生状态(P-014)**:新增派生字段在 `rewrite_path_prefix` 登记;路径进哈希前归一;
  禁 `join("")`(尾分隔符让 PathBuf 相等、字符串哈希分叉)。
- **目录分区规则**:组根 `mod.rs`;组内 `pub(crate) mod`;跨组 `crate::<组>::<模块>`。
  本轮 W3 新增 `ui/motion/layout.rs` 与 `gallery/layout.rs`。
- **图标**:官方 `IconName::More` 13~15px 不可见,组件层已自绘三点;不删透明 1×1 占位位图。
- **自绘图标用 absolute 层**:absolute + `canvas.pointer_events_none()`,悬停色闭包内读 response。
- **动效边界**:`ui/motion` 不读 `App`/`Card`;`reduced` 由场景传(`App.config.reduce_motion`);
  `theme.motion=0` 只关时长类;弹簧/Presence/转场/布局过渡均须显式判断 reduce。
- **转场快照 = 窄状态克隆 + custom_area/paint**(P-006);转场时钟用 `ui.elapsed` 帧时钟。
- **弹簧手感唯一真源 = gallery-cards §5.1**;调手感先改表再改常量;守门测试锁回落过冲 < -0.15。
- **provider 随配置重建**:配置写回走 `refresh_translation_engine`;防抖输入切页/关窗要落盘兜底。
- **链接打开禁回 shell**:仅 http/https/mailto,Windows 走 rundll32。
- **查找命中非重叠语义**:命中后跳 hit_end;`FindState` 由 `snapshot` 重算,切文档清空。
- **缓存落盘 2s 节流**:停止/末批/切文档/关窗/导出/rename-move 迁移前立即写;坏缓存隔离 `.json.bad`。
- **解析/扫描单在途**:只置 pending 不覆盖 rx;落地补跑;Disconnected 自愈。
- **宫格行窗口化**:W3 起由 `gallery/layout.rs` 按上一帧 `gallery_scroll` 与动画 `row_stride`
  维护可见行槽位;`gallery/mod.rs` 用 `frame.content_h` 占位 + 绝对定位槽位。
- **并行测试共享 static(P-010)**:转场快照进程级 `SNAPSHOT`,测试用 `TRANSITION_LOCK` 串行。
- **诊断日志共用坑(P-008)**:`%TEMP%\aimio-md-debug.log` 实机与测试都写;分析前核对来源。
- **滚动条安全距离(layout-standards)**:内容页边距 ≥ 滚动条右距(6)+最宽(10)+安全距离;
  全局最小 18、推荐 22–24;cpui 升级后按公式重算。
- **cpui 对话框取消(P-012)**:`dialog_dismissed` 只在 dialog 声明同帧有效;弹窗选项用普通按钮。
- **cpui 是 path 依赖(P-011)**:`F:/Warehouse/Github/cpui` 工作树外部更新会改变构建;升级另走任务。
- **后台纪律**:`std::thread` + `mpsc` + `ui.waker()`,禁 tokio。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
