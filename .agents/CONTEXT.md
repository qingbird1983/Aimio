# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**网络代理设置反馈优化(自动检测可见 + 测试连通性)**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1 UI 功能面已落地,所有者实机验收阶段
  (清单 `docs/design/specs/phase-1/acceptance.md`);宫格手感与审计 08 修复批次已验收。
- **Q-100 完成(2026-12-14)**:aimio-app 54 个平铺文件 → 9 组 + 入口层,纯 `git mv` + 路径改写,
  零行为变化。组根统一 `mod.rs`;跨组引用 `crate::<组>::<模块>`。
- **Q-101 / Q-102 已验收(2026-12-14 所有者实机通过)**,交付的细节:
  - 卡片:方角影子 → 圆角纸形柔和阴影;文档卡悬停上浮 4 + 弹簧(300/24);按钮 20px
    (文档卡 ⋯ 右上、文件夹卡 +/⋯ 右下);文档卡取消 +,只留 ⋯;文档卡 → 阅读页 Enter 转场。
  - ⋯ 三点:官方 `More` 在 11~15px 下半径不足 1px;组件层(`icon_button` / `toolbar_button`)
    改用透明 1×1 位图占住图标位 + 按按钮尺寸自绘三点(间距 7/24、半径下限 1.1);卡片按钮
    同款自绘。顶栏「更多」、服务卡「更多」一并生效。
  - 侧栏开关:窗口左上固定、自绘(圆角框 + 竖线 + 方向三角,坐标按 15px 图标档,展开 ◀ /
    收起 ▶,切换零位移);宫格收起时隐藏添加文件夹;收起时动作组与面包屑间加发丝竖线。
  - 设置入口:底部留 12、行内左内距 12,16px 图标中心 x=27.5 与左上开关同一竖线;设置页
    「← 返回」移到左下的同一槽位(同图标尺寸 / 同整行悬停高亮),左上动作组只留侧栏开关。
- **Q-103 / Q-104 / Q-105 已验收(2026-12-14 所有者实机通过)**:
  - 空态(尚未打开文档)顶栏:布局分段 / 翻译 / 更多整组隐藏,右侧只留窗控;左侧仍是
    侧栏开关 + 添加文件夹。
  - 文件操作对话框:取消 / Esc / 点遮罩都能退出(含未保存三选、导出覆盖、清缓存);
    移动面板目录改普通按钮(菜单项在 dialog 内不响应点击)并可点;删除从 alert 改 dialog;
    所有菜单与右键面板移除「在宫格中打开」(P-012)。
  - 弹出面板按触发器横向位置自动对齐(左 1/3 Start / 中 Center / 右 1/3 End,
    `components::menu_align`);宫格与阅读页顶栏「更多」菜单右缘贴按钮。
- **Q-106 / Q-107 已验收(2026-12-14 所有者实机通过)**:「更多」菜单顶部「文档页宽」
  (AngleBrackets 图标)+ 标准/较宽/全宽三档分段直接嵌在一级菜单(原二级面板取消),切档立即
  生效并落盘;有快捷键的功能项在菜单行右侧淡色显示键位、按钮悬停气泡附「(Ctrl+S)」
  (shortcuts 的 `beautify/hint/tooltip`);当前视图用行首 ✓(不用行尾勾选,否则快捷键右缘
  偏 10px);「更多」菜单已拆到 `shell/more_menu.rs`;自绘按钮用透明 1×1 位图占住 icon_only 盒
  (侧栏开关悬停气泡恢复完整圆形)。
- **Q-108 已完成(2026-12-15 所有者实机全部通过)**:模型配置页 + 翻译页精修——21 个 Simple Icons
  彩色 logo(CC0)与首字回退;模型页每服务一卡、添加服务 512 两列带图、编辑模型商 512 单栏
  (自绘上楣与页脚、内容区滚动、左右各 24 对称、滚动条距面板右边 6、行内容等宽发丝线、
  API key 测试连接与手动模型 ID 加号都在框内、高级设置 / 该服务的模型 / 模型参数垂直折叠动效、
  已添加模型行浅灰底与同底参数面板、标签左值右对齐、减号/数值框/加号、手动输入置底、
  面板外点击关闭、输入框 1px 聚焦边与闪烁光标)、翻译页带 logo 下拉面板与触发框同宽左对齐、
  大模型测试连接发真实短文本请求并用回复作为连通提示。规格见
  [settings-models](../docs/design/ui/settings-models.md);交互细节吞吐见 CHANGELOG。
- **网络代理设置(2026-12-15)**:通用 › 网络代理不再黑盒——接入 aimio-update:自动检测后台跑并显示
  检测中 / 已识别 {url}（来源:系统代理/环境变量/本地端口）/ 未找到 + 重新检测;手动地址实时校验
  （生效地址 / 空 / 无效红字）;新增「测试连通性」行（经当前代理发 204 探针,测试中… / 连通正常（url）/
  连接失败原因）;自动模式的检测结果真正注入翻译/模型/目录请求（`effective_proxy`）,检测完成重建引擎。
  规格见 spec 00-shell §11;`aimio-update` 已接入 aimio-app（Cargo + 地图/架构登记）。
- 测试基线:app 57 + 布局 30;`cargo test --workspace --locked` 全绿。
- 版本控制:本地 git(main);无远端;无 tag。最新提交见 git log。

## 上一轮完成了什么(3~5 条)

- Q-103:空态顶栏只留窗控,布局测试锁「原更多位置不弹菜单 + 窗控仍在」(`4561609`)。
- Q-104:修复对话框 dismissed 顺序(P-012),取消与遮罩生效;移动面板可点;删除点遮罩可关。
- Q-104:移除所有菜单 / 右键面板的「在宫格中打开」(menu、menu_actions、i18n 三处)。
- 布局测试 `file_prompts_close_on_cancel_and_scrim` 覆盖取消 / 遮罩 / 移动成功 / 无宫格项。
- 门禁全绿(布局 30);CHANGELOG / pages / acceptance / 00-shell / roadmap / 本卡同步。

## 下一步(下会话从这里开工)

1. **动效组件化(Q 轨)**:`ui/motion` 拆 `spring` / `presence`;时长规格表;宫格弹簧常数与
   `CardSpring` 归 `gallery`;侧栏/目录改用 `Presence`。
2. **卡片按钮参数化**:`card_view` 的 + / ⋯ 动作集合可为空,为第二场景做准备。
3. **转场骨架与快照来源解耦**:按「视图键 + 快照渲染函数」拆,第二场景(仓库详情)要用。
4. **布局过渡 pilot**:先 `examples/motion_lab.rs` 调手感,再归一 `ui/motion/layout.rs`。
5. **接入 `reduce_motion`**:配置项待所有者拍板;弹簧也要瞬间到目标。
6. Phase-1 验收清单继续;Q-098 等外部条件。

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
- **滚动条安全距离标准(layout-standards)**:内容页边距 ≥ 滚动条右距(6)+条最宽(10)+安全
  距离;全局最小 18、推荐 22–24。滚动条右距是布局实测定值,cpui 升级后按公式重算并更新表。
- **cpui 对话框的取消(P-012)**:`dialog_dismissed` 只在 dialog 声明的同一帧有效(每帧清空),
  必须在声明之后问;弹窗里的选项列表用普通按钮,`menu_item` 在菜单外不响应点击。
- **cpui 是 path 依赖(P-011)**:`F:/Warehouse/Github/cpui` 工作树被外部更新会直接改变构建;
  升级 cpui 走独立任务(核对 API diff → 改调用点 → 门禁),不要顺手更新。
- **后台纪律**:`std::thread` + `mpsc` + `ui.waker()`,禁 tokio。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
