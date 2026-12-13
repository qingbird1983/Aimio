# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-13(会话主题:**宫格卡片精修 Q-085~Q-089 全片落地**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 的 UI 功能面已落地,处于**所有者实机验收**
  阶段(清单 `docs/design/specs/phase-1/acceptance.md`);本轮插入宫格精修批次,验收动作仍待所有者执行。
- **宫格卡片精修已全片落地**(Q-085~Q-089,2026-12-13;设计文档
  [gallery-cards.md](docs/design/ui/gallery-cards.md) 定稿,主参考 plinth,原版 Aimio 交叉验证,
  24 项真实分歧逐条裁决见其 §11 决策表):
  1. 网格:24/16 双距、文件夹行 ×1/0.94 底对齐、行级边距、进目录滚动归零(Q-085);
  2. 文件夹卡像素级重绘:背板渐变 + tab 贝塞尔 + 白口袋双层渐变/描边/高光/软阴影(Q-085);
  3. 文档堆叠 0/1/2/3 层:rest/hover 姿态 + 旋转纸 + 背层草图条 + 前层接现有文本缩略
     (mtime 递归收集,缓存于扫描代次,Q-086);
  4. 悬停弹簧:`motion::Spring` 物理积分(6 弹簧,4 子步欧拉)+ 按下 dip + +/⋯ 按钮
     (reveal 跟 flap、程序化菜单,Q-087);
  5. 转场重构:按下登记意图 → 帧首离屏快照 → 双位图合成(锚点缩放 + 临界阻尼曲线,
     Enter 360/Exit 340ms;快速连点接棒、降级硬切,Q-088)。
- **门禁全绿**:fmt / clippy --all-targets -D warnings / test --locked(约 250 例,新增弹簧
  单测 4 例 + 转场集成测试 1 例 + 布局锁定改新规格)/ check-size(拆分后通过)/ check-secrets。
- 代码拆分:gallery.rs 760→414 行,拆出 `gallery/data.rs`(数据层);card.rs 761→289 行,
  拆出 `gallery/card/{folder,paper,thumb}.rs`(形状/纸张/缩略)。
- 版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- 设计文档 [gallery-cards.md](docs/design/ui/gallery-cards.md) 定稿(所有者确认),决策日志一行;
  visual-baseline §7 重写为引用、pages.md/typography 同步、CHANGELOG Added 整段。
- 五片实现逐片完成并门禁:两处运行中 bug 当轮修(P-005 `available_width` 声明期回退窗口宽、
  P-006 cpui `App: 'static` 约束绕过转快照为窄状态克隆)。
- 离屏截图对照 briefs/222(空文件夹/单双三层纸/悬停/暗色逐张);转场用 harness 集成测试
  验证全链路(press → 捕获 → 位图动画 → 恢复)。
- pitfalls 沉淀 2 条:P-005、P-006。

## 下一步(下会话从这里开工)

1. **等所有者实机验收**:宫格手感(弹簧/按钮/转场)与 briefs/222 对照——验收清单
   `docs/design/specs/phase-1/acceptance.md` 仍是总纲,失败项开 Q 行。
2. Phase-1 收尾报告:`docs/design/specs/phase-1/report.md`,验收通过后按模板写。
3. 已登记缺口(backlog 意向,未建行):Switch 转场快照观测点(侧栏树行 press 不可达,现硬切)、
   宫格页标题区(原版「主页」标题,本仓未做)、图片预览(Q-074 链路一起)。
4. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **真实环境未跑**:验收清单全部 ☐ 项(网络测试连接 / 拉取模型 / 更新目录、另存为 / 导出到、
  录制键位即时生效、翻译选区端到端、目录滚轮跟随、长文档滚动与跳转手感、**重启后的恢复**
  与**添加文件夹的对话框外观**);本轮宫格手感也在其中(弹簧/按钮/转场实机观感)。
- 转场 Switch 场景:侧栏树行点击进目录无 press 观测点(cpui tree 组件内部处理),硬切;
  观测点出现(补丁或组件回调)时按 §7.2 接入。
- 审计发现 7:`aimio-update` 未接线 + `image_agent` 零消费者——**有意随 M6**,不是遗漏。
- 翻译链路已按原版逐项审计(research/06);未接线:分屏滚动同步(设置项在,行为未接,backlog)、
  译文视图滚动时的目录高亮。
- cpui 本机 5 个本地补丁不变(`ca4adc6` More 三点、`5fcb2b6` 界面文字取色、`3c8d4cb` 图标/行取色、
  `27dfec8` 文件夹 IFileDialog、`6af22bf` 程序化打开上下文菜单),升级 cpui 时要重放;research/02 §5。
- 窗口化残留:拖滚动条一次到底可能需要二次(未测块用估计,真实内容更高约 20%);首次滚过未测区域
  时滚动条长度会轻微变化;跳转首帧可能有一次微调。
- 译文视图已用 cpui `ui.list` 逐行虚拟化;原文预览与译文视图的滚动互不同步。
- 目录面板 docked 形态需 ≥1660 宽窗口;models.dev 目录首次为空;更多菜单页宽二级是文字行;
  关于页的更新检查 / 下载 / 安装待 `aimio-update` 接入;预览的 SVG / 远程图片需要产品级网络策略
  (红线:网络只在 translate/update)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供的 FPS HUD(roadmap backlog 🚫);Q-076 旧缓存布局迁移(决策日志 2026-12-13)。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **宫格数值唯一真源 = gallery-cards.md**:改卡片形状/姿态/弹簧/转场前先读它;
  主参考 plinth、原版交叉验证,分歧裁决看 §11——不要回退到 briefs/111 旧口径。
- **转场快照 = 窄状态克隆**(P-006):`App: 'static` 让借用式离屏渲染不可行;快照只渲染宫格页
  (render_grid 管线),整窗快照(含文档视图)需 cpui 补丁,别再撞一次。
- **scroll 声明期 available_width 回退窗口宽**(P-005):网格体宽口径 = window_size − 侧栏,
  与 breadcrumb 一致;别在 children 闭包里调 available_width。
- **测试跟上布局迁移**(P-004):布局锁定测试锁的是 gallery-cards §1 新规格(gap 24/16、
  行高 ×1/0.94、底对齐),不是旧 20/统一行高。
- **cpui `ui.animate` 的时长按数值跨度缩放**:只喂 0..1 进度再乘目标值;弹簧动效走
  `motion::Spring`(禁直接 `ui.animate`),未静止时 `request_repaint` 驱动。
- **译文视图自带滚动**:`translate_view` 用 `ui.list` 自己滚,不要包 `ui.scroll`;原文预览相反。
- **滚动跟随靠 `visible_blocks`**;**`ui.list` 的行容器是 row**;**局部回填口径**(Q-080 后)
  完成/取消走 `render_blocks_for_key(key, None)`。
- **全局消息位置**:`App::ui` 每帧 `set_toast_position(BottomCenter)`;消息只走 cpui toast。
- **动效唯一入口 `motion.rs`**:展开/收起 `motion::fold`、小反馈 `motion::hover`、
  卡片姿态 `motion::Spring`。
- **窗口化与 spacer**:块间距只计一次;首帧 rect.h 为 0 要一两帧校准。
- cpui 对话框固定宽;`menu_item` 点击会关掉整个 popover;`text_input`/`switch` 无可访问名;
  `segmented` 项是 `RadioButton`;**绝对定位 right/bottom 是 inset(距边距离),不是坐标**。
- **后台纪律**:网络/长任务 = `std::thread` + `mpsc` + `ui.waker()`,每帧收割。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`;卡内文字
  字重例外(Bold 700)见 typography.md。
- shot:`cargo run -p aimio-app --example shot -- --page <page> --size WxH --click <name|@label|radio:label>
  --clickat x,y --scroll x,dy --wait-ms 500 --hover x,y --out tmp/shots/x.png`;页面
  `empty/document/preview/settings[/分区]/gallery`,后缀 `+translation/+both/+full/+status/+translate-run`。
  注意:瞬时 clickat 走「导航先行→降级硬切」,转场动画要 press-held 只能 harness 测试(press_at/release_at)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
