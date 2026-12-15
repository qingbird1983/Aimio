# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**Phase-3 W3 实现完成，待所有者实机目测**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/Phase-2 已验收;Phase-2 W3 手感很好。
- **Phase-3 合同已定稿**(`docs/design/plans/phase-3-markdown-upgrade.md`):W0~W5 全做,
  只新增 `gif`+`roxmltree`(W3 已从 app `[dev-dependencies]` 移入 `[dependencies]`),
  不引 katex-rs/quick-xml/pele-rs/resvg/image 等,不增 crate/不改配置 schema。
  - W0/W1/W2:实现完成并验收(W2 2026-12-15 所有者实机目测通过)。
  - **W3 Mermaid + 图片:实现完成,自动化测试 + shot + perf 通过,待所有者实机目测验收**;
    设计稿 `docs/design/specs/phase-3/03-w3-mermaid-svg-images.md`(§5 已记证据)。
  - W4 HTML 白名单 + 脚注/引用 + `==高亮==`;W5 表格 + lightbox。
- **W3 落地内容(工作区待提交)**:
  - 依赖:`gif = "0.14"` / `roxmltree = "0.20"` 移入 `aimio-app [dependencies]`
    (Cargo.lock 未变),standards/02 附录 A 备注更新;THIRD-PARTY-NOTICES 更新 plinth 适配。
  - Mermaid(`preview/mermaid/` 取代 mermaid.rs):
    - `parse/{mod,flow,sequence}.rs`:适配 plinth-markdown mermaid 解析器(Apache-2.0 声明),
      裁剪到 `graph/flowchart`(形状/连线/标签/&/subgraph/四方向)、`sequenceDiagram`
      (participant/actor/autonumber/title/消息/note/loop-alt 等框/activate)、`pie`(showData);
      错误 `MermaidError::{Empty,TooLong(64KB),UnsupportedDiagram(kind),ParseFailed(reason),
      TooManyEdges(>500)}`。
    - `layout.rs`(DrawItem: Fill/Outline/Polygon/Lines/Text、文本折行、缩放、shift_to_margin)、
      `flow.rs`(DFS 去回边+最长路径分层、四方向镜像、subgraph 框、全部形状、连线裁剪/箭头/虚线/
      自环/标签)、`sequence.rs`(参与者框/生命线/激活条/消息/自关联消息/注释/框/分隔线)、
      `pie.rs`(扇区多边形/标题/图例/空数据)、`paint.rs`(Layout→Painter 含 scale)。
    - `mod.rs`:`MermaidCache`(key=源码+is_dark+available宽度+页面底色,LRI 64,失败也缓存),
      `render_block`:居中 canvas(aria_label `mermaid: {source}`),失败 ⚠ 原因 + 源码卡片。
  - 图片(`preview/md_image/` 目录取代 md_image.rs):
    - `mod.rs`:ImageContent{Bitmap,Svg(Rc<SvgDoc>)}、ImageCache(32 条/64MB,含错误缓存)、
      render_image(data/本地/远程)、draw_content(SVG canvas 等比缩到 image_max_width)、
      render_placeholder(图标+alt(url)+原因)、ImageError{SvgUnsupported,Decode}。
    - `decode.rs`:base64、percent_decode、魔数分派(png/jpeg/gif/webp/svg)、GIF 首帧(gif
      DecodeOptions RGBA → Bitmap::from_rgba;≤64MB)、data URL(base64 或 svg URL 编码)、load_file。
    - `svg/{mod,parse,geom}.rs`:roxmltree SVG 子集(svg/g/a/rect/circle/ellipse/line/polyline/
      polygon/path(M L H V C S Q T Z,不支持 A)/text 含 tspan);style/属性/内联 style/继承;
      translate/scale/rotate/matrix 2D 仿射;忽略 title/desc/metadata/style/script/defs/渐变定义;
      `<image>/<use>/<foreignObject>`、url() 渐变、圆弧、坏 XML、元素>5000/点>200k/bytes>4MB
      回退占位。
    - `remote.rs`:RemoteImages 会话(App 字段):configure(proxy, cache_dir) 首次 prune;
      render 查磁盘缓存→解码或起后台线程调 `aimio_update::fetch_remote_image` + mpsc + waker;
      每帧 try_recv 更新 Ready/Failed(失败去重不重试,Disconnected 转 Failed);占位 loading/
      failed;仅可见块触发;decode 在 UI 线程。
  - `aimio-update/src/remote_image.rs`:REMOTE_IMAGE_MAX_BYTES=20MB、MAX_AGE=30 天、
    MAX_CACHE_BYTES=200MB、`is_supported_url`(仅 http/https)、`cache_path`(sha256(url).img)、
    `read_cached_remote_image`(刷新 mtime)、`fetch_remote_image`(缓存命中/剪枝/流式原子写
    临时文件+rename,失败清残片)、`prune_remote_image_cache`(残片/过期/200MB LRU);
    `github::image_agent` 加 `.http_status_as_error(false)`(P-017);lib.rs 重导出。
  - 主题/i18n:`DocumentColors` 增 `is_dark` 与 `diagram: DiagramColors`(亮/暗两套 palette 6;
    规格与配色定义在 `preview/diagram_theme.rs`,经 `document_theme` 重导出,守 600 行);
    `TYPOGRAPHY.diagram: DiagramSpec`(字号/边距/间距/时序行高/饼图半径等);i18n 加
    MermaidUnsupportedDiagram/MermaidParseFailed/MermaidTooManyEdges/ImageLoading/
    ImageLoadFailed/SvgUnsupported(zh/en)。
  - 接线:App 增 `mermaid_cache`/`remote_images`;CodeCtx 增 `mermaid`/`remote` 字段(构造 5 参);
    panes/translate_view take/restore + `remote.configure(effective_proxy(app), cache_dir())`;
    md_view 传 code.locale/mermaid/remote;md_window 对 mermaid Code 估高 240。
  - 测试:lib 127 passed(app 新增 Mermaid 5 + SVG 5 + decode 4);aimio-update 26 passed
    (remote_image 5);`tests/diagrams_images.rs` 3 例;全 workspace 测试绿。
  - shot:`tmp/shots/w3-mermaid-light.png` / `w3-mermaid-dark.png` / `w3-images.png`
    (样本 `xtask sample.md` 图表段扩 flowchart/sequence/pie/classDiagram 回退 + SVG 增圆/三角形/
    线;GIF 换 24x16 三色 data URL;另临时样本 tmp/samples/w3-visual.md + w3-images.md + pic.svg)。
  - perf `long.md`(无图表):preview open 17.8ms,steady p50 1.2 / p95 1.3 / max 1.5ms PASS;
    document open 18.0 / steady p50 1.6 p95 3.1 max 4.0ms PASS。
- 当前门禁:fmt / clippy(`--offline --workspace --all-targets --locked -- -D warnings`) /
  check / test workspace 全绿(收尾再跑 check-size/check-secrets 并提交);`govern verify` 仍为
  既有历史失败(`.zcode` 偏差登记 + phase-1 旧占位符/断链)。本地 git(main),无远端无 tag。

## 上一轮完成了什么(3~5 条)

- W3 全套实现(Mermaid 三图/解析/布局/缓存/回退；SVG 子集；GIF 首帧；远程图片模块与会话；
  依赖迁移；主题/i18n/窗口估算)。
- 文档同步:设计稿 `03-w3-mermaid-svg-images.md`、architecture/02-app-modules、THIRD-PARTY-
  NOTICES、standards/02 附录 A 备注、roadmap、pages.md、CHANGELOG、aimio-update README、P-017。
- 样本/测试/shot:xtask 样本扩展与 markers;四类单测 + 3 例布局集成测试;三张 shot;perf 通过。
- 待提交(本轮收尾按门禁结果提交;通过后等待所有者实机目测)。

## 下一步(下会话从这里开工)

1. **等所有者实机目测 W3**:Mermaid 三图/失败回退、本地 SVG/GIF、**远程图片真实网络与代理
   链路**(需要真实远程图片 URL 与代理设置验证下载/缓存/唤醒/失败去重;样本 `sample.md` 含
   `https://example.com/remote.png`);如有配色/间距/布局调整:图表颜色/尺寸在
   `document_theme`(`DiagramColors`/`DiagramSpec`),Mermaid 布局在 `mermaid/{flow,sequence,pie}.rs`,
   SVG 在 `md_image/svg/`。通过后把设计稿/roadmap/pages/CHANGELOG/CONTEXT 改验收通过并提交。
2. **W4 开工(先写 `specs/phase-3/04-w4-html-footnotes-highlight.md`)**:HTML 白名单手写扫描器
   (div/p/span/details/summary 透传 align 且展开显示、h1-h6、img/picture 暗色源、a、br、hr、kbd
   等;注释丢弃、未知标签保文字、不执行 CSS/脚本);脚注上标编号 + 文末定义 + `↩` 回链 + 点击
   滚动定位;`LinkReference`/`ImageReference` 解析 Definition 渲染、`Definition` 块不显示;
   `==高亮==` 行内亮/暗底色 token(保留原文偏移;翻译切分/缓存键零回归);单测+shot+目测。
3. W5 表格富文本/宽表横滚 + 图片 lightbox(1x~3x,拖动平移)。
4. Phase-1 §10 blocked / Q-098 仍待外部条件。

## 未决问题

- **W3 待所有者目测**:远程图片真实下载/代理链路 not run(模块级本地 mock 覆盖);SVG 子集外
  元素回退占位;Mermaid 子集外图类型(如 stateDiagram/classDiagram)回退错误+源码。
- Mermaid 布局是简化版(非 plinth 完整曲线/子图嵌套布局);已知:sequence 框/注释布局较朴素,
  flow 连线直线裁剪非平滑曲线;所有者目测后可按需调。
- `sample.md` 远程图片 URL `https://example.com/remote.png` 实际返回 HTML 非图片 → 实机将显示
  解码失败占位;真实图片链路验证请用真实图 URL。
- Phase-1 卸载式清理 blocked;Q-098 外部条件(更新源仍指原项目 `aimio-update/src/github.rs:15`,
  接线前必须改)。
- i18n 宏级 CI 消费检查 backlog;cpui `ui.image` 真实转场帧不渲染;Switch 场景树行 press 不可达;
  分屏滚动同步/译文滚动目录高亮待做;目录面板 docked 需 ≥1660 宽;models.dev 首次为空;设置页
  返回入口宽度固定 256 待定;briefs 超软上限与 tmp/ 文件数待清理(tmp 现约 80,收尾可清临时样本)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-3 路线(ADR-0004)**:功能加强不跟原版走;自研/适配为主;只新增 `gif` + `roxmltree`;
  **禁止**引入 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/image;不新增 crate;不改配置 schema。
- **许可红线(standards/03)**:Winc GPL-3.0 只读思路;plinth Apache-2.0 复制适配保留声明;
  ArcMD 只参考规格;KaTeX 字体 OFL 1.1;根 `THIRD-PARTY-NOTICES.md` 是许可清单入口。
- **W3 实现要点**:Mermaid 解析文件头保留 plinth 声明;MermaidCache key 含底色(页面 bg 变化
  另缓存);DrawItem 坐标缩放由 `paint.rs` 按 `DiagramLayout.scale` 统一处理;SVG 全部形状先采样
  成 world 坐标折线再输出(SvgItem Fill/Stroke/Text),变换沿 g 继承;`aimio-update` 网络模块
  用 `image_agent`(http_status_as_error(false),P-017);`RemoteImages` 失败不重试、Disconnected
  也转 Failed;`CodeCtx` 现有 5 个字段(构造参数已扩),新缓存用 take/restore。
- **cpui 画布(P-015)**:`Painter::text` at 是左上角(用 ascent 换算基线),canvas 不裁剪自身矩形;
  `Path::rounded_rect` 可做圆角描边;`FontSet::MAX_STACKS=8`(P-016)。
- **cpui clip 容器坑**:主轴自动高度 + `.overflow_hidden()` 高度塌缩。
- **cpui 命中/按钮**:上一帧矩形 + `ui.pointer()`;icon-only 按钮必须 tooltip。
- **New blocks 性能**:immediate-mode 每帧重排——高亮 spans/公式/Mermaid 必须缓存;远程图片后台
  线程 + `ui.waker()`;`md_window::estimate` 随新块类型扩展;守 16.7ms 预算。
- **网络红线**:远程图片下载只在 `aimio-update`(ureq+代理);aimio-app 只消费字节/位图;仅 http/https。
- **`==高亮==` 偏移**:aimio-md 保留原文字节偏移与块切分/哈希键;转义按原文绝对位置判断(W4)。
- **代码块/排版/字体/布局过渡/收割器自愈(P-013)/路径派生(P-014)/目录分区/图标/动效边界/
  provider 随配置重建/链接打开禁 shell/缓存 2s 节流/解析扫描单在途/并行测试 static(P-010)/
  cpui 对话框取消(P-012)/后台纪律**:沿用前轮记录(见各 P 文件与 rules)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`;`bash` 默认是 WSL 桩)。
