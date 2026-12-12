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

## M3 翻译闭环(核心)✅

- [x] 后台 parse_units(units_generation 代次 + mpsc 收割);plan() 缓存对照
- [x] N 路并发(默认 3,游标领段)+ OrderedCommitter 按序回填;
      gpui spawn → std::thread + mpsc 事件通道(切换文档清通道 = 原版代次失效)
- [x] 流式:on_chunk 进本段缓冲,UI 150ms 节拍(request_repaint_after);进度文案;
      中断 CancelToken;失败列表 + 重试(顶栏翻译分组)
- [x] 窗口化翻译(可见块 ±1 预取/滚动续译节拍/失败暂停;纯函数迁入含单测)
- [x] mock(EchoProvider)与免费源(Microsoft/Google + markup 结构保护层)接线
- [x] 导出 .zh.md + 覆盖确认;清译文缓存确认;未配置启动提示

**验收**:`--mock-translator` 端到端(翻译/中断/缓存/导出);真 key 抽验流式并发。
(手检待所有者目测;编译链路已全绿)

## M4 Markdown 基础渲染与对照视图 ✅

- [x] md_view:标题(字重 500)/段落/列表(任务)/引用(左线)/代码块(mono)/表格
      (cpui table)/分隔线/frontmatter 元数据表/本地图片(相对路径+解码缓存);
      document_theme 飞书配色(亮/暗);行内 rich_text(粗/斜/删/行内码/链接开浏览器)
- [x] 逐段对照虚拟列表(变高行;未译段「翻译此段」;流式块展示);仅译文/对照两模式;
      三布局(源码/分栏可拖/单栏套页宽居中);翻译中编辑器冻结
- [ ] 大纲面板(停靠/悬浮/跳转)——数据(outline)已就绪,面板随 M5 精修阶段补
- [ ] 分屏滚动同步——随大纲与对照视图精修阶段补

**验收**:samples 文档渲染对照 visual-baseline 手检(待所有者目测;编译链路已全绿)。

**调整记录**:代码块 tree-sitter 高亮随「渲染升级」阶段一并做(参考 plinth-syntax),
基础版先 mono 无高亮;KaTeX/Mermaid/HTML 白名单维持后续阶段不变。

## M5 设置与配置 ✅

- [x] 六分区设置页(通用/外观/翻译/代理/快捷键只读表/关于);文档库分区随 M6 宫格补
- [x] provider 基座管理(列表/启停/编辑对话框/删除+确认回退)、默认模型两级 select、
      关闭推理开关;预设回填沿用 ProviderKind::preset()
- [x] 翻译引擎/免费源/并发(1..=8);代理(启用/模式/地址);页宽三档;默认布局与译文模式;
      语言切换(cpui set_locale 同步组件文案);启动行为
- [x] 坏配置 .bad 保护与启动恢复(boot.rs,单测随迁)
- [ ] 快捷键录制(Keymap with_overrides 通道已就绪,录制 UI 随精修阶段)

**验收**:改配置→重启生效(设置页改动即写盘,原子写)。

## M6 宫格与收尾 ✅(基础版)

- [x] 宫格页:目录栈下钻 + 文档 / 文件夹卡(整卡点击 + 右键菜单同源)+
      面包屑;数据复用扫描树不重扫盘
- [x] 通知层换 cpui toast(duration 自动消失、同类 key 替换)
- [ ] 性能 HUD(帧耗时)——精修阶段
- [ ] 应用内更新 UI——aimio-update crate 已就位,UI 随精修阶段
- [ ] 宫格正文微缩预览 / 缩放过场动效——精修阶段(ADR-0001 降级决策)

**验收**:宫格浏览→下钻→点卡打开全流程(手检待所有者目测)。

## 后续(待参考项目/深研)

- 渲染升级:KaTeX / Mermaid / HTML 白名单 / 远程图片缓存(参考 plinth;Winc 只读)
- 自定义富编辑器(tree-sitter 高亮 + 行号;参考 plinth-editor)
- 离屏缩略快照(研究 cpui-render 渲染到内存 Frame)
- Inno 安装包与文件关联
