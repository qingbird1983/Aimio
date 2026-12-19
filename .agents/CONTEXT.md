# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Q-164 修复审计 25 全部 15 项（AI 侧完成，待所有者验收）**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~10、Q-154~Q-163 已验收；
  **Q-164 进行中（2026-12-19 AI 侧全部 15 项修复完成，自动化门禁/性能/自检全过，待所有者验收）**。
- Phase-10 W0~W7 已由所有者 2026-12-19 验收通过；安装版候选
  `dist/aimio-md-0.1.0-setup.exe`（0.1.0 未升，Q-164 验收后再重建）。剩余活跃项为 Phase-8 侧栏分组与右栏强绑定。
- Q-164（[审计 25](docs/design/research/25-ponytail-audit-2026-12-19.md)）修复落点：
  - **门控/会话**：`is_editing_page()` 要求文档内容表面可见；非编辑页在 `App::ui` 根渲染后清
    `rich_editor.focused`（主页/设置/宫格快捷键不改隐藏文档/不开链接面板）；解锁编辑态（含临时打开设置）
    丢弃在途选区译文，不绕过富会话写 `App.editor`。
  - **富文档模型**（`aimio-richtext`）：通用跨叶删除（任意叶路径/首末列表或代码的 Ctrl+A、合并/剪枝空容器，
    列表项段首退格现并入前项）；边界硬换行对象归一化；纯文本 GFM 自动链接最小转义；表格单元格拒绝多行粘贴；
    源码框块尾 EOL 导出归一（源字段保留）；嵌套块按自身 id 定位（`locate_block`/`source_text_at`）。
  - **嵌套块 UI**：`DisplayBlock.own_id` 存目标块自身 id（源码框/代码语言/表格操作）；表格布局/命中/
    导航/菜单用表格自身 id，同引用多表互不覆盖。
  - **剪贴板**：选区按模型序列化行内对象为可读 Markdown，叶块间空行；多段复制粘贴恢复独立段落。
  - **性能/图片**：span 二分局部扫描、可见行绘制裁剪、等宽 span 整段测量、代码高亮复用缓存；
    `prepare_images` 只加载视口 ± 一屏；`ImageCache` 同帧不逐出活动条目、帧首收割+trim、Pending 保留；
    图片长题注按列宽折行计入块高。
  - **其它**：移除工作区作废在途扫描并按当前工作区过滤；README 状态更新；Lean 清理（`with_editor` 复用、
    删未用参数/分支，`paint_slice` 移入 `paint_code`）；`perf` 新增 85KB 大代码块场景 `wysiwyg_code`。
- `crates/aimio-app/src/richtext/` 新增测试模块 `tests_regression.rs`（7 个 Harness 回归）。
- 文档已同步：CHANGELOG（Fixed）、roadmap Q-164 行、审计 25 更新记录、README 当前状态、本卡。

## Q-164 自动化证据（2026-12-19）

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`：通过。
- `cargo test --workspace --locked -- --test-threads=1`：全绿（`aimio-app` lib 395；`aimio-richtext` 46：
  edit 15 / fuzz 4 / image_source 3 / roundtrip 10 / structure 7 / w4 7；新增缓存/扫描/模型回归）。
- `cargo xtask selfcheck --perf --shots`：PASS（fmt/clippy/check/test/check-size/check-secrets + perf + shot）。
  - 200KB：document p95 1.2ms、preview 1.3ms；`wysiwyg_200k` 稳态 p95 1.84ms / 滚动 4.41ms / 输入 14.57ms PASS。
  - 大代码块 `wysiwyg_code`（85KB/1200 行代码）：稳态 p95 0.40ms / 滚动 2.53ms / 输入 10.28ms PASS。
  - 1MB：`wysiwyg_1m` open 2426ms、稳态 p95 16.68ms、滚动 15.49ms、输入 130ms（heavy PASS，沿用降级边界）。
  - 宫格 p95 0.9ms；9 页 shot 生成至 `tmp/shots/selfcheck/`（tmp 不入库）。

## 验收缺口与已知边界

- Q-164 待所有者实机验收（建议实测：解锁编辑页→切主页/设置/宫格按格式快捷键；列表/引用跨选删除与
  Ctrl+A；引用内数学/图片源码框、代码语言、嵌套表格与同引用双表；含对象复制粘贴；长题注图片；
  多图滚动与选区翻译在途解锁）。
- 源码框块末换行：源字符串内部保留，但导出/重开按块底 EOL 归一（尾部换行不落盘）。
- 沿用 Phase-10 边界：行内其他 HTML/行内公式胶囊；HTML 块为源码框+纯文本预览；宽表无横向滚动；
  A5/A6（列表续行/引用续段/块类型转换/查找替换）顺延；1MB 输入耗时仍记边界。
- 沿用本地卫生提醒：`briefs/` 66 > 30、`tmp/` 多于 20（未清理）。

## 下一步（新会话从这里开工）

1. 所有者实机验收 Q-164；通过后更新 roadmap（Q-164 移入已验收/补安装版构建记录）、CHANGELOG 与
   CONTEXT，并按规则重建安装版（`cargo build --release -p aimio --locked` → ISCC → dist，0.1.0 未升）。
2. 新任务从 backlog / roadmap §3.3 领（Phase-8 剩余项、HTML 块样式预览、宽表横滚、frontmatter 展开、
   行内公式光标、查找替换、列表续行/引用续段、1MB 优化、统一预览与编辑排版层等）。
3. 后续若继续改编辑页性能/布局：先重跑 `cargo xtask selfcheck --perf --shots` 并核对
   `wysiwyg_200k` / `wysiwyg_code` / `wysiwyg_1m` 数字。

## 门禁命令

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`
- `cargo xtask selfcheck --perf --shots`
- `bash scripts/check-size` 与 `bash scripts/check-secrets`

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。
