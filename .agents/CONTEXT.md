# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**Phase-3 W0 地基落地——分发器/解析扩展/排版规格表/依赖许可/cpui spike**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1 所有者实机验收通过(§10 卸载式清理 blocked);
  Phase-2 全部收尾(W3 手感很好),阶段报告 `docs/design/specs/phase-2/report.md` 定稿。
- 项目定位与原版 UI 设计已复刻完成;本轮功能加强不跟原版走(自研/适配,ADR-0004 取代 ADR-0003)。
- **Phase-3 合同已定稿**(`docs/design/plans/phase-3-markdown-upgrade.md`):
  W0~W5 全做、不预设顺延/缩减;仅新增 `gif`+`roxmltree`(已登记 standards/02 附录 A);
  不引 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/image;不增 crate/不改配置 schema。
  - W1 代码块:plinth-syntax(Apache-2.0)裁剪适配自研词法高亮 + 亮暗高亮 token 表 + 语言标签/
    悬停复制纯代码/≥2 行行号/默认软折行 + 按块会话内切横滚。
  - W2 公式:自研 TeX 子集(参考 plinth math)+ cpui canvas + KaTeX 字体(OFL 1.1);子集外回退。
  - W3 Mermaid 高频子集(参考 plinth diagram)+ SVG 基础子集(`roxmltree`)+ GIF 首帧(`gif`)+
    远程图片经 aimio-update(ureq+代理+磁盘缓存)。
  - W4 HTML 白名单 + 脚注上标/回链 + 引用定义解析 + `==高亮==`;W5 表格富文本/宽表横滚 + lightbox。
  - 不做:编辑器高亮/行号(backlog);任务回写/表格复制/GIF 动画/文内锚点/相对链接/完整 SVG/
    更多图类型/LaTeX 子集外真排版;嵌套有序列表字母编号(已知差异)。
- **Phase-3 W0 实现完成(2026-12-15,待所有者 shot 目测确认排版数值)**:
  - `preview/` 拆 `md_view` 分发器 + 环节模块 `code/math/mermaid/html/footnote.rs`(image=`md_image.rs`);
    W0 各环节保持拆分前回退行为。
  - `aimio-md`: 启用 math 构造(`Math`/`InlineMath`);`NodeKind::Highlight`(`==高亮==`,range 含标记,
    保留原文偏移/块切片;转义按原文绝对位置判断);`link_definition`/`footnote_definition` API。
  - `document_theme::TYPOGRAPHY` 单一规格表(ArcMD/Quiet.md):正文 16/26、块距 8;页 top48/bottom20/
    margin24;列宽 820/1040/全宽;标题 26/22/20/18/16 行高 36.4/30.8/28/25.25/26 上下间距按表、
    字重 500;首块 H1 34/55.25/下22;块间距 max 合并;代码 14/22/pad12/圆角8/卡片头36;
    表格 14/22/pad14·7/行高46;引用 2/14;列表缩进24/间距4;图片 680/题注12。
  - 依赖/许可:`gif 0.14.2`/`roxmltree 0.20` 已锁 `Cargo.lock`(W0 在 app `[dev-dependencies]`,
    W3 移入 `[dependencies]`);20 个 KaTeX ttf + `OFL.txt` 在 `assets/fonts/katex/`;
    `licenses/plinth/{LICENSE,NOTICE}` + 根 `THIRD-PARTY-NOTICES.md`;`preview/fonts.rs` 注册
    `FontSpec::Bytes` KaTeX_Main-Regular,`boot::run` 接 `Options::fonts`,`lib.rs` 导出
    `document_fonts()`(shot/perf 注入)。
  - cpui spike:`FontSystem::new` 加载内置字体 `metrics/measure` 通过;canvas `Path` + `fill_path` +
    `Painter::measure/text` 离屏测试通过;`Ui::copy_text` 存在(复制按钮无需补丁)。
  - xtask `sample.md` 扩全块(多语言/长行代码、mermaid、公式、宽表、`==高亮==`、引用链接、HTML、
    GIF/远程图);shot `tmp/shots/w0-preview-light.png` / `w0-preview-dark.png` 待所有者目测。
- 当前门禁(2026-12-15 W0):fmt / clippy(-D warnings) / check / test(workspace,app lib 94+layout 32)/
  check-size / check-secrets 全绿;`govern verify` 仍为既有 15 项历史失败(.zcode 偏差登记 +
  phase-1 旧占位符/断链),W0 新文件未被点名。本地 git(main),无远端无 tag。

## 上一轮完成了什么(3~5 条)

- Phase-3 W0:preview 分发器+五环节拆分、aimio-md 解析扩展、`TYPOGRAPHY` 规格表、gif/roxmltree+
  KaTeX OFL/plinth 许可、cpui API spike 测试、xtask 全块样本、离屏 light/dark shot。
- Phase-3 三轮 grilling 定稿后按所有者定调修订为自研/适配路线;ADR-0004 取代 ADR-0003。
- 调研沉淀:research/11(原版基线/plinth/本仓现状)、research/12(依赖归因、cpui API、ArcMD 规格、
  Winc/plinth 技术栈、许可与可自改性)。

## 下一步(下会话从这里开工)

1. **请所有者目测 W0 排版 shot**(`tmp/shots/w0-preview-light.png` / `-dark.png`;重生成:
   `cargo run --offline -q -p xtask -- samples` + `aimio-app --example shot -- --page preview
   --path tmp/samples/sample.md --size 1400x900 [--theme dark]`),确认 `TYPOGRAPHY` 数值
   (尤其首 H1 34/55.25、标题行高/上下间距、页首 48/尾 20、表格行高 46);调整只改规格表与设计稿。
2. **W1 开工**:读 Phase-3 合同 W1 + `docs/design/specs/phase-3/00-w0-foundation.md`;复制/裁剪
   plinth-syntax(Apache-2.0,保留声明)适配 `preview/code.rs`;spans 按块缓存转 `rich_text`;
   高亮 token 表入 `document_theme`;代码块标题栏/语言标签/复制/行号/折行↔横滚按合同逐项。
3. W2 补齐 `preview/fonts.rs` 20 个 KaTeX 字体栈;W3 把 gif/roxmltree 移入 app `[dependencies]`。
4. Phase-1 验收清单由所有者并行收尾(仅 §10 blocked);审计 10 实机抽验待做;发布/Q-098 仍阻塞。

## 未决问题

- **W0 排版数值待所有者 shot 目测**:规格表/设计稿 `specs/phase-3/00-w0-foundation.md` §3 与
  `document_theme::TYPOGRAPHY` 已实现;目测要调只改这一处并同步设计稿。
- **自研子集边界**:TeX 子集、Mermaid 子集(flowchart/sequence/可选 pie)、SVG 基础元素集合在
  W2/W3 设计稿定稿,子集外一律回退源码/占位并记 backlog。
- **依赖版本线**:`gif 0.14.2`/`roxmltree 0.20.0` 已锁 `Cargo.lock`(W0 dev-deps);不得再新增
  未登记 crate;W1 plinth 代码保留 Apache-2.0 版权/来源声明;KaTeX 字体 OFL 1.1 保留 `OFL.txt`。
- Phase-1 卸载式清理 blocked(未安装过);Q-098 外部条件(CI ubuntu + `F:/` cpui 路径;更新源仍指
  原项目 `aimio-update/src/github.rs:15`,接线前必须改否则会替换用户为原版 Aimio)。
- i18n 宏级 CI 消费检查仍在 backlog;cpui `ui.image` 真实转场帧不渲染(已用 `custom_area` 绕过);
  Switch 场景树行 press 不可达;翻译链路分屏滚动同步/译文滚动目录高亮待做;目录面板 docked 需
  ≥1660 宽;models.dev 首次为空;设置页返回入口宽度固定 256 待定;是否新增 crate 批准前不做;
  briefs 超软上限与 tmp/ 文件数待清理。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-3 路线(ADR-0004)**:功能加强不跟原版走;自研/适配为主;只新增 `gif` + `roxmltree`;
  **禁止**引入 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/image;不新增 crate;不改配置 schema。
- **许可红线(standards/03)**:Winc GPL-3.0 只读思路,严禁复制/翻译/结构性照搬;plinth Apache-2.0
  复制适配须保留版权/许可/来源声明与 NOTICE;ArcMD 只参考规格与思路不复制代码;KaTeX 字体 OFL 1.1;
  原版自家代码可迁。根 `THIRD-PARTY-NOTICES.md` 是许可清单入口。
- **New blocks 性能**:immediate-mode 每帧重排——高亮 spans/公式布局/Mermaid 绘制必须内容哈希缓存;
  远程图片后台线程 + `ui.waker()`;`md_window::estimate` 随新块类型扩展;守 16.7ms 预算。
- **网络红线**:远程图片下载只在 `aimio-update`(ureq+代理);aimio-app 只消费位图;仅 http/https。
- **`==高亮==` 偏移**:aimio-md 扩展保留原文字节偏移与块切分/哈希键;转义按原文绝对位置判断。
- **代码块增强规格**:默认软折行,折行↔横滚按块会话内记忆;≥2 行行号不进复制;复制纯代码成功变勾。
- **排版规格**:`document_theme::TYPOGRAPHY` 单一真源(所有者目测定稿);块级样式不散落裸值;
  每个块对应独立环节模块,可单独替换/修改。
- **cpui 字体/spike**:随包字体 `FontSpec::Bytes(&'static [u8])` + `FontStack::proportional`,
  `FontSet::add` 返回 `FontKind::Custom`;`Options::fonts`;shot/perf/测试 `Setup::fonts(
  aimio_app::document_fonts())`;`Ui::copy_text` 可直接复制;canvas `Painter` 支持
  `fill_path/stroke_path/text/measure`(`Path` move/line/quad/cubic/close)。
- **布局过渡槽位模型**:槽位按 `(col,row)` 存活;同列排序/增删瞬时替换;ghost 旧卡按自身卡型高度
  底对齐;`LayoutSpec` 唯一真源(k=300/c=40/滞后带=24)。
- **收割器自愈(P-013)**:新后台收割循环对照 `grep TryRecvError`,Disconnected 清通道 + 清全部在途
  标志;`busy`/`catalog_loading` 曾漏。**路径派生(P-014)**:新派生字段在 `rewrite_path_prefix`
  登记;路径进哈希前归一;禁 `join("")`。
- **目录分区**:组根 `mod.rs`;组内 `pub(crate) mod`;跨组 `crate::<组>::<模块>`;单文件 ≤600 行。
- **图标**:官方 `IconName::More` 13~15px 不可见,组件层自绘三点;不删透明 1×1 占位位图;
  自绘图标用 absolute 层 + `canvas.pointer_events_none()`。
- **动效边界**:`ui/motion` 不读 `App`/`Card`;`reduced` 由场景传;`theme.motion=0` 只关时长类;
  弹簧/Presence/转场/布局过渡均须显式判断 reduce;转场快照=窄状态克隆+custom_area/paint(P-006);
  弹簧手感唯一真源=gallery-cards §5.1。
- **provider 随配置重建**(`refresh_translation_engine`);防抖输入切页/关窗落盘兜底。
- **链接打开禁回 shell**:仅 http/https/mailto,Windows 走 rundll32;**查找命中非重叠**;
  **缓存落盘 2s 节流**(停止/末批/切文档/关窗/导出/rename-move 迁移前立即写;坏缓存 `.json.bad`);
  **解析/扫描单在途**(只置 pending 不覆盖 rx;落地补跑;Disconnected 自愈);宫格行窗口化 + 缓存
  由 `gallery/layout.rs` 维护。
- **并行测试共享 static(P-010)**:转场快照进程级 `SNAPSHOT`,测试用 `TRANSITION_LOCK` 串行;
  **诊断日志共用坑(P-008)**;滚动条安全距离(layout-standards):全局最小 18、推荐 22–24;
  **cpui 对话框取消(P-012)**;cpui 是 path 依赖(P-011,外部更新会改变构建)。
- **后台纪律**:`std::thread` + `mpsc` + `ui.waker()`,禁 tokio。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
