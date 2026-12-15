# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**Phase-3 W2 公式实现完成，待所有者实机目测**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/Phase-2 已验收;Phase-2 W3 手感很好。
- **Phase-3 合同已定稿**(`docs/design/plans/phase-3-markdown-upgrade.md`):W0~W5 全做,
  只新增 `gif`+`roxmltree`(尚未移入 app `[dependencies]`),不引 katex-rs/quick-xml 等,
  不增 crate/不改配置 schema。
  - W0 地基:实现完成并验收;排版单一真源 `document_theme::TYPOGRAPHY`。
  - W1 代码块:实现完成并验收(2026-12-15)。
  - **W2 公式:实现完成,自动化测试 + shot + perf 通过,待所有者实机目测验收**;设计稿
    `docs/design/specs/phase-3/02-w2-math.md`(§9 已记证据;所有者目测项待勾)。
  - W3 Mermaid + 图片;W4 HTML + 脚注/引用 + `==高亮==`;W5 表格 + lightbox。
- **W2 落地内容**:
  - `preview/math/` 取代 `math.rs`:`mod.rs`(块级居中 canvas + `MathCache` 128 条 LRU,
    键=源码+display+字号+颜色,失败 `None` 也缓存 + `has_inline_math`)、`inline.rs`(含
    `InlineMath` 的段落/标题自绘混排:贪心折行/固定行高/基线对齐/链接命中/失败回退原文
    `$…$`;不含公式段落仍走 `rich_text` 零回归)、`paint.rs`(MathBox→Painter:文字用
    ascent 换算左上角、Fill→rounded、Strokes→Path stroke)、`tex/`(自研 TeX 子集解析,
    适配 plinth-markdown:AST/命令表/递归下降;`parse -> Result<Node, TexError>`,
    unknown/未配对/深嵌套>100/超长>16KB/空 → 整条回退;裁剪宏表/active_inline_math;
    `\mathbb/\mathcal/\mathfrak/\mathsf/\mathtt` 保留原字母改为 `Font` 变体)、
    `layout/`(盒子布局适配 plinth-typeset:mod/scripts/accent/support;`MathMetrics`
    封装 cpui `FontSystem`,`ink` 按字符类别估算;支持分式/根号/上下标/上下限/伸缩括号/
    矩阵 cases aligned/重音/可扩展箭头/boxed/color 等)。
  - `preview/fonts.rs`:20 个 KaTeX ttf → 8 个固定顺序 `FontKind::Custom(0..7)` 栈
    (main/italic/bold/bold_italic/double_struck/script/fraktur/typewriter);`document_fonts()
     -> FontSet` 签名不变;新增常量 `MATH_MAIN..MATH_TYPEWRITER`。`\text/\mathsf` 用系统 UI。
  - `CodeCtx` 新增 `math: &'a mut MathCache` 字段;`App` 新增 `math_cache`;
    panes/translate_view take/restore;`md_view` 段落/标题按 `has_inline_math` 分流,
    `render_block` 传 cache;`click_link` 改 `pub(crate)`;`TYPOGRAPHY.math = MathSpec
    { display_size: 18, inline_size: 16, pad_y: 12 }`;`md_window::estimate` Math 块按
    `display_size*1.6 + pad_y*2`。
  - 测试:解析单测 6(`tex/tests.rs`)+ 布局/缓存单测 6(`layout/tests.rs`)+ 行内混排单测 4
    (`inline.rs` tests)+ 字体栈单测 + 主题单测(MathSpec)+ `tests/math_block.rs` 3 例。
  - shot:`tmp/shots/w2-math-light.png` / `w2-math-dark.png` / `w2-math-fallback.png`
    (样本 `xtask sample.md` 公式段已扩:积分/求和根号伸缩括号/矩阵 cases/重音字体/
    行内混排与失败回退/块级失败回退)。公式字体按截图观察显示正常(baseline/metrics 可用)。
  - 性能:perf `long.md`(无公式)document open 18.2 / preview open 17.6 / steady
    p50 1.2 p95 1.8 max 1.9ms PASS(W1 基线 p50 1.2/p95 1.4/max 1.4)。
- 当前门禁:fmt / clippy(`--offline --workspace --all-targets --locked -- -D warnings`) /
  check / test workspace / check-size / check-secrets 全绿;`govern verify` 仍为既有历史失败
  (`.zcode` 偏差登记 + phase-1 旧占位符/断链)。本地 git(main),无远端无 tag。

## 上一轮完成了什么(3~5 条)

- W2 全套实现(TeX 解析/盒子布局/KaTeX 8 栈/块级+行内渲染/回退/缓存/MathSpec/窗口估计)。
- plinth 许可声明:math 适配文件头保留 Apache-2.0 来源;THIRD-PARTY-NOTICES 更新 W2 已适配。
- 样本/测试/shot:xtask 样本公式段扩展(测试 marker 加 `\mathbb{R}`/`\begin{pmatrix}`/
  `\unknowncommand{x}`),新增 `tests/math_block.rs` 3 例与各单测;三张 shot 已出。
- 文档同步:`02-w2-math.md`(§9 证据)、architecture/02-app-modules(preview/math 树+说明)、
  pages.md 预览等级备注、roadmap(Phase-3 行 W2 状态 + backlog 行内公式选区限制)、
  CHANGELOG W2 条目、CONTEXT、新 pitfalls P-015/P-016。
- W2 实现与文档同步随本轮本地提交入库(main 分支,提交信息 `feat(preview): phase-3 w2 math`)。

## 下一步(下会话从这里开工)

1. **等所有者实机目测 W2**(公式显示/行内混排/亮暗配色/失败回退);若有配色/字号/间距/
   行内贴近等调整:公式尺寸进 `TYPOGRAPHY.math`,绘制细节在 `preview/fonts.rs` 栈与
   `preview/math/{layout,paint}.rs`;通过后把 `02-w2-math.md` 状态/§9、pages.md、roadmap、
   CHANGELOG、CONTEXT 的「待验收」改为验收通过并提交。
2. **W3 开工(先写 `specs/phase-3/03-w3-mermaid-svg-images.md`)**:Mermaid 自研高频子集
   (首推 flowchart + sequence,参考/适配 plinth diagram,Apache-2.0)+ 本地 SVG 基础元素子集
   (`roxmltree`)+ GIF 首帧(`gif`)+ 远程图片经 `aimio-update`(ureq+代理+磁盘缓存);
   把 `gif`/`roxmltree` 从 app `[dev-dependencies]` 移入 `[dependencies]`(已锁 Cargo.lock)。
3. Phase-1 §10 blocked / Q-098 仍待外部条件。

## 未决问题

- **W2 待所有者目测**(唯一未完成验收项):视觉上已知:行内高公式(分式/矩阵)自然尺寸
  溢出、行高保持 26,连续多行可能显贴近;含公式段落不支持文本选中复制(已记 backlog)。
- 自研子集边界:Mermaid(flowchart/sequence/可选 pie)与 SVG 基础元素集合在 W3 设计稿定稿;
  子集外一律回退源码/占位并记 backlog。
- 依赖版本线:`gif 0.14.2`/`roxmltree 0.20.0` 已锁 `Cargo.lock`(W0 起 dev-deps);不得新增
  未登记 crate;plinth 代码保留 Apache-2.0 声明;KaTeX 字体保留 `OFL.txt`。
- Phase-1 卸载式清理 blocked;Q-098 外部条件(更新源仍指原项目 `aimio-update/src/github.rs:15`,
  接线前必须改否则会替换用户为原版 Aimio)。
- i18n 宏级 CI 消费检查 backlog;cpui `ui.image` 真实转场帧不渲染(已用 `custom_area` 绕过);
  Switch 场景树行 press 不可达;翻译链路分屏滚动同步/译文滚动目录高亮待做;目录面板 docked
  需 ≥1660 宽;models.dev 首次为空;设置页返回入口宽度固定 256 待定;是否新增 crate 批准前
  不做;briefs 超软上限与 tmp/ 文件数待清理(/tmp 现 73 文件,收尾可清临时样本)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-3 路线(ADR-0004)**:功能加强不跟原版走;自研/适配为主;只新增 `gif` + `roxmltree`;
  **禁止**引入 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/image;不新增 crate;不改配置 schema。
- **许可红线(standards/03)**:Winc GPL-3.0 只读思路,严禁复制/翻译/结构照搬;plinth Apache-2.0
  复制适配须保留版权/许可/来源声明与 NOTICE;ArcMD 只参考规格与思路不复制代码;KaTeX 字体 OFL 1.1;
  原版自家代码可迁。根 `THIRD-PARTY-NOTICES.md` 是许可清单入口。
- **公式实现要点(W2)**:解析/布局文件头保留 plinth 声明;`MathCache` 经 `CodeCtx.math` 传
  (适用 take/restore 借用纪律);块级失败回退 `code::render_fallback`,行内失败回退原文
  `$…$` 文本;`Painter::text` 的 at 是左上角(用 ascent 换算基线),canvas 不裁剪自身矩形
  (P-015);FontSet 最多 8 栈且 Bytes 字体不按斜体/粗体自动挑面(P-016);`\mathsf/\text`
  用系统 UI,其余字体映射 KaTeX 栈。
- **cpui clip 容器坑**:主轴方向自动高度 + `.overflow_hidden()` 的容器内容尺寸按 0 算,卡片
  高度塌缩;需要圆角但高度自适应时不要加 `overflow_hidden`。
- **cpui 命中/按钮**:容器 `children_with_response().1.rect()` 是上一帧矩形;悬停用上一帧矩形 +
  `ui.pointer()` + `Rect::contains`;icon-only 按钮必须 `.tooltip(...)`(debug 断言)。
- **New blocks 性能**:immediate-mode 每帧重排——高亮 spans/公式布局必须内容哈希缓存;远程图片
  后台线程 + `ui.waker()`;`md_window::estimate` 随新块类型扩展;守 16.7ms 预算。
- **网络红线**:远程图片下载只在 `aimio-update`(ureq+代理);aimio-app 只消费位图;仅 http/https。
- **`==高亮==` 偏移**:aimio-md 扩展保留原文字节偏移与块切分/哈希键;转义按原文绝对位置判断。
- **代码块增强规格**:默认软折行,折行↔横滚按块会话内记忆(App::code_session,键 start+内容哈希);
  ≥2 行行号不进复制;复制纯代码成功变勾 1.2s;语言标签;高亮 token 表在 `document_theme`。
- **排版规格**:`document_theme::TYPOGRAPHY` 单一真源(含 `MathSpec`);块级样式不散落裸值;
  每个块对应独立环节模块,可单独替换/修改;`md_view` ≤600 行。
- **cpui 字体/spike**:随包字体 `FontSpec::Bytes(&'static [u8])` + `FontStack::proportional`,
  `FontSet::add` 返回 `FontKind::Custom`;`Options::fonts`;shot/perf/测试 `Setup::fonts(
  aimio_app::document_fonts())`;`Ui::copy_text` 可复制;canvas `Painter` 支持
  `fill_path/stroke_path/text/measure`(`Path` move/line/quad/cubic/close)。
- **布局过渡槽位模型** / **收割器自愈(P-013)** / **路径派生(P-014)** / **目录分区** /
  **图标** / **动效边界** / **provider 随配置重建** / **链接打开禁回 shell** /
  **缓存落盘 2s 节流** / **解析扫描单在途** / **并行测试共享 static(P-010)** /
  **cpui 对话框取消(P-012)** / **后台纪律**:沿用前轮记录(见各 P 文件与 rules)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`;`bash` 默认是 WSL 桩)。
