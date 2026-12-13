# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-13(会话主题:**实机验收三症状排查 = 过期 release 构建,P-007**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 UI 功能面已落地(Q-085~Q-089 宫格精修
  b2edf7e 已提交),处于**所有者实机验收**阶段(清单 `docs/design/specs/phase-1/acceptance.md`)。
- **所有者验收报的三症状(悬停粘滞 / 偶发不触发 / 转场完全没有)根因 = 跑了过期构建**:
  `target/release/aimio-md.exe` 是当天 10:43 构建,宫格精修 22:29 才提交——旧版指纹与症状
  逐项吻合(旧版收回无弹簧物理、旧版宫格根本没有卡片转场)。**不是代码缺陷,未开 Q 行。**
  证据链:旧 exe 二进制无新代码特征字符串;新代码在 harness 全绿(含本次新增的两个回归守门测试)。
- **release exe 已用正确包名重建**(23:02,`cargo build --release -p aimio`,d27237f 时点源码)。
- 新增回归测试(tests/layout.rs):`gallery_hover_opens_and_recovers`(悬停开合像素级往返)、
  `gallery_transition_survives_a_held_press`(hover 建立 → 按住 300ms + 微动 → 松开的实机序列)。
- **门禁全绿**:fmt / clippy --all-targets -D warnings / test --locked(22 套 ok)/
  check-size(1 项 briefs 本地目录软上限提醒,不阻断)/ check-secrets(700 文件)。
- 版本控制:本地 git(main);无远端;无 tag。最新提交 d27237f。

## 上一轮完成了什么(3~5 条)

- 三症状排查:cpui hover/hits/帧调度链逐环验证(源码级)+ harness 复现测试(无法复现)
  → 转向构建新鲜度假设 → exe 字符串指纹(0 命中)石锤过期构建。
- 用正确包名重建 release(`-p aimio`;`-p aimio-md` 是解析库,不产 exe)。
- 新增 2 个回归守门测试;pitfall P-007 沉淀(过期构建 + 包名陷阱两个知识点)。
- 门禁全连 + 提交 d27237f;全局 memory 项目条目同步。

## 下一步(下会话从这里开工)

1. **等所有者用新 release exe 重新实机验收**:宫格手感(弹簧/按钮/转场)与 briefs/222 对照;
   验收清单 `docs/design/specs/phase-1/acceptance.md` 仍是总纲,失败项才开 Q 行。
2. Phase-1 收尾报告:`docs/design/specs/phase-1/report.md`,验收通过后按模板写。
3. 已登记缺口(backlog 意向,未建行):Switch 转场快照观测点(侧栏树行 press 不可达,现硬切)、
   宫格页标题区(原版「主页」标题,本仓未做)、图片预览(Q-074 链路一起)。
4. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **真实环境未跑**:验收清单全部 ☐ 项(网络测试连接 / 拉取模型 / 更新目录、另存为 / 导出到、
  录制键位即时生效、翻译选区端到端、目录滚轮跟随、长文档滚动与跳转手感、**重启后的恢复**
  与**添加文件夹的对话框外观**);宫格手感(弹簧/按钮/转场实机观感)也在其中——**待用新构建重验**。
- 转场 Switch 场景:侧栏树行点击进目录无 press 观测点(cpui tree 组件内部处理),硬切;
  观测点出现(补丁或组件回调)时按 gallery-cards §7.2 接入。
- 审计发现 7:`aimio-update` 未接线 + `image_agent` 零消费者——**有意随 M6**,不是遗漏。
- 翻译链路:分屏滚动同步(设置项在,行为未接,backlog)、译文视图滚动时的目录高亮。
- cpui 本机 5 个本地补丁不变(`ca4adc6` More 三点、`5fcb2b6` 界面文字取色、`3c8d4cb` 图标/行取色、
  `27dfec8` 文件夹 IFileDialog、`6af22bf` 程序化打开上下文菜单),升级 cpui 时要重放;research/02 §5。
- 窗口化残留:拖滚动条一次到底可能需要二次;首次滚过未测区域滚动条长度轻微变化;跳转首帧微调。
- 目录面板 docked 形态需 ≥1660 宽窗口;models.dev 目录首次为空;关于页更新检查 / 下载 / 安装
  待 `aimio-update` 接入;预览的 SVG / 远程图片需要产品级网络策略(红线:网络只在 translate/update)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供的 FPS HUD(roadmap backlog 🚫);Q-076 旧缓存布局迁移(决策日志 2026-12-13)。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **「实机行为与 harness 结论矛盾」先查构建新鲜度再读代码**(P-007):exe mtime 对比最后提交时间,
  或 `grep -ac '<新代码独有字面量>' target/release/aimio-md.exe`(0=旧);验收一律先
  `cargo build --release -p aimio` 再跑。**入口薄壳包名 = `aimio`**(顶层 `aimio-md/` 目录);
  `-p aimio-md` 是 Markdown 解析库,不产 exe。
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
