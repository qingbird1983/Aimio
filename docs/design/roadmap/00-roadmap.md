# 路线图:总览

- 状态:维护中(唯一进度看板)
- 日期:2026-12-15
- 关联:[ADR 索引](../adr/README.md) · [standards/08](../standards/08-ai-collaboration.md) · [CHANGELOG](../../../CHANGELOG.md)
- 何时读:接手工作、领任务、查待办 / 轻量决策 / 活跃风险时——本表是唯一进度看板

## 1. 任务看板(本表是**唯一进度看板**)

> **防流水账规则(里程碑折叠制)**:上方「当前里程碑」只保留本轮未完成与本里程碑内新完成的任务;
> **状态列只写结论与去向**,不写文件清单、命令输出、截图或逐项实测(过程证据在 git 历史与 CONTEXT,
> 用户可见变更在 [CHANGELOG](../../../CHANGELOG.md))。里程碑发布(打 tag)后,已发布批次整体折叠进 §1.2。

### 1.1 当前里程碑(`v0.1.0` / Unreleased)

| 范围 | 能力摘要 | 设计文档 | 状态 / 遗留去向 |
|---|---|---|---|
| M0~M6 基础版(5 提交) | 骨架与逻辑层五 crate 迁入、文档/文件全流程、编辑器(查找替换/选区命令)、翻译闭环(mock+免费源+并发+窗口化)、Markdown 基础渲染与对照、设置六分区、宫格基础卡 | [ADR-0001](../adr/ADR-0001-cpui-replatform.md) | ❌ **UI 侧所有者验收未过(2026-12-12,briefs/111 截图对照)**:双标题栏、预览文字重叠、整页停在 L0 默认样式、宫格不可用——UI 层判定返工;逻辑层/翻译编排/门禁资产保留。差距审计沉淀 [research/03](../research/03-ui-gap-audit-2026-12-12.md) |
| 治理对齐 | T2 治理体系装机(standards 00~10 / .agents 中枢 / ADR 制 / 看板 / 视觉基准 / 调研沉淀),工作方式立规「先设计文档后代码」 | [standards/00](../standards/00-governance-index.md) | ✅ 完成(2026-12-12) |
| **Phase-1:UI 精修重做** | W1 P0 硬 bug(单标题栏 / 多行测量)→ W1b 离屏自检工具(shot,AI 自检截图)→ W2 组件层(token+Card/SettingRow/Chip 等)→ W3~W9 逐页(窗口壳顶栏 / 预览 / 侧栏 / 宫格含真快照管线 / 设置含 provider 对话框 / 编辑器 / 对话框空态)→ W10 收尾(性能基准与预览窗口化 / README / 验收清单);全部页面目标 L2,验收 = 逐页对照 briefs/111 所有者目测 | [phase-1-ui-rebuild.md](../plans/phase-1-ui-rebuild.md)(**定稿 2026-12-12**) | ✅ 2026-12-15 所有者实机验收通过(§1~§10 基本通过;W1~W10 功能面:窗口壳 / 文档顶栏与更多菜单 / 正文 / 三布局 / 侧栏行交互与折叠过渡 / 宫格 / 设置七页含 provider 对话框 / 快捷键录制 / 目录面板 / 预览图片与表格 / 翻译选区 / **预览窗口化:10 万字 24.1→1.3ms/帧**);唯一未验 = §10「卸载式清理」**blocked(未安装过,暂缓)**;阶段报告 [phase-1/report.md](../specs/phase-1/report.md) 已定稿,页面等级已更新 |
| Q-079 | 修「清除译文缓存」删不到 `cache/translation/` 子目录的实效(审计 07 发现 1):清理递归进子目录 | 交付:递归清理 + 复现测试改真实布局 | ✅ 2026-12-13(递归清理 translation/ 子目录与根下散落文件;真实布局单测过,门禁全绿) |
| Q-080 | 修每段译文完成触发全文档重建的性能问题(审计 07 发现 3):完成路径改局部更新 | 交付:`render_blocks_for_key` 支持无 partial(按缓存渲染),`on_unit_done` 局部化 | ✅ 2026-12-13(完成路径只重渲染命中块;`render_blocks_for_key` partial 改 Option;mock 闭环离屏验证) |
| Q-081 | 裁决 Q-076 旧缓存迁移取舍(审计 07 发现 2):已核实本机 cache 根无散落缓存,删假注释 | 交付:view.rs 注释改真 + 决策日志一行 | ✅ 2026-12-13(核实无中间形态数据,删假注释不做迁移;决策日志一行) |
| Q-082 | `write_atomic` 双实现归一到 aimio-config(审计 07 发现 5) | 交付:aimio-translate 依赖 aimio-config,删 cache.rs 拷贝 | ✅ 2026-12-13(translate 依赖 aimio-config,删 33 行拷贝;缓存测试 16 例全过) |
| Q-083 | 工作区扫描加条目上限(审计 07 发现 4),超限停止并提示 | 交付:SCAN_MAX_ENTRIES + 截断标记透出侧栏 | ✅ 2026-12-13(5 万条目封顶 + 根行「已截断」提示;截断单测过) |
| Q-084 | models.dev 目录响应改流式限量读(审计 07 发现 6) | 交付:fetch 循环 read 超 8MB 即断 | ✅ 2026-12-13(流式限量读超 8MB 即断;现有 catalog 测试全过) |
| Q-085 | 宫格精修①:网格布局重排(行高 ×1.064/行内底对齐/行级边距/进目录滚动归零)+ 文件夹卡形状像素级重绘(背板渐变/tab 曲线/口袋双层渐变/描边/高光/口袋阴影,亮暗两套) | 交付:[gallery-cards.md](../ui/gallery-cards.md) §1/§2/§8 全量落地;自验:shot 离屏截图对照 briefs/222 空文件夹形态逐项 | ✅ 2026-12-13(形状/悬停/亮暗 shot 对照通过;顺手修 available_width 回退窗口宽导致窄窗溢出;布局锁定测试改新规格) |
| Q-086 | 宫格精修②:文档堆叠预览(0/1/2/3+ 层、rest/hover 姿态、旋转纸、背层草图条、前层接现有文本缩略、mtime 前层选择) | 交付:gallery-cards.md §3 全量;自验:shot 对照 briefs/222 单/双/三层纸形态 | ✅ 2026-12-13(递归收集+mtime 前层+扫描代次缓存;旋转纸 24 点轮廓;草图条;shot 对照通过) |
| Q-087 | 宫格精修③:悬停弹簧动效(6 弹簧物理积分、motion.rs spring 原语)+ 按下 dip + 悬停 +/⋯ 按钮(28px/reveal) | 交付:gallery-cards.md §5/§6 全量;自验:实机目测动效手感 + 截图悬停终态 | ✅ 2026-12-13(motion::Spring 4 子步欧拉+收敛 snap,单测 4 例;dip 冲量;按钮 28px reveal/程序化菜单/命中阈值 0.2);**实机手感 ✅ 2026-12-14**(验收修复:几何悬停杀按钮振荡 a77e561;阻尼校准 c→17/16/14/12 a6accb7,所有者确认弹簧回弹可见、参数先定格) |
| Q-088 | 宫格精修④:文档卡悬停(accent 边框)+ 转场重构(按下即离屏快照→ui.image 双向变换,Enter 360/Exit 340/Switch 280,快速连点与降级路径) | 交付:gallery-cards.md §4/§7 全量;自验:实机三向转场 + 连点 + 无快照降级 | ✅ 2026-12-13(快照=窄状态克隆(App:'static 约束绕过,零补丁/无 unsafe);集成测试验证 press→捕获→位图动画→恢复全链路;Enter/Exit 有快照,Switch 硬切(树行 press 不可达,见 backlog);文档卡 accent α0.65 对齐);**实机 ✅ 2026-12-14**(验收修复:转场三断点白帧/帧时钟/armed 作废 2635320;快门闪光=诊断蓝块+无背景层 24193e4,custom_area 直通渲染器;所有者确认转场动效有效) |
| Q-089 | 宫格精修⑤:文档同步(visual-baseline §7 重写 / pages.md 等级 / typography 字重例外行 / CHANGELOG)+ 门禁 | 交付:文档四件套 + fmt/clippy/test/check-size/check-secrets 全绿 | ✅ 2026-12-13(四件套齐;门禁全绿;pitfalls 沉淀 2 条) |
| Q-090 | 修「设置改了翻译配置不生效」(审计 08 发现 1):provider 与缓存作用域按当前配置重建 | 交付:`App::refresh_translation_engine` 复用 `boot::build_provider`;配置写回时调用 | ✅ 2026-12-14(配置写回即重建 provider + 缓存作用域,作用域变化才重建译文行;免费源切换单测) |
| Q-091 | 修 Windows 链接命令注入(审计 08 发现 2):打开链接不经 shell | 交付:改 `rundll32.exe url.dll,FileProtocolHandler`;仅允许 http/https/mailto | ✅ 2026-12-14(去 shell;协议白名单单测;实机外链待验收) |
| Q-092 | 修查找替换过期偏移(审计 08 发现 3):内容变化与切文档后重算/清空命中 | 交付:编辑器内容快照触发重算;`switch_to`/`clear_document` 清空 FindState | ✅ 2026-12-14(替换后/切内容两例单测;切文档清空命中) |
| Q-093 | 修「另存为」路径状态未更新(审计 08 发现 4)+ 保存服务商自动改名(发现 5) | 交付:另存为同步 cache_file/image_base/recent/选中并写新缓存;唯一名生成排除自身 | ✅ 2026-12-14(另存为切新缓存/图片基准/最近/选中;编辑保存不再追加「 2」,两例单测) |
| Q-094 | 降低缓存落盘频率并收敛后台线程(审计 08 发现 6、8) | 交付:缓存节流落盘(切文档/关窗/导出/取消仍立即写);解析与扫描各只保留一个在途任务 + pending 标志 | ✅ 2026-12-14(2s 节流 + 停止/末批立即落盘;解析/扫描单在途,pending 落地补跑;节流判定 2 例单测) |
| Q-095 | 修宫格每帧全量克隆/stat/绘制(审计 08 发现 7):卡片数据按扫描代次缓存 + 行窗口化 | 交付:`entries_for` 不深拷贝;Card 缓存;可见行按滚动偏移声明 | ✅ 2026-12-14(GalleryEntry 只取直接字段;卡片按目录/代次/语言缓存 1s;可见行 + 空行占位;布局 26 例绿) |
| Q-096 | 给图片解码缓存设上限并随文档切换释放(审计 08 发现 9) | 交付:条目/像素预算 + 文档切换清空 | ✅ 2026-12-14(32 条 / 64MB 双上限淘汰;文档目录变化清空;淘汰单测) |
| Q-097 | 加单实例保护，避免两进程互覆盖配置与译文缓存(审计 08 发现 10) | 交付:配置目录命名互斥/锁文件;第二实例聚焦或退出 | ✅ 2026-12-14(Windows 命名互斥;第二实例提示后退出;互斥单测;macOS/Linux 仍允许多开) |
| Q-098 | 修 CI 可构建性与更新通道(审计 08 发现 11、12) | 交付:CI 改 windows + cpui 相对路径或暂删;更新源改本仓并强制 sha256/签名。**依赖外部条件** | ⏳ 顺延(条件:远端仓库与 cpui 获取方式确定 / Aimio-MD 发布仓库地址确认) |
| Q-099 | 小项收尾(审计 08 发现 13~16):扫描截断判定、译文行解析缓存、宽度常量归一与死代码、关窗队列 | 交付:四项各自最小修 + 对应单测;自验:门禁全绿 | ✅ 2026-12-14(截断按「实际跳过」标记;译文行解析进 row_docs;宽度常量取自 config、删 set_fallback_scope;关窗覆盖挂起切换) |
| Q-100 | aimio-app 目录分区(54 文件平铺 → 9 组 + 入口层):按 [02-app-modules](../../architecture/02-app-modules.md) 定稿执行 | 交付:目录树与设计稿一致;纯 `git mv` + 路径改写 + `pub(crate) mod` 声明,零逻辑改动;自验:门禁全绿,`git diff -M` 仅重命名与 mod/use 行 | ✅ 2026-12-14(9 组 + 入口层;路径改写 319 处;app 53 + 布局 26 等测试全绿) |
| Q-101 | 宫格卡片细节修复:文档卡四角方角影子、文档卡悬停上浮与柔和阴影、按钮 20px 与位置(文档卡右上 / 文件夹卡右下)、文档卡取消 +、文档卡进入阅读页转场;⋯ 与顶栏「更多」三点按按钮尺寸自绘 | 交付:[gallery-cards](../ui/gallery-cards.md) §4/§5.1/§6/§7.3/§11 + [icon-system](../ui/icon-system.md) §3 更新 + 代码;自验:shot 静止/悬停对照 + 布局测试(菜单保持 / 阅读页转场) + 门禁全绿 + 所有者实机目测 | ✅ 2026-12-14(所有者实机验收通过) |
| Q-102 | 设置页侧栏折叠动效 + 左上动作归一:nav 用 fold 收缩;侧栏开关固定在窗口左上(自绘框+竖线+方向三角,按 15px 图标档绘制、切换零位移),文档/宫格的添加文件夹紧随其后(宫格收起隐藏添加);设置页返回移到左下角(与侧栏设置入口同位置/图标/整行高亮);收起时加发丝竖线;icon_button/toolbar_button 悬停底色裁成圆形气泡;侧栏设置入口上移 12、与开关同一竖线 | 交付:窗口壳与设置页 + 组件层;自验:shot 四种状态(宫格/文档/设置 × 开/合) + 门禁全绿 + 所有者实机目测 | ✅ 2026-12-14(所有者实机验收通过) |
| Q-103 | 空态(尚未打开文档)顶栏收敛:布局分段 / 翻译 / 更多在无文档时整组隐藏,右侧只留窗控;左侧仍是侧栏开关 + 添加文件夹 | 交付:窗口壳 + 布局测试;自验:空态 shot + 布局测试(原更多位置不弹菜单、窗控仍在) + 门禁全绿 + 所有者实机目测 | ✅ 2026-12-14(所有者实机验收通过) |
| Q-104 | 文件操作对话框修复:重命名 / 移动到 / 删除的取消与点遮罩都能退出(含未保存三选、导出覆盖、清缓存);移动面板目录可点;删除改普通 dialog;移除所有菜单与右键面板的「在宫格中打开」 | 交付:shell/prompts + workspace/document 对话框顺序 + shell/menu;自验:布局测试(取消 / 遮罩 / 移动成功 / 无宫格项) + 门禁全绿 + 所有者实机目测 | ✅ 2026-12-14(所有者实机验收通过) |
| Q-105 | 弹出面板按触发器位置自动对齐:左 1/3 向右伸 / 中居中 / 右 1/3 向左伸;顶栏「更多」(宫格 / 阅读页)菜单右缘贴按钮,不被窗口右缘钳住 | 交付:ui/components `menu_align` + title_bar 两处;自验:shot 两页对照 + 布局测试(菜单右缘) + 门禁全绿 + 所有者实机目测 | ✅ 2026-12-14(所有者实机验收通过) |
| Q-106 | 「更多」菜单页宽入口:取消二级面板,一级顶部「文档页宽」(AngleBrackets 图标)+ 三档分段(标准 / 较宽 / 全宽),切档立即生效并落盘 | 交付:title_bar `more_menu` + i18n;自验:shot 菜单与切档 + 布局测试(标题与三档) + 门禁全绿 + 所有者实机目测 | ✅ 2026-12-14(所有者实机验收通过) |
| Q-107 | 快捷键提示:菜单 / 右键面板的行右侧淡色显示当前键位(随设置页录制),按钮悬停气泡附「(Ctrl+S)」;「更多」菜单拆到 `shell/more_menu.rs` | 交付:shortcuts `beautify/hint/tooltip` + menu/sidebar_row/panes/more_menu;自验:单测(默认与覆盖键位) + shot 菜单 + 门禁全绿 + 所有者实机目测 | ✅ 2026-12-14(所有者实机验收通过) |
| Q-108 | 模型配置页与翻译页精修:提供商彩色 logo(21 个 Simple Icons)+ 无图首字回退;模型页每服务一卡、添加服务 512 两列带图、编辑模型商 512 单栏(官方 Dialog 宽;折叠动效 / 框内按钮 / 等宽分隔线 / 参数面板对齐 / 面板外点击关闭 / 输入框 1px 聚焦边 + 闪烁光标);翻译页免费源 / 模型商下拉面板与框同宽左对齐、大模型测试连接发真实短文本并按回复提示 | 交付:[settings-models](../ui/settings-models.md) 规格 + provider_logo / provider_select 组件 + 资产 + `motion::fold_vertical` + cpui `TextInput::focus_ring` / 光标闪烁 / `DropdownMenu::width`;自验:布局测试 + shot 与原项目同尺寸对照 + 门禁全绿 + 所有者逐项目测 | ✅ 2026-12-15(所有者实机全部验收通过,真实模型测试回复「你好 世界」) |
| Q-109 | 修后台结果落地三处(审计 10 发现 1/5/16a/20e):`selection_rx` 随切文档清理、`poll_translation` 补 Disconnected 收尾、探测线程死清 `settings_edit.busy`、选区事件带代次校验 | 交付:四处最小修 + 测试(Disconnected 收尾、跨文档事件丢弃断言);自验:门禁全绿 | ✅ 2026-12-15(四处修复 + 5 个新测试;断开时不续窗;`catalog_loading` 同款漏清随 Q-114 补全;flush 顺序类时序断言由走查覆盖) |
| Q-110 | 修数据完整性四处(审计 10 发现 2/3/4/16b):config version 非数字报错走 .bad 备份、查找改非重叠匹配、rename/move 后 `cache_file` 跟走并先 flush、清缓存走 `apply_cache_scope` | 交付:四处最小修 + 复现测试(`{"version":"6"}` 报错 / 重叠命中 / rename 缓存映射);自验:门禁全绿 | ✅ 2026-12-15(四处修复 + 复现测试红→绿;顺带修 `map_path` 尾分隔符致缓存哈希分叉的既有缺陷) |
| Q-111 | 修 translate 库五处(审计 10 发现 7/8/9/10/19d):`prune` 保护 fallback 命中条目、缓存加载错误透出不覆盖、免费源长度口径统一(字节)、SSE `error` 事件与 4xx body 透出、SSE 累积总量上限 | 交付:五处最小修 + 回归测试(fallback+prune / 损坏缓存 / `{"error":...}` 事件);自验:crate 测试 + 门禁 | ✅ 2026-12-15(五处 + 10 个复现测试红→绿;免费源统一按字节 1600、google 删私有切分;SSE 4xx 改 `http_status_as_error(false)` 读 body,`ProviderError::Status` 加 reason) |
| Q-112 | 修代理与下载三处(审计 10 发现 6/15/18f):本地端口探测按状态码加严(拒 400/501)、代理地址输入 300ms 防抖落盘(校验红字保持实时)、下载 Content-Length 超限报 TooLarge | 交付:三处最小修 + 负例测试;自验:crate 测试 + 门禁 | ✅ 2026-12-15(探测只认 200/403/405/502、既有桩 400 正例改 405;防抖 0.3s 切页/关窗兜底;超限 `TooLarge`;真实代理行为待实机) |
| Q-113 | 性能五处(审计 10 发现 13/14/19a/b/c):目录译文标题 parse 结果缓存失效重建、`same_path` 改字符串比较去每条目 canonicalize、状态栏字数挂 apply_source、gallery 缓存按当前目录回收、provider 配置免每帧 clone | 交付:五处;自验:布局测试 + 门禁全绿 | ✅ 2026-12-15(标题缓存 6 个失效点穷举;`same_path` 前提验证后改「写法快速路径 + canonicalize 兜底」;字数挂 3 处内容变更点;gallery 缓存按栈链回收;providers 改借用;布局 30 例绿) |
| Q-114 | 精简批次(审计 10 发现 12/17/18 剩余/20 剩余):i18n 死 key 三批处理(删重复+活实现走 i18n / 文案先行删并记 backlog / 更新通道 24 个保留)、`node_at`/`block_at` 与 `Prepared` 等收缩可见性、`Math` 变体注释、APPDATA 空值过滤、缓存路径大小写归一、recent/rail_opacity/fill/tmp 清扫、`http_error` 与 `root_label` 合一、快捷键冲突提示 | 交付:删除与归一为主 + 对应测试;自验:门禁全绿 | ✅ 2026-12-15(i18n 407→337:删 70 确死 key,41 个有归属保留(Provider*/Language/Theme 待 app 归一、SettingsUpdate* 24 个 M6、快捷键 8 个已随冲突提示接线部分);`node_at`/`block_at` 收缩 pub(crate)、`Prepared` 等 re-export 移除;缓存路径 Windows 归一;recent 归一键、rail_opacity 读盘收敛、`fill` 注入修复、启动清 `*.aimio-tmp`、`root_label` 合一、快捷键冲突拒绝并提示;`http_error` 已随 Q-111 方案自然归一;**拆分:config/lib.rs 744→589+paths+preset,free/markup.rs 630→540+inline(行数门禁)**;遗留:宏级 CI 消费检查、免费源 4xx body 透出记 backlog) |
| **Phase-2:动效标准库与布局过渡** | W1 动效标准库组件化(`ui/motion/` 拆 spring/presence/规格表 + 宫格常数归 `gallery/motion.rs` + Presence 接入侧栏/目录 + `reduce_motion` 外观页开关)→ W2 第二场景前置(卡片按钮参数化 + 转场骨架按视图键/快照来源解耦)→ W3 布局过渡 pilot(`motion_lab` 原型定手感 → `ui/motion/layout.rs` → 宫格接入)→ W4 债务小批次(Q-115~Q-117);Phase-1 验收清单所有者并行收尾 | [phase-2-motion-kit.md](../plans/phase-2-motion-kit.md)(**定稿 2026-12-15**) | ✅ 2026-12-15(W1 动效标准库 ✅、W2 第二场景前置 ✅、W4 债务批次 Q-115~Q-117 ✅;W3 布局过渡 k=300/c=40/滞后带 24px,`ui/motion/layout.rs` + `gallery/layout.rs` + 真实宫格接入 ✅,**所有者实机验收通过(手感很好)**;阶段报告 [phase-2/report.md](../specs/phase-2/report.md) 定稿;A3「减少动效」所有者实机测试有效;**A1~A9 全部通过**;Phase-1 §1~§10 验收通过,仅卸载式清理 blocked——未安装过、暂缓) |
| Q-115 | i18n app 侧归一(审计 10 遗留):`Provider*` 4 key 与 `preset_name()` 平行、语言/主题下拉硬编码改走 i18n | 交付:aimio-app 消费 i18n 文案;自验:单测 + 门禁全绿 | ✅ 2026-12-15(语言下拉走 LanguageZhCn/EnUs;编辑对话框标题与添加服务预设名走 Provider* 4 key;预设条目直接携带 ProviderKind 去掉按名反推;删除死 key ThemeLight/ThemeDark;新增单测 2 例) |
| Q-116 | 删除 `node_at` / `block_at`(审计 10 精简遗留):无调用方、仅测试用的 `pub(crate)` API | 交付:删除实现与相关测试、md README 同步;自验:门禁全绿 | ✅ 2026-12-15(删除两方法及测试,保留字节偏移 slice 测试;md README 同步) |
| Q-117 | 免费源 4xx body 透出(审计 10 遗留):google/microsoft 非 2xx 读 body 带原因(对齐 Q-111 口径) | 交付:状态原因透出 + 复现测试;自验:crate 测试 + 门禁全绿 | ✅ 2026-12-15(agent `http_status_as_error(false)`;非 2xx 限量读 body 提取 JSON error/message 或纯文本首行(HTML 跳过、160 字截断);google/microsoft 共用;2 例单测) |
| **Phase-3:Markdown 能力升级(自研/适配路线)** | W0 地基(preview 分发器 + 环节拆分 / aimio-md 解析扩展 / 排版规格对齐 ArcMD·Quiet.md / 仅 gif+roxmltree 准入与许可登记 / 样本文档与基准)→ W1 代码块(自研词法高亮适配 plinth-syntax + 亮暗高亮 token 表 + 行号/复制/折行↔横滚)→ W2 公式(自研 TeX 子集 + KaTeX OFL 字体)→ W3 Mermaid 自研高频子集 + SVG 基础子集 + GIF + 远程图片 → W4 HTML 白名单 + 脚注/引用解析 + `==高亮==` → W5 表格富文本/宽表横滚 + 图片 lightbox;不引入 tree-sitter/katex-rs/pele-rs/resvg | [phase-3-markdown-upgrade.md](../plans/phase-3-markdown-upgrade.md)(**定稿 2026-12-15,自研修订版**)、[ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md) | 进行中(2026-12-15 所有者确认自研/适配路线,时间与工作量不是问题;W0~W5 全部完成、不预设顺延/缩减;实施顺序 W0→W5,每批独立门禁 + 所有者目测;**W0 实现完成并验收通过**(所有者 shot 目测排版规格定稿):分发器/环节拆分、aimio-md math/==高亮==/引用解析、排版规格表、gif+roxmltree 与许可、样本与 cpui spike;**W1 实现完成并验收通过**(所有者 2026-12-15 实机目测):plinth-syntax 裁剪适配 16 种语言词法高亮（无外部 crate）+ 亮暗 token 表定稿 + 标题栏/语言标签/悬停复制/行号/默认折行↔按块横滚 + 内容哈希缓存，布局测试/性能/门禁通过；**W2 实现完成并验收通过**(所有者 2026-12-15 实机目测):自研 TeX 子集解析+盒子布局（适配 plinth math，Apache-2.0 声明保留）+ 20 个 KaTeX 字体注册为 8 个字体栈 + 块级居中 canvas/行内自绘混排不撑行高/失败回退源码与原文 + MathCache 128 LRU + MathSpec 进排版规格表 + 单测/布局测试/shot/perf 通过;**W3 实现+验收反馈修正完成并验收通过(所有者 2026-12-15 实机目测)**:自研 Mermaid flowchart/sequenceDiagram/pie（解析适配 plinth-markdown，布局自研 canvas，按源码·亮暗·宽度·底色缓存，失败显示原因+源码；时序图底部参与者框）+ 本地 SVG 基础子集(`roxmltree`,渐变近似/`<image>` 忽略,`<use>`/圆弧/外链/脚本/CSS 回退占位) + GIF 首帧(`gif`) + 远程图片(`aimio-update::remote_image`:20s/5 重定向/20MB/仅 http(s)/原子写/30 天/200MB LRU/残片清理;`RemoteImages` 后台线程+waker+失败去重) + `gif`/`roxmltree` 移入 `[dependencies]`；验收反馈修复目录跳转/窗口化测量(cpui 响应矩形滞后一帧,P-018)，W4 HTML 图片部分先行(`preview/html/` 白名单 + `<img>`/`<picture>` 暗色源 + 内联混排/流式 + width,ArcMD README 远程徽章实测下载渲染)；单测/布局测试/shot/perf 通过；**W4 实现完成并验收通过(所有者 2026-12-15 实机目测)**:HTML 余项(align 传播/`h1-h6` 标题规格/details 展开/图片 width 有限数边界)、脚注(`FootnoteIndex` 按首次引用编号+未引用定义续号,上标编号链接+定义编号+`↩` 回链+点击双向滚动定位复用目录跳转对齐)、`LinkReference`/`ImageReference` 按 `Definition` 渲染且 `Definition` 块隐藏不占高、`==高亮==` 亮暗底色 token(`DocumentColors.highlight_bg`,亮 `#fff3a3`/暗 `#5c4a1a`,所有者目测定稿)、`math/inline` 自绘段落同步支持;翻译切分/缓存键零回归;lib 139 例+集成 `tests/w4_content.rs` 3 例+`aimio-translate` 回归 1 例;shot `tmp/shots/w4-{light,dark}.png`;perf steady p50 1.2/p95 1.7/max 1.8ms PASS；**W5 实现+自验完成,待所有者实机目测(2026-12-15)**:自研表格 `preview/table.rs`(单元格行内富文本粗/斜/删/码/链接、列宽按内容测量 clamp 64..360 按比例铺满、GFM 对齐、宽表 `ui.scroll` 横向滚动不压缩、表头 `code_bg`+圆角+分隔线、`TableSpec` 增 radius/border/min·max_col_width)、图片 lightbox `preview/lightbox.rs`(点击本地/SVG/远程等 `draw_content` 图片开全窗遮罩居中, Esc/点遮罩/右上关闭按钮退出, 滚轮+按钮 1x~3x 缩放与 `1x` 重置, 放大后拖动平移收界, `App.lightbox` 根层覆盖且打开时快捷键不穿透/切文档关闭, i18n 4 key);lib 145 例+集成 `tests/w5_table_lightbox.rs` 2 例;shot `tmp/shots/w5-table-{light,dark}.png`/`w5-lightbox.png`;perf preview open 13.7ms steady p50 1.3/p95 1.4/max 1.6ms PASS;编辑器行号/高亮本轮不做记 backlog) |

> 2026-12-14:审计 08 修复批次(Q-090~Q-097、Q-099)**所有者实机验收通过**;
> Q-098(CI / 更新通道)仍等外部条件。

状态取值:`未开始` / `进行中` / `✅ 完成(日期 + 结论)` / `❌ 未过验收(原因 + 去向)` / `⏳ 顺延(触发条件)` / `🚫 不做(理由,仅所有者明确否决时使用)`。

### 1.2 已发布里程碑摘要

- 无(项目尚未发布任何版本)。

## 2. 工作单元:双轨(判定标准,详见 [standards/08 §2](../standards/08-ai-collaboration.md))

**判定**:满足任一 → 必须 **Phase**(架构级变更 / 高风险 / 新依赖引入 / 跨阶段影响);其余所有者指派任务 → 默认 **Q**。

### 2.1 Phase 轨(重流程)

1. **文档定稿**:phase 合同(`plans/phase-N-短主题.md`,模板见 [_phase-template.md](../plans/_phase-template.md))与设计稿(`specs/`)定稿;满足 ADR 门槛的取舍写 ADR([adr/README.md](../adr/README.md))。
2. **实现**:遵守 `standards/02`、`05`、`06` 与「产品流程先行」([standards/08 §3](../standards/08-ai-collaboration.md))。
3. **验收**:逐条执行验收场景,结果写入《阶段进度报告》(`specs/phase-N/report.md`);UI 交付过 [standards/10](../standards/10-ui-delivery.md) 走查。
4. **收尾**:进度报告(含体量核对与 [standards/09](../standards/09-standards-review.md) 规范复查)→ 更新本看板 → CHANGELOG 里程碑条目 → tag(须授权)。

### 2.2 Q 轨(快迭代,轻流程)

- **建单**:在 §1.1 建行即任务单(一句话目标 + 交付形态 + 自验方式);设计有变更先改文档再改码。
- **结单**:状态格只写「✅ 日期(一句结论 / 遗留去向)」,不复述过程;收获进 CHANGELOG,教训进 pitfalls。
- **每轮开工步骤 0 = 债务清点**:过一遍 §3 Backlog + CONTEXT 未决 + 上轮移交,逐条裁决本轮收或移交去向。
- **收尾**:重写 CONTEXT、沉淀 pitfalls/skills、跑 `bash scripts/check-size` 与 `bash scripts/check-secrets`。

## 3. Backlog(现役待办唯一通道,升格架构级立项先写 ADR)

> **只保留尚未实现的条目**。**暂缓 ≠ 否决**:所有者说"以后再说"记 `⏳ 顺延`(附触发条件);仅明确否决才记 `🚫 不做`(附理由)。

| 分类 | 条目 | 状态 | 触发条件 / 说明 |
|---|---|---|---|
| 视图 | **设置改为独立窗口**(原版口径) | ❓ 待所有者批准 | 原版 briefs/111 205447:设置是独立窗口(自绘顶栏:← / 导航开关 / 窗控),不是主区页面。触及 ADR 门槛(多窗口架构,adr/README §门槛 2),须先批准再写 ADR-NNNN、然后动代码。代价:多窗口主题/语言/配置同步、`close_requested` 分支、离屏截图(shot)需能渲染窗口壳。**当前实现保持主区页面**。 |
| 视图 | **每个工作区独立的滚动容器**(各自滚动条;展开的树分剩余高度、容器内滚动) | ⏳ 顺延 | 所有者 2026-12-13 决定先做手风琴折叠;当前所有工作区共用一棵树一起滚。触发条件:工作区多到一棵树滚动不够用时实现 |
| 渲染 | Markdown 后续项(任务列表勾选回写、表格复制、GIF 动画播放、文内标题锚点跳转/相对路径 Markdown 链接、完整 SVG/更多 Mermaid 图类型/LaTeX 子集外命令、含行内公式段落的文本选中/复制) | 待办 | Phase-3 明确不做(本轮只做常用子集 + 回退,原版未实现/本轮排除);W2 已知限制:含 `InlineMath` 的段落由自绘 canvas 渲染,无 `rich_text` 选区;需要时另开 Q |
| 渲染 | 嵌套有序列表第二层起字母编号(原版 gpui-kit 固定行为,已知差异) | ⏳ 顺延 | Phase-3 保留数字编号;需要对齐原版时再评估 |
| 编辑器 | 自定义富编辑器(行号 + tree-sitter 高亮) | 待办 | 参考 plinth-editor;Phase-3 明确本轮不做(需自建富编辑器或改 cpui textarea);触发条件:预览渲染升级稳定后或所有者另行指派 |
| 宫格 | 快照管线精修(预取策略 / 多页快照 / 缩放过场动效) | 待办 | 初版(首屏单页 + 哈希缓存)随 Phase-1 W6 交付(cpui-test Harness 离屏,ADR-0002);精修项待其验收后评估 |
| 宫格 | 卡片拖拽、列表视图、40+ 卡压测 | 待办 | 对齐原版 backlog 条目;宫格重做后评估 |
| 宫格 | **项目仓库管理**(第二宫格场景:文件夹卡 = 仓库,点击进入简介 / Git / 代码) | ⏳ 后期规划 | 复用宫格卡片完整动效与 Enter/Exit 转场;Phase-2 完成前置解耦(卡片按钮参数化 / 转场骨架按视图键+快照来源);仓库元数据与 Git 集成(新依赖 / 网络)届时另立 ADR([03-motion-library](../../architecture/03-motion-library.md)) |
| 动效 | 读取 Windows 系统「减少动画」偏好(`SPI_GETCLIENTAREAANIMATION`) | ⏳ 顺延 | 本轮只做应用内 `reduce_motion` 开关(Phase-2);触发条件:Phase-2 开关验收后评估 |
| 阅读 | 分屏滚动同步(编辑器 ↔ 预览按比例联动;设置项已有,行为未接) | 待办 | 大纲面板(停靠/悬浮/跳转/滚动跟随)已随 Phase-1 交付;联动行为评估后实现 |
| 性能 | 原版 GPUI 的 FPS HUD(gpui-fps)不复刻 | 🚫 不做 | cpui 的 `FrameOutput` 没有耗时字段,应用层只能测帧间隔,测不出绘制成本;性能改用离屏基准 + 预览窗口化([research/05](../research/05-preview-frame-budget.md))。所有者 2026-12-13 判定 |
| 发布 | Inno 安装包与 `.md` 文件关联、应用内更新 UI(aimio-update 已就位) | 待办 | Phase-1 之后的发布阶段 |
| 治理 | 每包 README 补齐(crate 说明书:用途/安装/用法/测试命令/依赖边界) | 待办 | standards/01 §2;Phase-1 收尾核对 |
| 治理 | `.github/workflows/ci.yml` 触发策略确认(远端仓库就绪后) | ⏳ 顺延 | 本地门禁先行;建远端时按 ADR-0011(原工程)口径配置 |
| 治理 | i18n 宏级 CI 消费检查(未消费 key 自动发现) | 待办 | Q-114 遗留;先于 CI 远端落地评估静态检查方案 |

## 4. 轻量决策日志(仅保留现行有效、未够 ADR 门槛的小决策)

> 架构级 / 难逆转决策统一在 **[ADR 索引](../adr/README.md)** 维护,本表不重复。

| 日期 | 决策 | 理由 |
|---|---|---|
| 2026-12-12 | **离屏渲染采用 cpui-test Harness**([ADR-0002](../adr/ADR-0002-offscreen-via-cpui-test.md)):rune(MIT)调研确认其 GPU 栈不可移植,但 cpui 官方测试 crate 提供无窗口渲染——两项落地:W1b AI 自检工具 shot(P-001 根因的机制修复)+ W6 宫格真快照管线(ADR-0001 降级项升级);调研与设计见 [research/04](../research/04-offscreen-render.md) | 所有者指示研究 rune 的 AI 自截图能力;cpui-test 是官方 publish 常规 crate,接触面收在 aimio-app(dev-dependencies + 快照模块),逻辑层不受影响 |
| 2026-12-12 | **UI 交付失败返工,工作方式立规「先设计文档后代码」**:所有者裁定 M0~M6 的 UI 交付物不合格(差距审计见 research/03);后续 UI 工作按 Phase 轨——phase 合同 + 视觉基准对照定稿后才动代码;严禁"能跑就交"。教训入 [P-001](../../../.agents/pitfalls/P-001-复刻UI直用框架默认样式停在L0.md) | 复刻项目的验收口径是「逐项对照原版实物」,不是「功能可跑」;先文档后代码保证任意会话都能对齐(所有者 2026-12-12 指示) |
| 2026-12-12 | 治理体系 T2 装机(govern 技能装配,模板 v2.1);Aimio-MD 沿用原工程全部治理规范,工具链回填为本仓实际(cpui path 依赖 / rust 1.89 / check-size bash 版) | 所有者指示对齐原仓库治理,避免会话间重复调研(标准 08 冷启动原则) |
| 2026-12-12 | 编译门禁四件套 + check-size + check-secrets 为提交前置;UI 交付一律走 standards/10 完成度分级,页面清单逐页登记 | 原工程惯例沿用;「检查绿 ≠ 完成」立为硬规则 |
| 2026-12-13 | **Q-076 旧缓存布局不做启动迁移**(审计 07 发现 2):view.rs 假注释改为如实说明;`cache/` 根下的历史散落 `*.json` 由「清除译文缓存」兼容清理(Q-079) | 项目无发布版本、无中间形态用户数据(2026-12-13 核实本机 cache 根仅 models-dev.json);迁移代码是无人需要的复杂度 |
| 2026-12-13 | **宫格卡片视觉规格以 plinth 为像素基准**(gallery-cards.md 定稿):plinth 与 cpui 同为 CPU 软光栅、绘制原语一一对应,数值可直接搬;原版 Aimio(GPUI)作行为基线与参数交叉验证,24 项真实分歧逐条裁决登记(§11 决策表);转场弃原版「快照淡出」方案(8 条结构性问题,§7.0),按 plinth 双向变换规格用窗口内离屏快照重构 | 所有者裁决「哪家好用哪家」;briefs/222 截图可辨项 → plinth,不可辨项 → 主参考,行为语义 → 原版 |
| 2026-12-15 | **Phase-2 范围定稿**:动效标准库组件化 + 布局过渡 pilot + 第二场景前置 + 债务小批次(Q-115~Q-117);不实现仓库管理本身;Phase-1 验收清单并行收尾;发布准备与 Q-098 继续顺延 | 所有者 grilling 确认(2026-12-15):architecture/03 迁移顺序 2~7 是一整套;仓库管理涉 Git/网络/新依赖须另立 ADR;发布外部条件未定(见 [phase-2 合同](../plans/phase-2-motion-kit.md)) |
| 2026-12-15 | **`reduce_motion` 做应用内可见开关**(外观页),不读 Windows 系统偏好 | 补齐「宫格弹簧不受 `theme.motion` 影响」的缺口,先给用户可用出口;系统偏好读取记 backlog 顺延 |
| 2026-12-15 | **布局过渡手感先 `motion_lab` 原型由所有者目测定参**,再落 `ui/motion/layout.rs` 与宫格接入 | 手感是所有者裁决项(与宫格弹簧同一流程);先原型降低真实宫格反复调参返工 |
| 2026-12-15 | **删除 `node_at` / `block_at`(不接线)** | 无调用方、仅测试覆盖的 `pub(crate)` API;将来按消费者加回(Q-116) |
| 2026-12-15 | **Phase-3 范围定稿(自研修订版)**:功能加强不跟原版走,以 cpui 原生 + 自研/适配为主;W0~W5 全部完成、不预设顺延/缩减;排版规格对齐 ArcMD/Quiet.md;编辑器行号/高亮本轮不做 | 所有者 2026-12-15 确认:定位与原版 UI 已复刻;时间与工作量不是问题;详见 [phase-3 合同](../plans/phase-3-markdown-upgrade.md) |
| 2026-12-15 | **渲染升级走自研/适配**(取代 ADR-0003 依赖路线):保留 markdown-rs AST + preview 分发器/环节拆分;高亮(plinth-syntax 适配)、TeX 子集、Mermaid/SVG 子集全部自研/适配 + cpui canvas;仅引 gif/roxmltree + KaTeX OFL 字体;不引 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/image;远程图片经 aimio-update | 减少依赖、保留可自改性;cpui 已有 shaping/font/canvas 能力;resvg 与 cpui 字体栈重复;Winc GPL 只读思路,plinth Apache-2.0 可适配;见 [ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md) 与 [research/12](../research/12-ArcMD与cpui渲染适配评估.md) |
| 2026-12-15 | **体验增强规格**:代码块默认软折行 + 折行↔横滚按块会话内记忆、≥2 行行号不进复制、复制纯代码成功变勾;表格单元格富文本 + 宽表横滚;图片遮罩 lightbox(1x~3x);`==高亮==` 与语法高亮自建亮/暗 token 表由所有者目测定稿 | 所有者在范围题选择「基线 + 体验增强」并逐项规定;原版无此五项基准 |

## 5. 风险登记簿(仅保留活跃风险)

| 风险 | 等级 | 对策 |
|---|---|---|
| cpui 0.x 迭代快、API 可能破坏(当前 path 依赖) | 高 | 接触面收在 `aimio-app` 一层;升级窗口化、独立提交;关键用法以官方 doctest 为准并沉淀 pitfalls |
| cpui 能力缺口(窗口模糊 / 富编辑器)影响复刻保真度 | 中 | 已在 ADR-0001 逐项登记降级形态(离屏渲染缺口已被 ADR-0002 关闭);缺口收敛条件写入 backlog 触发条件;渲染升级参考 plinth(Winc 只读) |
| UI 返工工作量(整层 L0→L2) | 中 | Phase-1 先合同后实现,按页面清单逐页推进;组件层先行避免逐页拼原子元素;每页过所有者目测再进下一页 |
| Winc GPL-3.0 传染红线 | 低 | 只读禁止复制;plinth/quiet-md 引用按许可证纪律保留声明(standards/03) |
| 逻辑层与原版漂移(双仓并行演化) | 低 | 迁入即冻结;跨仓同步走显式 diff 而非记忆;漂移处在本仓 ADR 登记 |
| 自研覆盖度与质量(自写高亮 / TeX 子集 / Mermaid 子集 / SVG 子集)不足 | 中 | 设计稿先定子集边界;子集外回退源码/占位;样本覆盖;按 W 分批适配 plinth(Apache-2.0)并测试;后续按 backlog 扩展 |
| 许可合规:适配 plinth(Apache-2.0)需保留版权/许可/来源;Winc(GPL-3.0)严禁复制/翻译/结构照搬;KaTeX 字体 SIL OFL 1.1 随包声明 | 中 | 按 standards/03 登记声明文件;Winc 只读思路;提交前人工复核来源与 check-secrets |
| Markdown 新增块(高亮/公式/Mermaid/远程图片)在 immediate-mode 下的帧耗与首次布局/计算卡顿 | 中 | 内容哈希缓存 + 后台线程 + `ui.waker()`;扩展 `md_window::estimate`;长文档 perf 基准守卫 16.7ms;必要时只渲染可见块 |
