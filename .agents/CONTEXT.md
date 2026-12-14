# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-14(会话主题:**Q-101/Q-102 细节批次:自绘三点、侧栏开关、设置入口与返回同槽**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1 UI 功能面已落地,所有者实机验收阶段
  (清单 `docs/design/specs/phase-1/acceptance.md`);宫格手感与审计 08 修复批次已验收。
- **Q-100 完成(2026-12-14)**:aimio-app 54 个平铺文件 → 9 组 + 入口层,纯 `git mv` + 路径改写,
  零行为变化。组根统一 `mod.rs`;跨组引用 `crate::<组>::<模块>`。
- **Q-101 / Q-102 进行中(待所有者实机目测)**,已交付的细节:
  - 卡片:方角影子 → 圆角纸形柔和阴影;文档卡悬停上浮 4 + 弹簧(300/24);按钮 20px
    (文档卡 ⋯ 右上、文件夹卡 +/⋯ 右下);文档卡取消 +,只留 ⋯;文档卡 → 阅读页 Enter 转场。
  - ⋯ 三点:官方 `More` 在 11~15px 下半径不足 1px;组件层(`icon_button` / `toolbar_button`)
    改用透明 1×1 位图占住图标位 + 按按钮尺寸自绘三点(间距 7/24、半径下限 1.1);卡片按钮
    同款自绘。顶栏「更多」、服务卡「更多」一并生效。
  - 侧栏开关:窗口左上固定、自绘(圆角框 14 + 竖线 + 方向三角,展开 ◀ / 收起 ▶,切换零位移);
    宫格收起时隐藏添加文件夹;收起时动作组与面包屑间加发丝竖线;悬停为圆形气泡。
  - 设置入口:底部留 12、行内左内距 12,16px 图标中心 x=27.5 与左上开关同一竖线;设置页
    「← 返回」移到左下的同一槽位(同图标尺寸 / 同整行悬停高亮),左上动作组只留侧栏开关。
- 测试基线:app 53 + 布局 28;`cargo test --workspace --locked` 全绿。
- 版本控制:本地 git(main);无远端;无 tag。最新提交见 git log。

## 上一轮完成了什么(3~5 条)

- 自绘侧栏开关 + 收起态顶栏(隐藏添加、发丝竖线)提交 `8bfa55c`。
- 侧栏底部设置入口上移 12 并与开关对齐,提交 `39b27ef`。
- 设置页返回入口移到左下与设置入口同槽,提交 `70ce0f9`。
- 卡片 ⋯ 按按钮尺寸自绘,提交 `ac92a56`;顶栏 / 服务卡「更多」同一处理,提交 `aad9d3b`。
- shot 对照(宫格/文档/设置 × 开合、悬停、菜单弹出)+ 门禁全绿。

## 下一步(下会话从这里开工)

1. **等所有者实机目测 Q-101 / Q-102**:三点粗细与间距、侧栏开关框大小与三角方向、
   设置入口 / 返回槽位、收起态「开关 → 竖线 → 面包屑」间距。
2. **动效组件化(Q 轨)**:`ui/motion` 拆 `spring` / `presence`;时长规格表;宫格弹簧常数与
   `CardSpring` 归 `gallery`;侧栏/目录改用 `Presence`。
3. **卡片按钮参数化**:`card_view` 的 + / ⋯ 动作集合可为空,为第二场景做准备。
4. **转场骨架与快照来源解耦**:按「视图键 + 快照渲染函数」拆,第二场景(仓库详情)要用。
5. **布局过渡 pilot**:先 `examples/motion_lab.rs` 调手感,再归一 `ui/motion/layout.rs`。
6. **接入 `reduce_motion`**:配置项待所有者拍板;弹簧也要瞬间到目标。
7. Phase-1 验收清单继续;Q-098 等外部条件。

## 未决问题

- **Q-098 外部条件**:CI 仍 ubuntu + `F:/` cpui 路径;更新源仍是原项目地址。等远端/地址确认。
- **aimio-update 未接线 + `image_agent` 零消费者**(M6 backlog)。
- cpui 的 `ui.image` 真实转场帧不渲染(已用 `custom_area` 绕过);Switch 场景树行 press 不可达。
- 翻译链路:分屏滚动同步、译文视图滚动目录高亮。
- 目录面板 docked 需 ≥1660 宽;models.dev 首次为空;预览 SVG / 远程图片网络策略。
- **设置页返回入口宽度固定 256**(设置导航固定 280):文档侧栏拖宽后两者不同宽,
  是否跟 `app.sidebar_width - 24` 走待所有者决定。
- **是否新增 crate**(workspace / document_trail / file_ops_fs → `aimio-workspace`):触发条件为
  第二入口 / 复用方 / 独立发布;批准前不做。
- **第二场景(项目仓库管理)**:后期规划;Git 集成属新依赖 / 网络,届时先写 ADR。
- **briefs 超软上限**(78 > 30):该开一轮对齐会话,沉淀进 docs/ 后清理。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **目录分区规则**:组根 `mod.rs`;组内 `pub(crate) mod`;跨组 `crate::<组>::<模块>`;
  组内相对引用优先 `super::`。新文件先归既有组。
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
