# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-12(会话主题:**Phase-1 W5 侧栏完成;下会话从 W6 宫格 + 真快照管线开工**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。
- **Phase-1「UI 精修重做」进行中**——[plans/phase-1-ui-rebuild.md](../docs/design/plans/phase-1-ui-rebuild.md)
  是范围合同;顺序 W1 → W1b → W2 → W3~W9 → W10,每页目标 L2、验收 = 对照 briefs/111
  + 所有者目测 + 逻辑链路零回归(A1~A11)。
- **W1~W5 完成**:单标题栏/段落行高/窗口标题;shot 离屏出图;token + Card/SettingRow;
  顶栏分组;预览渲染(frontmatter 折叠/分割线/引用线/图片居中);侧栏(工作区下拉、
  宫格入口、单工作区树 + reveal、底部设置、纯色分层)。
- 侧栏已知差异(cpui tree 常量,不冒充对齐):行高亮圆角 4(原版 9)、缩进 16(14)、
  图标 16(18);工作区下拉用 cpui `select`(带边框,原版无框文本);设置按钮居中(原版左对齐)。
- 门禁全绿:`fmt` / `clippy --all-targets -D warnings` / `test --locked` / `check-size` /
  `check-secrets`。版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- W5:App 新增 `active_workspace`;工作区下拉切换(清宫格栈)、`gallery::show` 统一入口
  (侧栏/顶栏共用);树只渲染当前工作区顶层(工作区根行取消),打开文档自动切工作区 +
  高亮 + 展开父链(reveal);底部「设置」贴底;工作区右键菜单挂到下拉。
- 侧栏底色 `bg_muted` 分层;resizable 第一栏内 `h_fill` 不铺满,侧栏改显式高度
  `window_size().1 - BAR_HEIGHT`(BAR_HEIGHT 已 pub(crate))。
- shot 新增 `--workspace`(离屏同步扫描,侧栏自检可用;`opened_file_hides_sidebar=false`)。
- 自检图:briefs/assets/phase-1/w5-*。

## 下一步(下会话从这里开工;按合同 §2 顺序)

1. **W6 宫格 + 真快照管线**(第一动作):读 [research/03 §2.5](../docs/design/research/03-ui-gap-audit-2026-12-12.md)、
   [research/04 §4B](../docs/design/research/04-offscreen-render.md)、[ADR-0002](../docs/design/adr/ADR-0002-offscreen-via-cpui-test.md):
   - 宫格页保留侧栏(现在 `MainView::Gallery` 直接全屏渲染,需并入窗口壳:侧栏 + 宫格区);
   - 文档卡 = 真快照:后台 `std::thread` worker 用 cpui-test Harness 渲染文档首屏 → 下采样
     (scale≈0.28)→ PNG → 内容哈希缓存;命中显示快照,未热回退文本微缩卡;
   - 文件夹卡(canvas 背板 / tab / 倾斜纸 / 前片)、底部「N 项」、列数公式(1440→4 / 1180→3)、
     面包屑下钻、悬停动效;
   - shot 的 gallery 页数据要能出图(同步扫描已就绪;快照管线先做回退形态也要能截图)。
2. W7 设置整页 → W8 编辑器 → W9 对话框 → W10 收尾。
3. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **W1/W3/W5 实机验证待所有者目测**(`cargo run -p aimio-md` 或桌面 `Start-Aimio-Dev.bat`):
  系统标题栏消失、边缘缩放、最大化/贴靠、侧栏拖宽、工作区切换只能实机看(A2 一票否决项)。
  2026-12-12 已修启动 panic 并实机起窗一次(空态窗口),其余交互仍待目测。
- 宫格页当前无侧栏(原版有)——W6 的窗口壳调整一并做。
- 预览已知缺口:SVG data URL 图片按链接占位;表格列宽由内容决定;大纲面板本体未实现。
- 顶栏"未激活变淡"、窗口控制 44×48 满高未做(cpui button 固定 32);W10 润色评估。
- briefs 阶段截图 20 张 + 111 的 18 张,超 check-size 软上限;W10 收尾时清理/归档
  (shot 可重生成)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **resizable 第一栏不铺满**:`ui.resizable().first(…)` 里 `h_fill` 不生效,需显式高度
  (`window_size().1 - title_bar::BAR_HEIGHT`)。侧栏已照此处理。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`。
- **cpui API 陷阱**(research/02 §3):`integrated_title_bar` 仅 macOS;多行段落禁定高;
  `ui.title` 是绘制、`ui.set_title` 才是窗口标题;图片 `size()` 不保比例;
  `ui.available_width()` 取容器宽;`ui.local` 做帧间状态;`items_stretch` 让竖线撑满;
  **快捷键键名**只认命名表与单字符(反引号要写成 mod- 加一个反引号字符,不能写 backquote),
  离屏不解析 keymap,真实启动才会崩。
- **树规格**:行高 30 / 高亮 28 由 theme.row_height,圆角/缩进/图标是 cpui tree 常量(不可调)。
- shot:`cargo run -p aimio-app --example shot -- --page document --path tmp/samples/sample.md
  --workspace tmp/samples --size 1440x900 --out tmp/shots/x.png`;样本先
  `cargo run -p xtask -- samples`。
- UI 交付循环:AI 先 shot 自检 → 对照基准修 → 所有者目测(唯一 L2 判据,P-001 不变);「检查绿 ≠ 完成」。
- 参考边界:Winc(GPL)只读禁复制;plinth(Apache-2.0)可复制留声明;quiet-md 学风格不搬码;
  路径先查 `local/paths.md`。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
