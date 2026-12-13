# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-13(会话主题:**实机三症状定位 = 弹簧 target 滞后一帧 + 变化帧不 repaint,已修**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 UI 功能面已落地(Q-085~Q-089 宫格精修
  b2edf7e),处于**所有者实机验收**阶段(清单 `docs/design/specs/phase-1/acceptance.md`)。
- **实机三症状(收回瞬间跳变 / 偶发不触发悬停 / 转场无)第二轮定位出真根因并已修**(6c4df80):
  弹簧在构建开头 advance,读到的是**上一帧**写入的悬停值;悬停变化帧弹簧不动、`moving=false`
  → 不 repaint → **帧流断**(后续移动 `hover_changed()` 已是 false 不触发重绘)→ 卡片粘在旧
  姿态,直到下一次点击才勉强动一步——粘滞 / 不打开 / 「直接回落」三症状同源。
  修复 = 悬停跨帧变化时 `request_repaint()`(card.rs),保证下一帧必然存在,弹簧拿到新目标。
- **实机诊断日志已入仓**(env `AIMIO_MD_DEBUG_GALLERY=1` → 追加写 `%TEMP%\aimio-md-debug.log`):
  spring REINIT / hover 变化 / press intent / clicked / nav / poll 捕获 / armed 存废 / start。
  下一轮仍报转场问题时**先要日志**再猜。
- **教训修正**:上一轮把三症状归因为「过期 release 构建」并写了 P-007——**该结论对用户实测
  不成立**(新构建下症状仍在),P-007 里「构建新鲜度先查」的方法论保留,但症状根因以本轮
  滞后一帧机理为准。
- release exe 已含修复重建(23:28);门禁全绿(clippy / test 22 套 / check-size / check-secrets)。
- 版本控制:本地 git(main);无远端;无 tag。最新提交 6c4df80。

## 上一轮完成了什么(3~5 条)

- cpui 源码级复盘(hot/hits/FrameClock/locals.retain/frames 递增)+ 用户二轮实测反馈
  「纸张上翻有效」确证新代码在跑 → 根因锁定滞后一帧断帧流,一行修复。
- 新增实机诊断日志链路(gallery::debug_log,3 个文件挂点)。
- release 重建并验证(诊断字符串命中 exe);门禁全绿;提交 6c4df80。

## 下一步(下会话从这里开工)

1. **等所有者用 23:28 之后的 release exe 重验三症状**:
   - 悬停粘滞 / 偶发不触发:按机理应已消失(变化帧保证下一帧);
   - 转场:修复后仍无的话,设 `AIMIO_MD_DEBUG_GALLERY=1` 复现一次,**取
     `%TEMP%\aimio-md-debug.log` 分析 press intent / armed / start 链路断在哪**。
2. 若收回手感仍「无弹簧感」:欠阻尼过冲被 `pose.flap.clamp(0.,1.)` 削平(收回方向过冲
   ≈6.7%×5px≈0.33px 不可见)——调 GALLERY_FLAP 阻尼或放开下界 clamp 前先与所有者对齐预期。
3. Phase-1 收尾报告(`docs/design/specs/phase-1/report.md`)——验收通过后按模板写。
4. 已登记缺口(backlog 意向,未建行):Switch 转场快照观测点、宫格页标题区、图片预览(Q-074)。
5. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **真实环境未跑**:验收清单全部 ☐ 项(网络测试连接 / 拉取模型 / 更新目录、另存为 / 导出到、
  录制键位即时生效、翻译选区端到端、目录滚轮跟随、长文档滚动与跳转手感、重启恢复、
  添加文件夹对话框外观);宫格手感待用修复后构建重验。
- **转场实机无动画的根因未拿到证据**:harness 按住序列全绿,实机待诊断日志。
  候选:press 帧断流清 armed / capture 失败 / animating 链(实机 FrameClock)断。
- 转场 Switch 场景:侧栏树行 press 不可达,硬切;观测点出现时按 gallery-cards §7.2 接入。
- 审计发现 7:`aimio-update` 未接线 + `image_agent` 零消费者——有意随 M6。
- 翻译链路:分屏滚动同步(backlog)、译文视图滚动时的目录高亮。
- cpui 本机 5 个本地补丁不变,升级 cpui 时要重放;research/02 §5。
- 窗口化残留:拖滚动条一次到底可能需二次;首次滚过未测区域滚动条长度轻微变化。
- 目录面板 docked 需 ≥1660 宽;models.dev 目录首次为空;关于页更新检查待 `aimio-update`;
  预览 SVG / 远程图片需产品级网络策略(红线:网络只在 translate/update)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供的 FPS HUD(roadmap backlog 🚫);Q-076 旧缓存布局迁移(决策日志 2026-12-13)。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **「实机行为与 harness 结论矛盾」两个方向都要查**(P-007 + 本轮教训):①构建新鲜度
  (exe mtime vs 最后提交;release 的 LTO 会把短字符串内联成指令立即数,`grep` 搜不到字面量
  ≠ 旧构建,要用 pdb 大小变化/诊断字符串双证);②**悬停/姿态类断帧流**——弹簧 target 若
  滞后一帧且变化帧不 repaint,粘滞/不触发三症状同源(已修,见 6c4df80)。**入口薄壳包名 =
  `aimio`**(顶层 `aimio-md/` 目录);`-p aimio-md` 是解析库,不产 exe。
- **实机诊断日志**:`AIMIO_MD_DEBUG_GALLERY=1` 时宫格悬停/按下/转场链路逐事件追加写
  `%TEMP%imio-md-debug.log`(gallery::debug_log);实机复现 harness 测不出的问题时先开它。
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
