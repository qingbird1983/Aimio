# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-14(会话主题:**实机重验三反馈 = 蓝色快门闪光 / 弹簧回落无弹跳 / Exit 锚点,已修 24193e4**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 UI 功能面已落地(Q-085~Q-089 宫格精修
  b2edf7e),处于**所有者实机验收**阶段(清单 `docs/design/specs/phase-1/acceptance.md`)。
- **实机重验反馈(转场可见但有蓝色快门闪光 / 纸张弹簧依然无效)全部修复**(24193e4):
  1. **蓝色快门闪光** = `App::paint` 遗留的诊断纯色矩形(`frame.rect(rect, 0x3366ff)`)
     在位图半透明时透出;且转场期间主区跳过真实树后**没有任何背景**,位图淡出瞬间
     露出窗口清屏白。修:删蓝块;`render_over` 在主区先铺一层 `theme.background`
     (absolute 层,位图层之前声明)。
  2. **纸张弹簧「无效」(回落无弹跳)** = `card.rs` 提取姿态时 `clamp(0., 1.)` 把欠阻尼
     弹簧的过冲(尤其回落反向过冲)全削平。plinth 的 `paper()` / `lift` / `lean`
     **不 clamp**(过冲直接进绘制:回落时纸沉过头再弹回),只有 alpha 处 clamp。
     修:姿态取原始弹簧值;高光 alpha / 文档卡边框 alpha / 按钮 reveal 三处按 plinth
     各自 clamp(过冲量级:前纸 rise 满幅 ≈20px,过冲 ≈2px,可见)。
  3. **Exit 锚点**:plinth 返回 = 回缩到目标目录里离开第一级的文件夹卡;本仓原来锚
     主区中心。修:`gallery::exit_anchor`(按 `grid_geometry` 同一套常量定位父目录中
     该卡,clamp 主区 24px 边距),面包屑 press 时用(`index+1` 必在栈内)。
  4. `data::entries_under(app, dir)` 新增(按目录取子项;`entries_for` 改为复用它)。
- **日志取证误区(P-008 新坑)**:`%TEMP%\aimio-md-debug.log` 被实机与测试进程共用——
  00:49 的「实机日志」实为上轮 `cargo test` 所写(harness 步进时钟的指纹:progress
  每帧增量恒 +0.046)。**分析前必须核对来源与时间线。**
- 之前轮次的三重修复仍有效:振荡(几何悬停)/ capture 白帧(clone 读槽)/ 帧时钟
  (`ui.elapsed`)/ armed 反复作废(same 判定去 anchor)/ custom_area 直通渲染器。
- **回归测试 26/26 绿**(tests/layout.rs):悬停开合像素往返 / 按钮振荡守门 / 位图上屏
  (diff<800)/ 按住序列转场 / 双侧快照 / 布局锁定 + 全套功能测试。
- release exe 已重建(2026-12-14 01:37,提交 24193e4 之后);门禁全绿(clippy / test 全套
  / check-size 1 项 briefs 软上限提醒不阻断 / check-secrets 通过)。
- 版本控制:本地 git(main);无远端;无 tag。最新提交 24193e4。

## 上一轮完成了什么(3~5 条)

- 所有者实机重验:转场「能看到点效果」但每转一次蓝色快门闪光 + 弹簧依然无效。
- 定位三个元凶(蓝块诊断残留 / 主区无背景 / 姿态 clamp 削平过冲),全部有代码实锤,
  对照 plinth 源码逐项确认口径(paper/lift/lean 不 clamp,高光 alpha clamp)。
- cpui `platform::Instant` 实为 `std::time::Instant`(QPC 高精度)——帧时钟本身没病;
  日志的「3 倍速」假象来自 harness 测试写入的记录(P-008)。
- Exit 锚点对齐 plinth;`data::entries_under` 重构;门禁全绿;提交 24193e4;release 01:37。

## 下一步(下会话从这里开工)

1. **等所有者用 01:37 之后的 release exe 重验**:转场应无蓝闪/白闪、返回回缩到卡;
   纸张回落应有可见弹跳(≈2px 过冲 + 三纸错峰)。
2. 弹簧手感若仍嫌弱:过冲是参数本来的量级(plinth 同参数同观感);要更强需调
   GALLERY_FLAP/PAPERS 阻尼(削 c)——先与所有者对齐再改 gallery-cards §5。
3. 转场观感若仍不够丝滑,下一批候选:Enter 旧画面淡出后的衔接时长(36% 处)、
   capture 离屏渲染的首帧延迟(约 10-20ms)、快速连点的接棒路径实机验证。
4. Phase-1 收尾报告(`docs/design/specs/phase-1/report.md`)——验收通过后按模板写。
5. 已登记缺口(backlog 意向,未建行):Switch 转场快照观测点、宫格页标题区、图片预览(Q-074)。
6. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **实机日志取证流程**(P-008):复现前让所有者先删旧日志;或给 debug_log 加进程标记
  (pid / "test")——低成本改进,下轮顺手做。
- **cpui 的 ui.image 在「真实 App 转场帧」不渲染的机制未定位**(同构探针绿、真 App 白)
  ——已用 custom_area 路线绕开;若将来要用 ui.image,先在真 App 场景验证。
- 转场 Switch 场景:侧栏树行 press 不可达,硬切;观测点出现时按 gallery-cards §7.2 接入。
- 审计发现 7:`aimio-update` 未接线 + `image_agent` 零消费者——有意随 M6。
- 翻译链路:分屏滚动同步(backlog)、译文视图滚动时的目录高亮。
- cpui 本机 5 个本地补丁不变,升级 cpui 时要重放;research/02 §5。
- 目录面板 docked 需 ≥1660 宽;models.dev 目录首次为空;关于页更新检查待 `aimio-update`;
  预览 SVG / 远程图片需产品级网络策略(红线:网络只在 translate/update)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供的 FPS HUD(roadmap backlog 🚫);Q-076 旧缓存布局迁移(决策日志 2026-12-13)。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **诊断日志共用坑(P-008)**:`%TEMP%\aimio-md-debug.log` 实机与测试都写;分析前核对
  来源(harness 步进时钟指纹 = 每帧 progress 增量恒定)+ 时间线;复现前先删旧日志。
- **姿态弹簧值不 clamp**(24193e4):过冲 = 回落弹跳的物理来源,plinth 口径;新加消费处
  遵守「alpha 才 clamp、几何不 clamp」,别再把 clamp 加回提取处。
- **「实机行为与 harness 结论矛盾」两个方向都要查**(P-007):①构建新鲜度(入口薄壳包名
  = `aimio`,`-p aimio-md` 不产 exe);②悬停/姿态类断帧流。
- **实机诊断日志**:`AIMIO_MD_DEBUG_GALLERY=1` → `%TEMP%\aimio-md-debug.log`
  (gallery::debug_log);实机复现 harness 测不出的问题时先开它(先删旧文件)。
- **宫格数值唯一真源 = gallery-cards.md**:改卡片形状/姿态/弹簧/转场前先读它;
  主参考 plinth、原版交叉验证,分歧裁决看 §11——不要回退到 briefs/111 旧口径。
- **转场快照 = 窄状态克隆 + clone 读槽**(P-006):SnapshotApp 必须 clone 读槽(离屏首帧
  relayout 多 pass,take 式读取让最后一 pass 拿空 → 快照整张白)。
- **转场层绘制 = custom_area + App::paint**(Frame::pixels_scaled 直通渲染器):ui.image 的
  元素路径在「真实 App 的转场帧」不渲染(探针绿、真 App 白,机制未定位);absolute 层要放
  root 直接子,深嵌套同款声明不渲染。**主区背景层也在 render_over 里铺**(位图层之前)。
- **scroll 声明期 available_width 回退窗口宽**(P-005):网格体宽口径 = window_size − 侧栏。
- **测试跟上布局迁移**(P-004):布局锁定测试锁 gallery-cards §1 新规格(gap 24/16、
  行高 ×1/0.94、底对齐)。
- **cpui `ui.animate` 的时长按数值跨度缩放**:只喂 0..1 进度再乘目标值;弹簧动效走
  `motion::Spring`(禁直接 `ui.animate`),未静止时 `request_repaint` 驱动。
- **译文视图自带滚动**:`translate_view` 用 `ui.list` 自己滚,不要包 `ui.scroll`。
- **滚动跟随靠 `visible_blocks`**;**`ui.list` 的行容器是 row**;**局部回填口径**(Q-080 后)
  完成/取消走 `render_blocks_for_key(key, None)`。
- **全局消息位置**:`App::ui` 每帧 `set_toast_position(BottomCenter)`;消息只走 cpui toast。
- **动效唯一入口 `motion.rs`**:展开/收起 `motion::fold`、小反馈 `motion::hover`、
  卡片姿态 `motion::Spring`。
- cpui 对话框固定宽;`menu_item` 点击会关掉整个 popover;`text_input`/`switch` 无可访问名;
  **绝对定位 right/bottom 是 inset(距边距离),不是坐标**。
- **后台纪律**:网络/长任务 = `std::thread` + `mpsc` + `ui.waker()`,每帧收割。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`。
- shot:`cargo run -p aimio-app --example shot -- --page <page> --size WxH --click <name|@label|radio:label>
  --clickat x,y --scroll x,dy --wait-ms 500 --hover x,y --out tmp/shots/x.png`;页面
  `empty/document/preview/settings[/分区]/gallery`,后缀 `+translation/+both/+full/+status/+translate-run`。
  注意:瞬时 clickat 走「导航先行→降级硬切」,转场动画要 press-held 只能 harness 测试(press_at/release_at)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
