# 路线图与看板

里程碑即验收:每级全绿(门禁 + 手动验收清单)才算完成。工程约定见根 `AGENTS.md`。

## M0 骨架与逻辑层移植 ✅

- [x] git 仓库、workspace(eight members)、rust-toolchain、.gitignore/.editorconfig
- [x] 逻辑层五 crate 迁入(含集成测试 1,654 行)
- [x] 身份隔离:配置目录 Aimio-MD / env 前缀 AIMIO_MD_* / bin aimio-md.exe
- [x] UI 层窗口空壳(1400×900、自绘标题栏)
- [x] AGENTS.md / README / CHANGELOG / docs 骨架
- [x] 门禁全绿(fmt / clippy -D warnings / check / test)

**验收**:窗口打开显示占位内容;`cargo test --locked` 全绿(191 通过)。

## M1 文档与文件 ✅

- [x] `document.rs`:载入/切换/未保存拦截;`save.rs` 原子写;dirty 判定(内容比对)
- [x] 文件对话框(打开文档/文件夹);命令行参数(文档/文件夹/--mock-translator);启动恢复
- [x] 侧栏:cpui `tree` 文件树(workspace.rs 扫描规则迁入)、添加文件夹、拖宽(resizable
      + 350ms 防抖落盘)、收起/展开
- [x] 右键菜单与文件操作(重命名/回收站删除/移动/新建/副本;rewrite_path_prefix 迁入;
      菜单单一真源 menu.rs)
- [x] 顶栏:面包屑、布局分段(源码/分栏/预览)、主题切换、打开按钮、窗口控制与拖拽区
- [x] 未保存三选对话框(通用 dialog 三按钮 + close_requested 拦截)
- [x] 启动状态提示(配置错误 / provider 未配置指引)

**验收**:开文件夹→切文档→改→Ctrl+S→关窗确认全流程;双语/主题切换即时生效。
(窗口内手检待所有者目测;门禁与构建链路已全绿)

## M2 编辑器 ✅

- [x] textarea(mono)+ dirty 联动(防抖镜像 source 随 M3 解析落位)
- [x] 选区命令(加粗 Ctrl+B / 行内代码 Ctrl+` / 链接 Ctrl+K;wrap_plan/link_plan
      迁入 + 单测;翻译选区随 M3)
- [x] 查找替换面板(自做:Ctrl+F/H、命中计数、跳转、单处/全部替换、当前命中高亮)

**验收**:编辑→选区命令→查找替换→undo/redo。

## M3 翻译闭环(核心)

- [ ] 后台 parse_units(units_generation 代次);plan() 缓存对照
- [ ] N 路并发(默认 3,游标领段)+ OrderedCommitter 按序回填 + 会话代次失效
- [ ] 流式:on_chunk+mpsc 缓冲,UI 150ms 节流回填;进度文案;中断;失败列表+重试
- [ ] 窗口化翻译(可见块 ±1 预取/滚动续译/失败暂停)
- [ ] mock(EchoProvider)与免费源(Microsoft/Google + markup 结构保护层)
- [ ] 导出 .zh.md + 覆盖确认;清译文缓存确认;未配置置灰

**验收**:`--mock-translator` 端到端(翻译/中断/缓存/导出);真 key 抽验流式并发。

## M4 Markdown 基础渲染与对照视图

- [ ] md_view:标题/段落/列表(任务)/引用/代码块(tree-sitter→rich_text 多色)/表格/
      分隔线/本地图片/frontmatter 元数据表;document_theme 飞书配色
- [ ] 逐段对照虚拟列表(未译段「翻译此段」);四视图 × 三布局;分栏 resizable;滚动同步
- [ ] 大纲面板(停靠/悬浮/跳转)

**验收**:samples 文档渲染对照 visual-baseline 手检。

## M5 设置与配置

- [ ] 六分区设置页(provider 管理/翻译/代理/外观/快捷键/关于);300ms 防抖落盘;坏配置 .bad 保护
- [ ] 快捷键录制(Keymap with_overrides 序列化)

**验收**:改配置→重启生效。

## M6 宫格与收尾

- [ ] 宫格页(文本微缩卡/文件夹卡/面包屑下钻/缩放过场)
- [ ] 通知层(toast)、性能 HUD(帧耗时)、应用内更新
- [ ] CHANGELOG 0.1.0、视觉基准对齐

## 后续(待参考项目/深研)

- 渲染升级:KaTeX / Mermaid / HTML 白名单 / 远程图片缓存(参考 plinth;Winc 只读)
- 自定义富编辑器(tree-sitter 高亮 + 行号;参考 plinth-editor)
- 离屏缩略快照(研究 cpui-render 渲染到内存 Frame)
- Inno 安装包与文件关联
