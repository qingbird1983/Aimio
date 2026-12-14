# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-14(会话主题:**Q-100 aimio-app 目录分区完成;模块分区 / 动效标准库定稿**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1 UI 功能面已落地,所有者实机验收阶段
  (清单 `docs/design/specs/phase-1/acceptance.md`);宫格手感与审计 08 修复批次已验收。
- **Q-100 完成(2026-12-14)**:aimio-app 54 个平铺文件 → 9 组 + 入口层,纯 `git mv` + 路径改写,
  零行为变化。组根统一 `mod.rs`;跨组引用 `crate::<组>::<模块>`。门禁全绿:
  app 53 + 布局 26 + 其余各 crate 测试全过;fmt / clippy / check-size / check-secrets 全绿。
- **设计定稿(2026-12-14)**:
  - `architecture/02` 模块分区:9 组职责、依赖规则、替换接缝(解析 / 翻译源 / 排版 / 表格 /
    代码 / 公式 / 绘制)。
  - `architecture/03` 动效标准库:驱动原语 / 预设 / 场景三层;归一判据;第二场景(项目仓库管理)
    复用卡片完整动效与 Enter/Exit 转场;布局过渡(网格重排)先原型后归一。
  - `research/09` 后端职责排查:可外移仅工作区/路径域约 510 行;其余与 App/waker 强耦合,
    暂不拆 crate。
- 测试基线:app 53 + 布局 26;`cargo test --workspace --locked` 全绿。
- 版本控制:本地 git(main);无远端;无 tag。最新提交见 git log。

## 上一轮完成了什么(3~5 条)

- 排查 aimio-app 54 文件的后端职责与动效分布,产出 research/09。
- 定稿 architecture/02(模块分区)与 03(动效标准库);确认第二场景与布局过渡设计。
- 执行 Q-100:9 组 + 入口层目录迁移;路径改写 319 处;`super::` 核对后零改动。
- 门禁全绿;CHANGELOG / AGENTS.md / roadmap / 本卡同步。

## 下一步(下会话从这里开工)

1. **动效组件化(Q 轨,建议先做)**:`ui/motion` 拆 `spring` / `presence`;时长规格表;
   宫格弹簧常数与 `CardSpring` 归 `gallery`;侧栏/目录改用 `Presence`。
2. **卡片按钮参数化**:`card_view` 的 + / ⋯ 动作集合可为空,为第二场景做准备。
3. **转场骨架与快照来源解耦**:按「视图键 + 快照渲染函数」拆,第二场景(仓库详情)要用。
4. **布局过渡 pilot**:先 `examples/motion_lab.rs` 调手感(阈值 / 滞后 / 目标跟随 / 缩放),
   再归一 `ui/motion/layout.rs`,宫格接入后用仓库宫格验证不改组件内部。
5. **接入 `reduce_motion`**:配置项待所有者拍板;弹簧也要瞬间到目标。
6. Phase-1 验收清单继续;Q-098 等外部条件。

## 未决问题

- **Q-098 外部条件**:CI 仍 ubuntu + `F:/` cpui 路径;更新源仍是原项目地址。等远端/地址确认。
- **aimio-update 未接线 + `image_agent` 零消费者**(M6 backlog)。
- cpui 的 `ui.image` 真实转场帧不渲染(已用 `custom_area` 绕过);Switch 场景树行 press 不可达。
- 翻译链路:分屏滚动同步、译文视图滚动目录高亮。
- 目录面板 docked 需 ≥1660 宽;models.dev 首次为空;预览 SVG / 远程图片网络策略。
- **是否新增 crate**(workspace / document_trail / file_ops_fs → `aimio-workspace`):触发条件为
  第二入口 / 复用方 / 独立发布;批准前不做。
- **第二场景(项目仓库管理)**:后期规划;Git 集成属新依赖 / 网络,届时先写 ADR。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **目录分区规则**:组根 `mod.rs`;组内 `pub(crate) mod`;跨组 `crate::<组>::<模块>`;
  组内相对引用优先 `super::`。新文件先归既有组。
- **动效归一判据**:≥2 场景调用 → 归一;单场景定制 → 留业务组。卡片动效属 `gallery` 组件
  (第二场景复用);`ui/motion` 不带业务参数。
- **动效两类驱动**:cpui `animate_with`(首帧终态、自动重绘、`theme.motion=0` 关闭);
  `Spring`(自管 dt clamp、未收敛 `request_repaint`、reduce 时直接到目标)。
- **转场快照 = 窄状态克隆 + custom_area/paint**(P-006);转场时钟用 `ui.elapsed` 帧时钟。
- **弹簧手感唯一真源 = gallery-cards §5.1**;调手感先改表再改常量;守门测试锁回落过冲 < -0.15。
- **provider 随配置重建**:配置写回必须走 `refresh_translation_engine`。
- **链接打开禁止回 shell**:仅 http/https/mailto,Windows 走 rundll32。
- **查找命中靠 `FindState.snapshot`**:内容变化重算;切换 / 清空文档 reset。
- **缓存落盘 2s 节流**:停止 / 末批 / 切文档 / 关窗 / 导出立即写。
- **解析 / 扫描单在途**:只置 pending,不覆盖 rx;落地补跑。
- **宫格行窗口化**:依赖上一帧 `gallery_scroll` 与 `row_stride`;改网格尺寸同步空行占位。
- **并行测试共享 static(P-010)**:转场快照是进程级 `SNAPSHOT`,测试用 `TRANSITION_LOCK` 串行。
- **诊断日志共用坑(P-008)**:`%TEMP%\aimio-md-debug.log` 实机与测试都写;分析前核对来源。
- **cpui 是 path 依赖(P-011)**:`F:/Warehouse/Github/cpui` 工作树被外部更新会直接改变构建;
  升级 cpui 走独立任务(核对 API diff → 改调用点 → 门禁),不要顺手更新。
- **后台纪律**:`std::thread` + `mpsc` + `ui.waker()`,禁 tokio。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
