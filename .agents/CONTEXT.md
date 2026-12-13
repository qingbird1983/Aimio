# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-13(会话主题:**Phase-1 收尾——性能 HUD、README、实机验收清单**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 的 UI 功能面已按原版逐页落地,
  进入**所有者实机验收**阶段;验收清单在 `docs/design/specs/phase-1/acceptance.md`。
- 设置页(整页视图)7 区:通用 / 外观 / 模型 / 翻译 / 文档库 / 快捷键 / 关于;
  导航 280 与侧栏同宽、同一 `sidebar_visible`;内容列 720/24/40/60。
  - 关于:版本 / 许可证 / **性能 HUD 开关**(会话内状态,不落盘)/ 自动检查更新。
- **性能 HUD**(`hud.rs`):右下角悬浮卡,MAX FPS / FRAME / P95 / DROP + 120 帧轨迹
  (按 16.7ms 预算三档着色);点击折叠成小号帧率标签。cpui 无 frame trace,以帧间隔近似
  帧耗,>100ms 的空闲间隔丢弃(静止窗口不重绘)。不做 GPU/CPU/MEM 与右键 FPS 切换。
- 文档顶栏:翻译组(进度 + 重试 + 开关 + 更多);更多 = 页面设置(页宽二级)+ 译文/对照 +
  打开文件 / 保存 / 另存为 / 导出译文 / 导出到。宫格入口在右键「在宫格中打开」。
- 文档正文:分栏 620(320..1000);编辑器与右栏停在窗口上方 20;右栏左右 20 / 块尾 12;
  编辑器右键 = 加粗 / 行内代码 / 插入链接 / 翻译选区;错误态带编码提示。
- 目录面板:触发按钮 + 宽 240;单栏页边放得下(`240+52`)时停靠,否则悬浮卡;左右可切换;
  开合宽度动画;条目层级缩进与滚动跟随;译文模式下已缓存译文的标题显示译文。
- 侧栏行交互:工作区根行 / 目录行整行点击进该目录宫格并切换展开;文件行打开文档;
  行尾「…」悬停出现(与右键同一份菜单),工作区行另有「+」;子树展开/收起有高度过渡;
  行与菜单渲染在 `sidebar_row.rs`。
- 翻译选区:右键第四项 / `Ctrl+Shift+T`,译文空行接在选区之后(原文保留),独立于全文批次、
  不写块缓存,后台线程 + mpsc + waker。
- 预览图片:本地 png/jpeg/webp 与 base64 data URL 解码;远程图 / SVG / 解码失败按占位;
  表格列宽按内容比例分配。
- 门禁全绿:`fmt` / `clippy --all-targets -D warnings` / `test --locked` / `check-size` /
  `check-secrets`。版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- 性能 HUD:开关接入设置·关于;右下角卡片(MAX FPS / FRAME / P95 / DROP + 轨迹 + 三档着色),
  点击折叠;采样滤掉 0ms 与 >100ms 间隔;关闭时清空样本。单测覆盖采样与统计。
- 实机验收清单 `docs/design/specs/phase-1/acceptance.md`:10 组 70 余项,标明需要真实窗口 /
  网络 / 系统对话框,AI 不代勾。
- README:当前状态改为 Phase-1 UI 对齐阶段,亮点补「按原版对齐的桌面 UI」。
- 施工图补第 17 节(FPS HUD)与差异说明;`shot` 支持 `--page document+fps`(灌样本截图)。

## 下一步(下会话从这里开工)

1. **等所有者按验收清单实机过一遍**,结果回填清单;失败项逐条开 Q 行修复。
2. **Phase-1 收尾报告**:`docs/design/specs/phase-1/report.md`(按 `_report-template.md`),
   在验收通过后写;验收前不写结论。
3. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **真实环境未跑**:验收清单全部 ☐ 项(网络测试连接 / 拉取模型 / 更新目录、另存为 / 导出到、
  录制键位即时生效、翻译选区端到端、目录滚轮跟随、译文目录标题、HUD 读数与折叠手感)。
- 目录面板 docked 形态需 ≥1660 宽窗口(820 列宽 + 240 面板 + 52 缝 + 66 页边)。
- models.dev 目录首次为空,编辑器左侧初始只有已添加模型。
- 更多菜单页宽二级是文字行(cpui submenu 只能放菜单行),不是源码的三张预览卡。
- 关于页的更新检查按钮 / 下载 / 安装待 `aimio-update` 接入。
- 预览的 SVG / 远程图片:需要产品级网络策略(红线:网络只在 translate/update)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **cpui 没有 frame trace**:`FrameOutput` 不带耗时,HUD 只能用 `ui.input().time` 的帧间隔
  近似,并把 >100ms 的空闲间隔丢掉;测试 harness 的帧时间恒定(0ms),截图靠 `hud.demo()` 灌样本
  ([P-002](../../.agents/pitfalls/P-002-cpui%20无帧耗时采集,HUD%20只能用帧间隔且测试帧时间为常量.md))。
- **cpui 对话框固定宽**:`ui.dialog` = `theme.wider(DIALOG_WIDTH)`(约 512),内容超出整面板滚动。
- **cpui `menu_item` 点击会关掉整个 popover**:需要「展开后留在面板里」的入口用 `ui.submenu`。
- **cpui `text_input` / `switch` 没有可访问名**:测试不能按名字点;`segmented` 项是 `RadioButton`。
- **快捷键录制**:`ui.input().shortcuts` 给本帧按键,`ui.set_keymap` 立即生效;录制中跳过 `handle_actions`。
- **后台纪律**:网络/长任务 = `std::thread` + `mpsc` + `ui.waker()`,每帧收割(`settings_probe`)。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`。
- shot:`cargo run -p aimio-app --example shot -- --page <page> --size WxH --click <name|@label|radio:label>
  --clickat x,y --hover x,y --out tmp/shots/x.png`;页面 `empty/document/preview/settings[/分区]/gallery`;
  后缀 `+fps` 打开 HUD 并灌样本。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
