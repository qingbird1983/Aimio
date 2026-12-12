# 更新日志

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/);
版本语义:阶段交付即版本(M0 = 0.1.0 起步),未经发布不占版本号。

## [Unreleased]

### Changed

- Phase-1 设置·翻译页按源码重做(2026-12-13):引擎卡片改成源码分支结构——免费源分支
  (翻译源下拉 + 测试连接,发一句短翻译走通知行)、大模型分支(模型商 → 模型 → 测试连接
  `GET /models` → 关闭思考模式),没有可用基座时给空态与「去模型页」;全局组改为
  默认呈现方式 + 并发段数(1=串行)+ 清除译文缓存。原先堆在翻译页的 provider 列表与
  默认模型行删除(基座在模型页管理、默认模型随模型商与模型下拉选择)。
- Phase-1 设置·模型页与编辑对话框按源码落地(2026-12-13):模型页补 models.dev 目录卡片
  (启动只读缓存、手动更新、失败原因)、服务行菜单补「测试连接」;编辑对话框从 4 个输入框
  扩成源码全量——API key + 测试连接、高级设置折叠(名称/地址/环境变量名/协议,错误只在点过
  保存后显示)、「该服务的模型」(搜索/拉取/全选清空/勾选/手动添加)、「已添加模型」(展开参数:
  上下文与最大输出可改,推理与附件按目录只读/开关/移除)、取消与保存。保存校验名称唯一、
  http(s) 基址、key 或本地端点;失败展开高级设置不写盘。后台拉取/测试/目录更新走
  thread + mpsc + waker,每帧收割。cpui 对话框固定 512 宽,原版 960 左右两栏改上下两段。
- Phase-1 W6 宫格重做(2026-12-13):卡片改为 canvas 全自绘(布局给尺寸、内容自己画,几何随卡宽
  等比缩放)——文件夹 = 顶部标签 + 灰背板 + 朝右上错开的三张叠纸 + 底部名称/N 项;文档卡 =
  白纸 + 标题 + 正文缩略;缩略按 Markdown 块类型分层(标题加重、列表带点、引用竖线、代码带底,
  文件头 4KB、按 mtime 缓存)。几何按实物量值:卡片宽高比 1.2、页边 24、间距 20、宽屏 4 列
  (列数/卡宽自算,cpui grid 里的 aspect_ratio 在 wrap 单元内不生效)。悬停用 `ui.animate` 抬升
  2px:文件卡淡阴影 + accent 描边,文件夹卡纸张上浮放大、纸下投影、背板加深。暗色下纸比背板
  亮一档(否则纸陷进背板)。宫格面包屑并入顶栏(目录链,点上级回退),页内不再重复一行。
- Phase-1 W5 侧栏二次返工(2026-12-13):原版侧栏是**展开文件树**——弃用 cpui `tree`(图标颜色/
  尺寸/缩进/圆角都是内部常量,改不了),改为自绘递归列表:行高 30 / 高亮 28 / 圆角 9 /
  每级缩进 14 / 图标 18,文件图标主题蓝、目录图标灰;目录行点击展开/收起,打开文档时
  展开父链;滚动沿用外层 scroll。彩色图标能力来自 cpui 的 `ui.icon(...).text_color(...)`,
  只在 tree 组件内部被写死。
- Phase-1 W3/W5 按实物复核返工(2026-12-12,briefs/111):窗口壳改为**侧栏全高、顶栏只覆盖
  主区**(此前顶栏横跨全窗);顶栏动作收敛为 布局分段 + 主题 + 更多(…)+ 窗口控制,
  打开文件/文件夹、宫格、设置、翻译与导出收进「更多」菜单;侧栏恢复原版结构——顶部右侧
  两个图标(添加文件夹 / 收起)、当前工作区行(高亮胶囊 + ∨)+ 内容树(缩进一级)+ 其他
  工作区根行(点行切换),取消带边框下拉;空态还原为纯文本(无图标按钮)。research/03
  §2.1/§2.2 的旧描述与实物不符处已修正。
- Phase-1 W5 侧栏实现(2026-12-12):`active_workspace`、树 reveal、底部设置、纯色分层;
  shot `--workspace` 同步扫描。

### Added

- Phase-1 W4 预览渲染(2026-12-12):frontmatter 默认折叠为一行(首行摘要 + 展开/收起,`ui.local`
  帧间状态);分割线用文档色 1px `#1f232926`(暗色 `#3a3f45`);引用左线 `items_stretch` 撑满;
  块级图片按正文列宽等比收缩、水平居中、alt 作 12px 题注(mdast 图片在段落内,补独立图片识别);
  表格行高 36;行内码/小控件圆角 4。shot 修正 `--page preview` 被打开文档重置布局的 bug
  (预览页在 config.default_layout 指定)。
- Phase-1 W3 窗口壳与顶栏(2026-12-12):自绘标题栏唯一(系统装饰已关);窗口标题只显示文件名;
  面包屑左对齐(父级 muted / 当前 500)。顶栏最终形态见 Changed 的实物复核返工。
- Phase-1 W2 组件层(2026-12-12):`tokens.rs` 成为界面视觉唯一真源——间距刻度 4/8/12/16/24、
  设置导航宽、主题覆盖(次按钮底色、控件 8 / 小控件 6 / 卡片 12 圆角、行高 30);
  `components.rs` 提供分组卡片 Card、设置行 SettingRow、分组标题,已接入设置页全部六个分区
  (通用/外观/翻译/代理/快捷键/关于)与 provider 基座列表。按钮/开关/分段/对话框直接用 cpui 控件,
  Chip 组以 `segmented().small()`、导航胶囊以 `sidebar_item` 落地(不重复包装)。
- Phase-1 W1b 离屏自检工具(2026-12-12):`cargo run -p aimio-app --example shot -- --page
  settings --size 1400x900 --theme dark --out tmp/shots/settings.png`——cpui-test Harness 无窗口
  渲染任意页面为 PNG(empty/document/preview/settings/gallery,`--path` 指定文档或目录,
  `--tree` 打印可访问性元素树);cpui-test / cpui-render 只进 aimio-app dev-dependencies。
  AI 自检截图成为每页交付循环的前置(ADR-0002)。
- Phase-1 立项(2026-12-12):UI 精修重做合同定稿(plans/phase-1-ui-rebuild.md,W1 硬 bug →
  W1b 离屏自检工具 → W2 组件层 → W3~W9 逐页 → W10 收尾,目标 L2,验收 = 逐页对照
  briefs/111 所有者目测 + 逻辑链路零回归)。
- 离屏渲染能力确认(2026-12-12):rune(MIT)调研定调「不移植代码、参考工作流」;
  cpui 官方测试 crate cpui-test 提供无窗口渲染——ADR-0002 采用其做 AI 自检工具(shot)
  与宫格真快照管线,ADR-0001 的快照降级项升级;调研沉淀 research/04,
  research/02「无离屏渲染」结论已修正。

### Fixed

- 真实窗口启动 panic(2026-12-12):`InlineCode` 的默认键位写成 `mod-backquote`,cpui 键名表里
  没有该名(`Shortcut::parse` 只认命名键表与单字符),`Keymap::bind` 在 debug 构建直接
  `debug_assert` panic——表现为双击启动闪退。改为 `` mod-` ``;配置里的坏键位覆盖改为忽略
  (原版「坏键位不崩」口径),不再 debug 断言。离屏 shot 不解析 keymap,所以此前未暴露。
- Phase-1 W1 硬 bug(2026-12-12):双标题栏——`Options::integrated_title_bar` 仅 macOS 生效,
  Windows 改用 `decorations(false)` + 已就位的自绘顶栏/窗口按钮,系统标题栏消失;
  预览多行段落文字重叠——根因是段落容器 `.h(LINE_HEIGHT)` 定高,改由 `rich_text.line_height(26)`
  自动换行长高;窗口标题误用 `ui.title`(会画成页面顶部大标题)改 `ui.set_title`,且标题只显示
  文件名而非全路径。cpui 用法核实结论沉淀 research/02 §3 纪律 10/11。

- 治理对齐(2026-12-12):T2 治理体系装机——standards 00~10、.agents 交接中枢、ADR 制、
  Phase/Q 双轨看板、UI 视觉基准与页面清单、check-size/check-secrets 执行器;
  工作方式立规「先设计文档后代码」。UI 验收未过的差距审计沉淀 research/03。

- M3 翻译闭环:全文与窗口化翻译、N 路并发 + 按序回填、流式进度、中断与失败重试、
  块哈希缓存(作用域隔离)、免费源(Microsoft/Google)与 mock 演示引擎、导出 `.zh.md`。
- M4 渲染:Markdown 基础渲染(标题/段落/列表/引用/代码块/表格/本地图片/
  frontmatter)、逐段对照虚拟列表(翻译此段)、源码/分栏/单栏三布局、明暗文档主题。
- M5 设置页:通用/外观/翻译/代理/快捷键/关于;provider 基座管理与默认模型;
  语言与主题即时切换。
- M6 宫格:目录栈下钻 + 卡片网格 + 右键菜单同源;通知层 toast 化。

- M0 骨架:Rust workspace(eight members)、逻辑层五 crate 自 Aimio v0.1.4 迁入
  (aimio-md / aimio-translate / aimio-config / aimio-i18n / aimio-update)、xtask。
- 应用身份隔离:配置目录 `%APPDATA%\Aimio-MD`(XDG:`aimio-md`)、环境变量前缀
  `AIMIO_MD_*`、bin 产物 `aimio-md.exe`;与原 Aimio 可并存。
- UI 层 `crates/aimio-app`:cpui 0.3(CPU 渲染)窗口空壳——1400×900、自绘标题栏。
- 工程规范 `AGENTS.md`(分层红线 / 600 行上限 / 原子写 / 门禁 / 许可证边界)。
- `docs/`:文档地图、架构说明、路线图看板、ADR-0001(cpui 换栈决策)。
