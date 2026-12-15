# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**Phase-3 W1 代码块自研词法高亮 + 标题栏/行号/复制/折行横滚**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1 所有者实机验收通过(§10 卸载式清理 blocked);
  Phase-2 全部收尾(W3 手感很好),阶段报告 `docs/design/specs/phase-2/report.md` 定稿。
- 项目定位与原版 UI 设计已复刻完成;本轮功能加强不跟原版走(自研/适配,ADR-0004 取代 ADR-0003)。
- **Phase-3 合同已定稿**(`docs/design/plans/phase-3-markdown-upgrade.md`):
  W0~W5 全做、不预设顺延/缩减;仅新增 `gif`+`roxmltree`(已登记 standards/02 附录 A);
  不引 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/image;不增 crate/不改配置 schema。
  - W0 地基:**实现完成,所有者 2026-12-15 shot 目测验收通过**;设计稿
    `docs/design/specs/phase-3/00-w0-foundation.md` 与 `document_theme::TYPOGRAPHY` 为排版单一真源。
  - W1 代码块:**实现完成,待所有者 shot 目测高亮 token 配色与标题栏**;设计稿
    `docs/design/specs/phase-3/01-w1-code-block.md`(配色表 §4;色值调整只改 `SyntaxColors` 表)。
  - W2 公式:自研 TeX 子集(参考 plinth math)+ cpui canvas + KaTeX 字体(OFL 1.1);子集外回退。
  - W3 Mermaid 高频子集(参考 plinth diagram)+ SVG 基础子集(`roxmltree`)+ GIF 首帧(`gif`)+
    远程图片经 aimio-update(ureq+代理+磁盘缓存)。
  - W4 HTML 白名单 + 脚注上标/回链 + 引用定义解析 + `==高亮==`;W5 表格富文本/宽表横滚 + lightbox。
  - 不做:编辑器高亮/行号(backlog);任务回写/表格复制/GIF 动画/文内锚点/相对链接/完整 SVG/
    更多图类型/LaTeX 子集外真排版;嵌套有序列表字母编号(已知差异)。
- **W1 落地内容**:
  - `preview/highlight/`(Apache-2.0 文件头保留):语言表 16 种(原版 8 + go/c/cpp/java/
    shell/toml/yaml/html/css;mermaid 由 `mermaid` 环节分发不进高亮);裁剪掉 plinth-core/ropey,
    行首状态机逐行扫描,字符偏移→行内字节偏移;`HighlightCache` 内容哈希 64 条 LRU。
  - `document_theme::SyntaxColors`:亮/暗 21 项 token 色 + `of(TokenKind)`,挂在
    `DocumentColors::syntax`;`CodeSpec` 增 header_size/body_pad_top/gutter_size/gutter_gap。
  - `code.rs`:标题栏 36(语言标签 + 折行↔横滚 + 悬停复制);≥2 行行号右对齐不进复制;默认软折行,
    横滚放 `ui.scroll().flex_row()`;复制 `Ui::copy_text(value)` 纯代码,成功 Check 1.2s;
    `CodeCtx` 透传会话+locale;`App::code_session` 按 `(start, content_hash)` 记忆(上限 256 块)。
  - i18n:`CodeCopy/CodeCopied/CodeScroll/CodeWrap`;`math/mermaid/html` 改调 `code::render_fallback`。
  - 测试:highlight 单测 7 例 + theme 单测 + `tests/code_block.rs` 4 例;`md_view` 621→561 行。
  - 性能:perf `long.md` preview open 17.7ms / steady p50 1.2 / p95 1.4 / max 1.4ms PASS。
- 当前门禁:fmt / clippy(`--offline --workspace --all-targets --locked -- -D warnings`) /
  check / test workspace / check-size / check-secrets 全绿;`govern verify` 仍为既有 15 项历史失败
  (.zcode 偏差登记 + phase-1 旧占位符/断链)。本地 git(main),无远端无 tag。

## 上一轮完成了什么(3~5 条)

- Phase-3 W1:plinth-syntax 裁剪适配(17 个源文件拆 `lang/`+`lexer/`,每个 ≤600 行)、字节偏移 +
  内容哈希缓存、SyntaxColors 亮暗表、代码块标题栏/行号/复制/横滚、App 级会话状态。
- 样本 `xtask sample.md` 增 `text` 未知语言块;shot `tmp/shots/w1-code-{light,dark,hover-light,scroll-light}.png`。
- 文档同步:`01-w1-code-block.md`、`00-w0-foundation.md`(验收)、architecture/02、roadmap、
  CHANGELOG、pages.md、THIRD-PARTY-NOTICES、CONTEXT。

## 下一步(下会话从这里开工)

1. **请所有者目测 W1 shot**(`tmp/shots/w1-code-light.png` / `w1-code-dark.png` /
   `w1-code-hover-light.png` / `w1-code-scroll-light.png`;重生成:`cargo run --offline -q -p xtask
   -- samples` + `cargo run --offline -q -p aimio-app --example shot -- --page preview --path
   tmp/samples/w1.md --size 1400x1100 [--theme dark] [--hover 800,250] --out ...`);高亮 token 配色
   定稿只改 `document_theme::SyntaxColors` 的 `LIGHT_SYNTAX`/`DARK_SYNTAX` 并同步设计稿 §4。
2. **W2 开工(先写 `specs/phase-3/02-w2-math.md` 设计稿再写代码)**:读合同 W2 + `00-w0-foundation.md`
   §5;补齐 `preview/fonts.rs` 20 个 KaTeX 字体栈;自研 TeX 子集解析 + 盒子布局(参考/适配
   plinth math,保留 Apache-2.0 声明),输出 cpui canvas(文本/Path);块级/行内渲染、失败回退源码/
   原文、布局缓存(源码+样式)、扩展 `md_window::estimate`;`math.rs` 当前回退为纯源码卡片。
3. W3 实装时把 `gif`/`roxmltree` 从 app `[dev-dependencies]` 移入 `[dependencies]`(两者已锁
   `Cargo.lock`,不新增其他 crate)。Phase-1 §10 blocked / Q-098 仍待外部条件。

## 未决问题

- **W1 高亮 token 配色待所有者目测**:设计稿 §4 表已实现并生成了亮/暗 shot;调整只改
  `document_theme::SyntaxColors` 两套常量并同步设计稿。
- **自研子集边界**:TeX 子集(W2)、Mermaid 子集(flowchart/sequence/可选 pie)与 SVG 基础元素
  集合(W3)在设计稿定稿,子集外一律回退源码/占位并记 backlog。
- **依赖版本线**:`gif 0.14.2`/`roxmltree 0.20.0` 已锁 `Cargo.lock`(W0 起 dev-deps);不得新增
  未登记 crate;plinth 代码保留 Apache-2.0 声明;KaTeX 字体保留 `OFL.txt`。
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
- **cpui clip 容器坑**:主轴方向自动高度 + `.overflow_hidden()` 的容器(如 column)内容尺寸按 0
  算,卡片高度塌缩;需要圆角但高度自适应时不要加 `overflow_hidden`(子项无背景时视觉等价)。
- **cpui 命中/按钮**:容器 `children_with_response().1.rect()` 是上一帧矩形;悬停用上一帧矩形 +
  `ui.pointer()` + `Rect::contains`,不取容器 `Response::hovered()`(指针落在子按钮会丢外层热区);
  icon-only 按钮必须 `.tooltip(...)`(debug 断言),把文案同时传给 `ui.button(label)` 作无障碍名。
- **New blocks 性能**:immediate-mode 每帧重排——高亮 spans/公式布局/Mermaid 绘制必须内容哈希缓存;
  远程图片后台线程 + `ui.waker()`;`md_window::estimate` 随新块类型扩展;守 16.7ms 预算。
- **网络红线**:远程图片下载只在 `aimio-update`(ureq+代理);aimio-app 只消费位图;仅 http/https。
- **`==高亮==` 偏移**:aimio-md 扩展保留原文字节偏移与块切分/哈希键;转义按原文绝对位置判断。
- **代码块增强规格**:默认软折行,折行↔横滚按块会话内记忆(App::code_session,键 start+内容哈希);
  ≥2 行行号不进复制;复制纯代码成功变勾 1.2s;语言标签;高亮 token 表在 `document_theme`。
  `md_view` 递归用 `CodeCtx` 传会话/locale;新增参数前注意 md_view ≤600 行。
- **排版规格**:`document_theme::TYPOGRAPHY` 单一真源(所有者已验收 W0 数值);块级样式不散落裸值;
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
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`;`bash` 默认是 WSL 桩)。
