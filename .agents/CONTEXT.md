# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-13(会话主题:**侧栏悬停取色与拖宽热区**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 的 UI 功能面已落地,性能问题已用基准量出并
  修掉;进入**所有者实机验收**阶段(清单 `docs/design/specs/phase-1/acceptance.md`)。
- **性能**:10 万字文档预览从 **24.1ms/帧(约 40 FPS)降到 1.2~1.3ms/帧**,打开帧 86.8→16.0ms。
  做法:预览按「上一帧滚动偏移 ± 800px」只声明可见顶层块,未声明块用固定高度占位;
  每块实测高度按文档缓存(编辑重解析保留前缀,换文档清空);目录标题与跳转用全量前缀和,
  跳转后按实测高度收敛(≤8 帧)。代码在 `md_window.rs` + `md_view::render_document`。
- **性能基准**:`examples/perf.rs`(release 离屏,`cargo run -q --release -p aimio-app --example perf -- tmp/samples/long.md`)。
  测量方法、cpui 能力边界、残留见 `docs/design/research/05-preview-frame-budget.md`。
- **FPS HUD 已移除**(所有者判定:GPUI 特供,cpui 测不出绘制成本)。`hud.rs`、设置·关于开关、
  `shot` 的 `+fps` 后缀全部删除;`pages.md` 记为 🚫 不做,roadmap backlog 有理由记录。
- 设置页 7 区(导航 280):通用 / 外观 / 模型 / 翻译 / 文档库 / 快捷键 / 关于
  (版本 / 许可证 / 自动检查更新)。
- 文档顶栏:翻译组(进度 + 重试 + 开关 + 更多);更多 = 页面设置(页宽二级)+ 译文/对照 +
  打开文件 / 保存 / 另存为 / 导出译文 / 导出到。宫格入口在右键「在宫格中打开」。
- 文档正文:分栏 620(320..1000);阅读页边 20 / 块尾 12;编辑器右键 = 加粗 / 行内代码 /
  插入链接 / 翻译选区;错误态带编码提示。单栏、分栏右栏、全宽统一左右各 24px 边距。
  源码区(分栏左栏 / 源码页)无边框/焦点环,左右 24px,上下与预览页对齐(上 5 / 下 12)。
- 阅读区状态栏:底部 22 高细条常驻、无底色/分隔线(与阅读区同色),靠右 `字数 N · 行数 N`;
  内容默认隐藏,设置 › 外观 › 文档 ›「显示状态栏内容」可开。
- 目录面板:触发按钮 + 宽 240;单栏页边放得下(`240+52`)时停靠,否则悬浮卡;左右可切换;
  开合宽度动画;条目层级缩进与滚动跟随;译文模式下已缓存译文的标题显示译文。
  平铺/悬浮共用同一坐标(触发与头部按钮不移位),面板距文档区边缘统一 4px,悬浮 95%
  不透明、最高到状态栏上方 4px(状态栏关时到窗口底 4px);平铺底边与正文视口底对齐。
  切右侧时头部两按钮镜像,收起贴面板外侧。
- 侧栏行交互:目录行整行点击进该目录宫格并展开;工作区根行整行点击折叠/展开整棵
  树(收起时只剩名称一行:Folder + ›;展开 FolderOpen + ⌄;高度过渡),不切走当前视图;
  打开文档时自动展开到该文件。行尾「…」悬停出现
  (与右键同一份菜单),工作区行另有「+」;子树展开/收起有高度过渡;行与菜单在 `sidebar_row.rs`。
- 侧栏与宫格联动:宫格下钻 / 卡片点击 / 面包屑回退都同步树——展开到当前目录、高亮
  该行、其余展开项收起(回退逐级收叠);树上点目录同步宫格。实现在 `sidebar::sync_to`
  与 `gallery::sync_tree`。多工作区行按添加顺序固定,当前行原地展开树,点其他行只切换
  不换位;各工作区展开状态独立。所有工作区根行共用 `workspace_row` 网格(12 箭头槽 +
  图标 18 + 名称 + 箭头),一级目录左对齐、点击区域不缩进。路径统一 `workspace::plain`
  去 `\\?\` 前缀。
  悬停/选中用 `tokens::row_fills`(前景色叠加),设置页导航与 ghost 按钮同一套;侧栏右缘
  5px 把手可拖宽(与 cpui 分栏同一套:悬停/拖动时 accent 发丝线 + 横向缩放光标)。
- 图标标准(`docs/design/ui/icon-system.md`):内容图标三档 12/16/20;图标按钮一律
  `components::icon_button`(24×24,small 档);默认浅灰、悬停变前景。顶栏/侧栏/设置页与浮层
  按钮已统一,窗口控制 44×48 例外。
- 翻译选区:右键第四项 / `Ctrl+Shift+T`,译文空行接在选区之后(原文保留),独立于全文批次、
  不写块缓存,后台线程 + mpsc + waker。
- 预览图片:本地 png/jpeg/webp 与 base64 data URL 解码;远程图 / SVG / 解码失败按占位;
  表格列宽按内容比例分配。
- 门禁全绿:`fmt` / `clippy --all-targets -D warnings` / `test --locked` / `check-size` /
  `check-secrets`。版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- 界面字体标准(`docs/design/ui/typography.md`):字号基准 13(plinth 口径)、界面只用 400
  字重;默认浅灰、悬停/选中加深(cpui `5fcb2b6`)。
- 图标按钮两档:主工具条 `toolbar_button` 32×32(顶栏/侧栏头部),行内 `icon_button` 24;
  布局分段 medium 与按钮等高。
- 列表行高亮:高亮高 = 行高 − 2、上下各留 1(相邻高亮 2px);只在悬停/选中出现,未交互透明。
  侧栏树/工作区、设置导航、菜单、combobox 同基准(`Style::item`,cpui 补丁)。菜单一律
  `dropdown_menu`(与右键同一 `menu_panel`,项间 0),不再用 popover 承载菜单项。
- 目录悬浮卡片:与平铺同坐标(上/左/右 4px),95% 不透明,最高到距窗口底 4px;右侧头部
  按钮镜像。
- 阅读区状态栏:底部细条靠右显示字数/行数,设置 › 外观 › 文档可开关。
- 全宽正文按文档区可用宽计算、左右各 24px;修掉按整窗宽溢出主区、把顶栏图标和 Windows
  窗口按钮挤出窗口的问题。
- 顶栏面包屑:完整路径一直显示到底(修了 workspace 根 canonical 与文档原路径 strip 失败的
  坑,见 `P-003`);左移到主区 10px 与目录按钮对齐;无背景高亮、当前项不加粗,浅灰→悬停/当前
  加深;目录与工作区根可点回宫格。
- 图标标准落地(`docs/design/ui/icon-system.md`):内容图标三档 12/16/20、图标按钮统一
  `components::icon_button`(24×24、small);顶栏/侧栏/设置页/浮层全部改走它,布局分段也 small。
- cpui 补丁(3c8d4cb):按钮图标改浅灰、悬停加深;菜单图标同一套;ghost 悬停底不再与 muted
  面板同色。窗口控制图标 14 / 盒 44×48 保留为系统例外。
- 侧栏 / 当前工作区 / 设置导航 / ghost 按钮的行悬停与选中改为前景色叠加(原版
  `hover_fills` 口径),在 muted 底板上终于可见。
- 侧栏拖宽与 cpui 分栏把手统一:5px 热区、accent 发丝线,悬停/拖动亮、移走灭;
  像素测试锁定四段状态(悬停亮 / 拖动中亮 / 释放仍亮 / 移走灭)。
- cpui 本地补丁增至 2 个(`3c8d4cb` 图标/行取色、`27dfec8` 文件夹对话框),升级 cpui 要重放。

## 下一步(下会话从这里开工)

1. **页面精修剩余两块**:侧栏文件树逻辑、宫格卡片(图标/字体/行距/按钮已统一;这两块
   下一轮从这里开工)。
2. **等所有者按验收清单实机过一遍**(§8 性能项已换成基准 + 手感),失败项开 Q 行修。
3. **Phase-1 收尾报告**:`docs/design/specs/phase-1/report.md`,验收通过后按模板写。
4. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **真实环境未跑**:验收清单全部 ☐ 项(网络测试连接 / 拉取模型 / 更新目录、另存为 / 导出到、
  录制键位即时生效、翻译选区端到端、目录滚轮跟随、长文档滚动与跳转手感、**重启后的恢复**
  与**添加文件夹的对话框外观**)。
- 翻译链路已按原版逐项审计(`research/06`);未接线的只剩:分屏滚动同步(设置项在、行为未接,
  backlog)、译文视图滚动时的目录高亮(原版也只跟原文预览)。
- cpui 本机有 4 个本地补丁(`ca4adc6` More 三点、`5fcb2b6` 界面文字取色、`3c8d4cb` 图标/行
  取色、`27dfec8` 文件夹 IFileDialog),升级 cpui 时要重放;记录在 research/02 §5。
- 窗口化残留:拖滚动条一次到底可能需要二次(未测块用估计,真实内容更高约 20%);
  首次滚过未测区域时滚动条长度会轻微变化;跳转首帧可能有一次微调。
- 译文视图已用 cpui `ui.list` 逐行虚拟化;原文预览与译文视图的滚动互不同步。
- 目录面板 docked 形态需 ≥1660 宽窗口(820 列宽 + 240 面板 + 52 缝 + 66 页边)。
- models.dev 目录首次为空,编辑器左侧初始只有已添加模型。
- 更多菜单页宽二级是文字行(cpui submenu 只能放菜单行),不是源码的三张预览卡。
- 关于页的更新检查按钮 / 下载 / 安装待 `aimio-update` 接入。
- 预览的 SVG / 远程图片:需要产品级网络策略(红线:网络只在 translate/update)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供的 FPS HUD(见 roadmap backlog 🚫 行);理由与替代方案在 research/05。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **cpui `ui.animate` 的时长按数值跨度缩放**:一次 0→1 的过渡耗时 = `theme.motion`(默认 0.12s),
  跨得越大越慢;喂像素值(0→240)会把时长放大 240 倍(28.8s)。**只喂 0..1 进度,再乘目标值**。
  目录面板曾因此「展开要几秒」;`sidebar` 折叠与宫格抬升喂的就是 0..1,没这个毛病。
- **译文视图自带滚动**:`translate_view` 用 `ui.list` 自己滚;不要包在 `ui.scroll` 里——
  列表视口高度会成 0,阅读区白板。原文预览相反:它用 `ui.scroll` + 窗口化。
- **滚动跟随靠 `visible_blocks`**:译文视图每帧把 `ui.list` 的可见行写进 `App.visible_blocks`;
  窗口化翻译只认这个字段(没有就按首屏 0..8)。新增滚动入口时要同步写,否则「只译首屏」。
- **`ui.list` 的行容器是 row**:一行要放多个块(对照 = 原文 + 引用译文)时,先把整行包进
  `column().w_fill()`,否则块会左右并排。
- **译文行是 Markdown**:数据面用 `render_blocks`(aimio-translate),渲染用
  `md_view::render_markdown`;进入译文视图先建行(未译回落原文 + 「翻译此段」),别白板等第一批。
- **全局消息位置**:`App::ui` 每帧 `set_toast_position(BottomCenter)`;消息只走 cpui toast,
  不自绘面板。表单校验等页内结果行不算消息面板。
- **动效唯一入口 `motion.rs`**:展开/收起一律 `motion::fold`(侧栏/目录/文件树,进度 0..1 乘尺寸)、
  悬停反馈 `motion::hover`;禁止在业务代码里直接 `ui.animate`(时长按数值跨度缩放,0→240 会慢
  240 倍)。对话框/弹层/accordion 的动画由 cpui 内建(同一 `theme.motion`),不叠第二层。
- **窗口化与 spacer**:未渲染块的高度靠 `BlockWindow` 的占位;`rect.h` 是上一帧布局,首帧为 0,
  所以首屏要一两帧校准。块间距必须只计一次(pb 在块内,不要再加 gap,否则整篇高估)。
- **cpui 无帧耗时**:`FrameOutput` 不带耗时;真实窗口帧间隔没有可靠探针(P-002)。
  性能结论以 `examples/perf.rs` 的离屏数据为准,并注明「应用层,不含呈现」。
- **cpui 对话框固定宽**:`ui.dialog` = `theme.wider(DIALOG_WIDTH)`(约 512),内容超出整面板滚动。
- **cpui `menu_item` 点击会关掉整个 popover**:需要「展开后留在面板里」的入口用 `ui.submenu`。
- **cpui `text_input` / `switch` 没有可访问名**:测试不能按名字点;`segmented` 项是 `RadioButton`。
- **快捷键录制**:`ui.input().shortcuts` 给本帧按键,`ui.set_keymap` 立即生效;录制中跳过 `handle_actions`。
- **后台纪律**:网络/长任务 = `std::thread` + `mpsc` + `ui.waker()`,每帧收割(`settings_probe`)。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`。
- shot:`cargo run -p aimio-app --example shot -- --page <page> --size WxH --click <name|@label|radio:label>
  --clickat x,y --scroll x,dy --wait-ms 500 --hover x,y --out tmp/shots/x.png`;页面
  `empty/document/preview/settings[/分区]/gallery`。大文档要 `--wait-ms 500` 等后台解析。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
