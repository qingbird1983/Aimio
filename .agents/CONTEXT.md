# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-13(会话主题:**设置七页、顶栏、文档正文与快捷键按源码落地;下一步目录面板与侧栏**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 进行中;设置页与文档顶栏已按源码重做,
  文档正文补了几何与右键菜单,快捷键系统带录制。
- 设置页(整页视图):导航 280 + 内容列 720/24/40/60,7 区 = 通用 / 外观 / 模型 / 翻译 /
  文档库 / 快捷键 / 关于。
  - 通用:语言 / 启动时打开 / 打开文档收起侧栏 + 网络代理分组。
  - 外观:主题 + 目录停靠 / 默认布局 / 正文宽度 / 滚动同步(毛玻璃与不透明度按所有者跳过)。
  - 模型:提示 + 服务卡(⋯ 编辑·测试连接·删除)+ models.dev 目录卡 + 添加服务(13 预设 →
    编辑对话框:API key/测试连接/高级设置/该服务的模型/已添加模型与参数)。
  - 翻译:引擎卡(免费源 / 大模型 / 空态去模型页)+ 全局卡(呈现方式 / 并发 / 清除缓存)。
  - 文档库:说明 + 工作区行(移除)。
  - 快捷键:搜索 + 4 组 + 每行键位(点击录制、恢复默认);录制后立即重建键位表。
  - 关于:版本 / 许可证 / 自动检查更新(检查按钮与 HUD 待接入)。
- 文档顶栏:翻译组 = 进度 + 重试(有失败)+ 翻译开关 + 更多;更多 = 页面设置(页宽二级)+
  译文/对照 + 打开文件 / 保存 / 另存为 / 导出译文 / 导出到。宫格入口在右键「在宫格中打开」。
- 文档正文:分栏 620(320..1000);编辑器与右栏停在窗口上方 20;右栏左右 20 / 块尾 12;
  编辑器右键菜单 = 加粗 / 行内代码 / 插入链接;错误态带编码提示。
- **目录面板**:阅读栏角上的开目录按钮 + 宽 240 面板;单栏页边放得下(`240+52`)时停靠,
  否则悬浮卡(圆角/边框/阴影);左右两侧可切换(写 `config.outline_side`);开合宽度 0↔240
  动画;条目按层级缩进、当前项高亮;点条目滚到对应顶层块,滚动时当前项跟随;分栏贴右栏左缘,
  源码布局不显示。
- 门禁全绿:`fmt` / `clippy --all-targets -D warnings` / `test --locked` / `check-size` /
  `check-secrets`。版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- 目录面板落地(`outline.rs`):触发按钮、停靠/悬浮两形态、左右切换、开合动画、条目高亮、
  点击跳转、滚动跟随;`parse_units` 增标题 → 顶层块映射,预览渲染报「相对内容顶」的标题位置。
- 设置 · 通用/关于按源码归位(更新开关从通用移到关于;关于三行);快捷键页从只读表改为
  搜索 + 分组 + 录制 + 恢复默认(新文件 `settings_shortcuts.rs`)。
- 快捷键动作表扩到 18 项、四组,默认键位对齐源码;新增打开/新建/另存为/打开设置/布局三档/
  翻译三档;录制期间屏蔽全局动作;`prompt_open_file` / `prompt_save_as` / `prompt_export_to`
  收成 App 方法,菜单与快捷键共用。
- 文档正文:分栏初始 620;编辑器/右栏底部留白 20;右栏页边 20、块尾 12;编辑器右键菜单
  (加粗/代码/链接);读取失败补编码提示。
- `tests/layout.rs` 增至 9 项:新增编辑器右键菜单、快捷键录制、目录开合与条目;另加
  `parse_units` 的标题 → 块映射单测。

## 下一步(下会话从这里开工)

1. **侧栏与源码对齐**(`rail.rs`):工作区行 / 目录行点击语义、展开动画、底部设置按钮态。
2. **翻译选区**(右键第四项)与译文块级列表的「翻译此段」链接;译文模式下目录标题显示译文。
3. **预览缺口**:SVG data URL、表格列宽、行内图片。
4. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **真实环境未跑**:测试连接 / 拉取模型 / 更新目录(网络)、另存为 / 导出到(系统对话框)、
  录制新键位后立即被新键触发(离屏只验证了写入与显示)、进入对照后的流式视图。
- 目录面板:手动滚轮滚动的当前项跟随未单独截图验证(每帧按 `scroll_offset` 重算);
  docked 形态需 ≥1660 宽窗口(820 列宽 + 240 面板 + 52 缝 + 66 页边)。
- models.dev 目录首次为空,编辑器左侧初始只有已添加模型。
- 更多菜单页宽二级是文字行(cpui submenu 只能放菜单行),不是源码的三张预览卡。
- 关于页的更新检查按钮 / 下载 / 安装 / FPS HUD 待 `aimio-update` 与 HUD 接入。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **cpui 对话框固定宽**:`ui.dialog` = `theme.wider(DIALOG_WIDTH)`(约 512),内容超出整面板滚动;
  原版 960 左右两栏要改上下两段。
- **cpui `menu_item` 点击会关掉整个 popover**:需要「展开后留在面板里」的入口用 `ui.submenu`。
- **cpui `text_input` 没有可访问名**:测试不能按名字点输入框;`segmented` 项是 `RadioButton`,
  菜单项带勾选时是 `MenuItemCheckBox`。
- **快捷键录制**:`ui.input().shortcuts` 给本帧按键(`Shortcut` 的 Display 可直接进配置),
  `ui.set_keymap` 立即生效;录制中必须跳过 `handle_actions`。
- **图标集限制**:没有的语义用等价图标(Languages→Globe、Columns2→Compare、SavePlus→FilePlus、
  FileOutput→DownloadLine、Frame→PanelRight)。
- **后台纪律**:网络/长任务 = `std::thread` + `mpsc` + `ui.waker()`,每帧收割(`settings_probe`)。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`。
- shot:`cargo run -p aimio-app --example shot -- --page <page> --size WxH --click <name|@label|radio:label>
  --clickat x,y --hover x,y --out tmp/shots/x.png`;页面 `empty/document/preview/settings[/分区]/gallery`,
  自检变体 `settings/translation-model`。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
