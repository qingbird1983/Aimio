# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Q-164 修复审计 25 所有者验收通过并重建安装版**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~10、Q-154~Q-164 均已验收。
- Q-164（[审计 25](docs/design/research/25-ponytail-audit-2026-12-19.md)）2026-12-19 所有者验收通过；
  验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,075,598 字节，0.1.0 未升）。
- 看板剩余活跃项仅为 **Phase-8 侧栏分组与右栏强绑定**（布局视觉精修 / 50k 性能实测 / 阶段报告，待所有者安排；
  只读模式与权限门禁按裁决延后至知识库阶段）。
- Q-164 已落地修复（提交 `9494e52`）：
  - **门控/会话**：`is_editing_page()` 要求文档内容表面可见；非编辑页根渲染后清 `rich_editor.focused`
    （主页/设置/宫格快捷键不改隐藏文档/不开链接面板）；解锁编辑态（含临时在设置页）丢弃在途选区译文。
  - **富文档模型**：通用跨叶删除（任意叶路径/首末列表或代码的 Ctrl+A、合并与空容器剪枝；列表项段首退格
    并入前项）；边界硬换行对象归一化；纯文本 GFM 自动链接最小转义；表格单元格拒绝多行粘贴；源码框块尾
    EOL 导出归一（源字段保留）；嵌套块定位辅助（`locate_block`/`source_text_at`）。
  - **嵌套块**：`DisplayBlock.own_id` 存目标块自身 id（源码框输入/代码语言/表格操作）；表格布局、命中、
    导航、菜单统一按表格自身 id，同引用多表互不覆盖。
  - **剪贴板**：选区按模型序列化为可读 Markdown（`$tex$`/`![alt](url)`/脚注/原始 HTML/换行），叶块间空行；
    多段复制粘贴恢复独立段落。
  - **性能/图片**：span 二分局部扫描、可见行绘制裁剪、等宽 span 整段折行测量、代码高亮缓存复用；
    `prepare_images` 只加载视口 ± 一屏；`ImageCache` 同帧不逐出活动条目、帧首收割+trim、Pending 保留；
    长图片题注按列宽折行计入块高。
  - **其它**：移除工作区作废在途扫描并按当前工作区过滤；README 状态更新；Lean 清理（`with_editor` 复用、
    删未用参数/分支，`paint_slice` 移入 `paint_code`）；`perf` 新增 85KB 大代码块场景 `wysiwyg_code`。
- 文档已同步：CHANGELOG、roadmap（Q-164 移至已验收）、审计 25 更新记录、README、本卡。

## 自动化与构建证据（2026-12-19）

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`：通过。
- `cargo test --workspace --locked -- --test-threads=1`：全绿（`aimio-app` lib 395；`aimio-richtext` 46；
  新增 `richtext::tests_regression` 7 Harness + 跨叶/嵌套/自动链接/表格粘贴/尾随换行/缓存/扫描回归）。
- `cargo xtask selfcheck --perf --shots`：PASS（fmt/clippy/check/test/check-size/check-secrets + perf + 9 页 shot）。
  - 200KB：document p95 1.2ms、preview 1.3ms；`wysiwyg_200k` 稳态 1.84ms / 滚动 4.41ms / 输入 14.57ms PASS。
  - 大代码块 `wysiwyg_code`（85KB/1200 行）：稳态 0.40ms / 滚动 2.53ms / 输入 10.28ms PASS。
  - 1MB：`wysiwyg_1m` open 2426ms、稳态 16.68ms、滚动 15.49ms、输入 130ms（heavy PASS，沿用降级边界）。
  - 宫格 p95 0.9ms；shot 输出在 `tmp/shots/selfcheck/`（不入库）。
- 安装版：`cargo build --release -p aimio --locked` → `ISCC.exe installer/aimio-md.iss` 成功；
  产物 `dist/aimio-md-0.1.0-setup.exe`（7,075,598 字节，版本 0.1.0 未升）。
- 所有者实机验收：2026-12-19 确认“验收通过”。

## 已知边界与提醒

- 源码框块末换行：源字符串内部保留，导出/重开按块底 EOL 归一（尾部换行不落盘）。
- 沿用 Phase-10 边界：行内其他 HTML/行内公式胶囊；HTML 块为源码框+纯文本预览；宽表无横向滚动；图片无阴影；
  frontmatter 仅摘要行；A5/A6（列表续行/引用续段/块类型转换/查找替换）顺延；1MB 输入耗时仍记边界。
- 本地卫生提醒（非阻断）：`briefs/` 66 > 30；`tmp/` 文件数多于 20（含自检图）。

## 下一步（新会话从这里开工）

1. 新任务从 backlog / roadmap §3.3 领（Phase-8 剩余项、HTML 块样式预览、宽表横滚、frontmatter 展开、
   行内公式光标、查找替换、列表续行/引用续段、1MB 优化、统一预览与编辑排版层等）。
2. 改动编辑页性能/布局时重跑 `cargo xtask selfcheck --perf --shots`，核对 `wysiwyg_200k` /
   `wysiwyg_code` / `wysiwyg_1m` 数字。
3. 后续修复经所有者验收后按规则重建安装版（沿用 0.1.0 不自动升版）。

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
