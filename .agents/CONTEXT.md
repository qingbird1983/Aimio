# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Phase-10 所见即所得编辑器规划定稿 + 锁/阅读编辑两态决策**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-163 已验收；本轮只写规划文档，**未改代码**。
- **Phase-10 规划定稿**（roadmap §1.1 进行中）：所有者两轮 grilling 确认，待实施，先过 W0 spike 门。
- 新文档：
  - 调研 `docs/design/research/24-wysiwyg-editor-references.md`（Winc/plinth/ArcMD 只读调研，定稿）
  - 合同 `docs/design/plans/phase-10-wysiwyg-editor.md`（W0~W5 里程碑 + A1~A10 验收）
  - 设计稿 `docs/design/specs/phase-10/00-wysiwyg-editor.md`（模型/往返/锁两态/排版编辑层/W0 清单）
  - ADR `docs/design/adr/ADR-0013-rich-document-model-wysiwyg.md`（已登记 INDEX 与 CHANGELOG）
- roadmap 已加 Phase-10、决策日志、风险簿；§3.3 的旧 WYSIWYG 顺延项替换为「所见即所得增强」与
  「预览/WYSIWYG 统一渲染层」两条 backlog。

## Phase-10 已确认口径

- 路线：**ArcMD 式富文档模型**（非 reveal）：新零 UI crate `aimio-richtext`（块树 + inline runs + BlockId；
  导入复用 `aimio-md`/markdown-rs AST，不自建第二解析器；未编辑顶层块原字节保留，编辑过的顶层块规范化
  重序列化，源区间补丁写回 `App.editor`）；`App.editor` 留作文件投影（保存/dirty/翻译单元缓存/预览/查找
  继续读字符串）；`aimio-app` 新 `richtext/` 组做排版/编辑层（扩展 `preview/inline_text` 的几何与模型映射，
  不改 cpui）；不引新外部依赖。
- 锁/两态：主页面（原 Preview）默认**锁住**=只读阅读页（沿用现有预览/译文渲染，**可翻译**；任务勾选禁用）；
  顶栏布局分段（源码/分栏/预览）换成**一个锁按钮**（Lock/Unlock）；点锁解锁=所见即所得编辑页（译文关闭、
  翻译入口/快捷键/选区翻译禁用；`app.running` 翻译进行中禁止解锁并提示）。源码/分栏布局移入「更多」菜单，
  Phase-9 源码编辑器保留给源码/分栏使用；`DefaultLayout` 配置值不变。源码/分栏改后回到编辑页需重导入清历史。
- 首期范围：段落/标题/列表/任务/引用/callout/分隔线/代码块/GFM 表格单元格直接编辑；公式/Mermaid/HTML/
  frontmatter 编辑时切源码框并保留预览，行内公式光标进入切源；对齐既有查找替换/格式命令/撤销/save/dirty/
  外部修改检查；不做 reveal、块拖拽、多选块、属性面板、合并单元格、富粘贴。
- W0 门：语料「导入→不编辑→导出」字节一致 + 代表块编辑后重序列化语义往返 + cpui 可编辑块原型
  （命中/光标/选区/IME/滚动/200KB 帧耗）；不通过先报所有者再调整。

## 验证 / 门禁证据（本轮规划）

- `scripts/check-size`：passed（仅既有 briefs 66>30 提醒）。
- `govern.py verify`：既有基线失败（.zcode、旧占位符/断链）；本轮新文档仅曾多 1 条 `url` 误报已修正；
  未发现新增章节断链。规划文档行数：plan 122 / design 337 / ADR 62 / research 111。
- 未跑 cargo 门禁（未改代码）。

## 下一步（新会话从这里开工）

1. 实施 Phase-10：先做 **W0 spike**（可先建 `crates/aimio-richtext` 骨架与语料往返测试 + cpui 可编辑块原型），
   结论回写设计稿 §11；通过后 W1 模型/编解码 → W2 锁/两态/首屏编辑 → W3 结构/格式/查找 →
   W4 表格/复杂块 → W5 视觉/性能/验收。
2. W1 落地新 crate 时同步：`Cargo.toml` workspace、`docs/architecture/overview.md`、`docs/architecture/02-app-modules.md`
   （新 `richtext/` 组）、根 `AGENTS.md` 仓库地图、`standards/02`（无新外部依赖则附录不增行）。
3. 开工前按流程：读本卡 → roadmap §1.1 Phase-10 行 → phase-10 方案/设计稿/ADR-0013 → 既定门禁
   （fmt/clippy/test/selfcheck/check-size/check-secrets）；commit 在自测合格后主动执行。

## 已知边界 / 注意事项

- 锁住阅读页沿用现有 `preview` 渲染（译文/对照零回归）；解锁编辑页是新排版层，核心块做视觉对齐；
  两套渲染器统一留 backlog。
- 顶层块原字节保留：编辑过的顶层块内部排版会规范化；装不下的语法退化为 raw 块保留原文。
- 源码/分栏改 `App.editor` 后富会话必须重导入（清富撤销历史，与 Phase-9 `invalidate` 一致）。
- 既有搭售债务仍在 roadmap backlog：代码卫生、`thumbnail_image_area...` 偶发测试、Phase-8 剩余、
  Phase-1 §10 卸载核验；本轮未收。
- 本机 review 参考：Winc GPL-3.0 只读思路禁抄代码；plinth Apache-2.0 参考/复制留声明；ArcMD MIT 参考
  思路/规格不搬 Go 代码；quiet-md MIT 但本地口径「学风格不搬代码」——其零 GPUI 核心 `fdl_core`
  （扁平 RichText+runs+Marks、U+FFFC 行内对象、原字节保留、随机编辑 fuzz）已对照进设计稿 §4.1/§4.3/§9，
  GPUI 渲染层不可搬；路径见 `local/paths.md`。
- 门禁命令：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；
  `cargo test --workspace --locked`；`cargo xtask selfcheck --shots`；
  `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`。

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。
