# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-13(会话主题:**设置三页与文档顶栏按源码落地;下一步文档正文与设置剩余细节**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 进行中;W1~W6 完成,本轮把设置页与顶栏按源码重做。
- 设置页已是**整页视图**:导航 280(与侧栏同宽、同一 `sidebar_visible` 判定)+ 内容列 720/24/40/60;
  7 区分组:通用 / 外观 / 模型 / 翻译 / 文档库 / 快捷键 / 关于。
- 模型页:提示 + 服务卡(名称 / `host · N 个模型` / 开关 / ⋯ 编辑·测试连接·删除)+ models.dev 目录卡
  (启动只读 `{cache_dir}/models-dev.json`,手动更新);「添加服务」13 预设 + 筛选 → 编辑对话框
  (API key + 测试连接、高级设置折叠、该服务的模型、已添加模型与参数、取消/保存)。
- 翻译页 = 引擎卡(免费源分支 / 大模型分支 / 空态去模型页)+ 全局卡(默认呈现方式、并发、清除缓存)。
- 文档顶栏翻译组 = 进度 + 重试(有失败)+ 翻译开关 + 更多;更多菜单 = 页面设置(页宽二级)+
  译文/对照 + 打开文件 / 保存 / 另存为 / 导出译文 / 导出到。宫格入口在右键「在宫格中打开」。
- 门禁全绿:`fmt` / `clippy --all-targets -D warnings` / `test --locked` / `check-size` /
  `check-secrets`。版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- `settings_provider` 拆出 `settings_editor` / `settings_editor_models` / `settings_probe`:
  编辑对话框按源码字段与流程重建;测试/拉取/目录更新走 thread + mpsc + waker,每帧收割。
- 模型页补目录卡与服务菜单「测试连接」;保存校验名称唯一、http(s)、key 或本地端点。
- 翻译页按 `settings_translation.rs` 重建分支(免费源测试 / 模型测试 / 关闭思考 / 清除缓存)。
- 顶栏翻译组补重试与开关;更多菜单按 `more_menu.rs` 重排(页宽二级、译文/对照、文档动作),
  新增 `save_as`;宫格入口恢复为右键菜单项(工作区根与目录)。
- `tests/layout.rs` 增至 6 项:添加服务 → 预设 → 编辑;无 key 保存被拦 + 取消;翻译分支与去模型页;
  更多菜单条目;侧栏列对齐;宫格几何。

## 下一步(下会话从这里开工)

1. **设置剩余细节逐项核对源码**:通用页(语言/启动/更新/收起侧栏/代理)文案与顺序;外观页
   (主题分组、目录停靠、默认布局、正文宽度、滚动同步;毛玻璃/不透明度按所有者决定跳过)。
2. **文档正文与预览页按源码**(`panes.rs` / `editor` / `preview`):布局分段与译文呈现、页宽生效、
   行号与高亮(渲染升级)。
3. **侧栏与源码对齐**(`rail.rs`):工作区行/目录行点击语义、展开动画、底部设置按钮态。
4. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **真实环境未跑**:测试连接 / 拉取模型 / 更新模型目录(网络)、另存为 / 导出到(系统对话框)、
  译文/对照切换后的流式视图 —— 均只在离屏截图/测试里验证过,需所有者实机确认。
- models.dev 目录首次为空(未更新过),编辑器左侧初始只有已添加模型;更新一次后才有目录列表。
- 更多菜单页宽二级是**文字行**(cpui submenu 只能放菜单行),不是源码的三张预览卡。
- 设置页「通用 · 网络代理」沿用旧实现,未按源码逐项核对。
- 侧栏、宫格、预览的既有差异项(见 backlog)未变。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **cpui 对话框固定宽**:`ui.dialog` 宽 = `theme.wider(DIALOG_WIDTH)`(约 512),不能指定;
  内容超出时面板整体滚动。原版 960 的左右两栏要改上下两段。
- **cpui `menu_item` 点击会关掉整个 popover**:需要「展开后继续留在面板里」的入口用
  `ui.submenu(...)`,不要用 menu_item 自管展开状态。
- **cpui `text_input` 没有可访问名**:placeholder 不进快照 name,Harness 无法按名点输入框;
  输入类交互只在截图里人工确认,布局测试不点输入框。`segmented` 项是 `RadioButton`。
- **图标集限制**:`IconName` 来自 cpui-icons,没有的语义用等价图标(Languages→Globe、
  Columns2→Compare、SavePlus→FilePlus、FileOutput→DownloadLine、Frame→PanelRight)。
- **后台纪律**:网络/长任务 = `std::thread` + `mpsc` + `ui.waker()`,每帧收割;
  探针结果按 target 校验,旧结果丢弃(`settings_probe`)。
- **视觉复核**:实物与源码是唯一依据;cpui 组件尺寸不同不强行对齐,但操作链要一比一。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`。
- shot:`cargo run -p aimio-app --example shot -- --page <page> --size WxH --click <name|@label|radio:label>
  --clickat x,y --hover x,y --out tmp/shots/x.png`;页面 `empty/document/preview/settings[/分区]/gallery`,
  自检变体 `settings/translation-model`(注入本地基座)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
