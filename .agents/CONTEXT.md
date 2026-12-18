# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**全仓健康审计 20 + Q-159 修复全部 10 项**——已所有者实机验收通过，已重建安装版）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9 已验收；Q-154~Q-159 已验收。
- **Q-159 修复审计 20（2026-12-18 已所有者实机验收通过；验收后按规则重建安装版）**：
  - 需求/审计：[research/20](docs/design/research/20-ponytail-audit-2026-12-18.md)；roadmap 看板已建 Q-159 行。
  - Must：① `aimio-md` 深度上限处用显式工作栈迭代丢弃剩余 mdast 子树（20k 层 blockquote 在 2MiB
    线程栈不再栈溢出；测试加深到 20k）；② 编辑器编辑清空 layout 时保留 `follow`，下一帧重建排版后再
    把光标滚入视口（底行输入/长行折行不再盲打，`tests/source_editor.rs` 覆盖）；③ `App::ui` 帧首清
    `source_editor.focused`，写命令（加粗/代码/链接/选区翻译/查找替换）统一要求本帧可见焦点且
    `!running && !readonly`，选区翻译在只读期丢弃（隐藏编辑器 Ctrl+B 不改文本的 Harness 测试 + 单测）。
  - Should：④ `RemoteImages` 的 `ReadyEntry`/`oversized` 记 `px`，显示变宽时按磁盘缓存重解码升级
    （并修同 URL 字节账/oversized 槽清理）；⑤ 宫格 mtime 校验移到后台线程（`stat_rx` + 1s 节流，
    UI 只收割过期标记，网络盘不再在 UI 线程每秒 stat）；⑥ 单实例管道空连接/空消息 `continue` 不再
    退出监听（空连接后再发路径仍到达的测试）；⑦ 删掉 `built_at` 每帧续命导致永不触发的宫格定时/
    退避/后台重建与 App 两字段（卡片按 `(目录, scan_epoch, locale)` 同步重建；空目录提前保存缓存）；
    ⑧ 失焦不画光标/IME 预编辑（`paint_caret` 查 `state.focused`）；⑨ 修 probe 测试断言
    `catalog_rx.is_none()` 并补上述回归测试；⑩ 清 `word_right` 死代码与注释。
  - Lean：净删宫格死机制约 60 行；0 依赖变化；版本 0.1.0 未升。
  - 文档：roadmap Q-159、CHANGELOG（Fixed）、research/20 更新记录、pitfall P-041；本卡重写。
  - 验收：所有者实机验收通过（2026-12-18）；验收后按规则重建安装版 `dist/aimio-md-0.1.0-setup.exe`
    （6,685,047 字节；0.1.0 未升；`cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss`）。
  - 验证（passed）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
    `cargo test --workspace --locked`（含新回归测试）、`scripts/check-size`（仅 briefs/tmp 本地提醒）、
    `scripts/check-secrets`、release 构建与安装器编译成功。
  - 验证（not run）：`cargo xtask selfcheck --shots --perf` 未跑；安装版未实机安装复验。

## 上一轮完成了什么

- 全仓健康审计（research/20）：发现 3 Must / 6 Should / 1 Nice + 低危备忘，并落盘登记（提交 `e28decb`）。
- Q-159 修复全部 10 项并补测试（见上）；`aimio-md` 20k 层解析探针由崩溃转绿；门禁全绿；所有者实机
  验收通过后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（6,685,047 字节）。
- 既有 Q-158（模型目录懒加载 + 宫格缩略图按目录按需加载）与 Phase-9（自研源码编辑器）保持已验收状态。

## 下一步（新会话从这里开工）

1. **无待验收任务**；等所有者指派下一轮方向。
2. 既有悬挂项（延续）：Phase-8 布局视觉精修/50k 性能实测/阶段报告；图片覆盖精修另行开版；权限门禁/
   只读模式延后至知识库阶段；多格式查看与显示格式弹窗分类列表；Q-098 CI/更新通道。
3. 审计 20 低危备忘（不阻塞）：远程下载完成后的解码回填与 data URL 同步解码仍在 UI 线程；lightbox
   非本地/远程/GIF 不补高清；本地图片按 `max_px` 分键在拖宽窗口时每档重起后台解码（可后续量化档位）。

## 未决问题 / 已知边界

- 审计 20 低危备忘（不阻塞验收）：远程下载完成后的解码回填与 data URL 同步解码仍在 UI 线程
  （roadmap backlog 已登记）；lightbox 非本地/远程/GIF 不补高清（已登记）；本地 PNG/JPEG 先全尺寸
  解码再缩小，峰值取决于 cpui 格式上限（PNG 64MB / JPEG·WebP 256MB，2 路并发约 512MB）；本地图片
  按 `max_px` 分键在拖宽窗口/侧栏时每档宽度重起后台解码（可后续量化档位/复用更大缓存）。
- 既有：Q-156 formats 为空空树提示；外部单文档不进资料库；安装器需 UAC；cpui `ui.image` 转场首帧、
  目录停靠需窗宽 ≥1660、滚轮手感；审计 18 保留项（`==` O(N²)、API key 明文）。
- 既有测试偶发：`layout::translation_refills_translated_text` 偶发 5s 超时、`gallery::thumb::state::
  thumbnail_image_area_still_clicks_open_the_document` 偶发失败（roadmap backlog 已登记）。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **P-041**：递归防护要覆盖构造/转换/使用/**Drop** 四个阶段；深度上限处剩余 mdast 用显式栈丢弃
  （`node.rs::drop_mdast_iteratively`）。栈溢出不是 panic，`catch_unwind` 拦不住；测试要覆盖真实
  崩溃规模（2 万层 + 2MiB 线程栈）。
- 宫格：卡片缓存键 = `(目录, scan_epoch, locale)`，不要每帧刷新构建时刻/加回定时后台重建；
  `ThumbStore` mtime 校验在后台线程（`prefetch::stat_rx`），`apply_stale_marks` 只删仍匹配旧
  modified 的条目；空卡片分支 `store_cards` 要在提前 return 前调用。
- 编辑器：`App::ui` 帧首清 `source_editor.focused`，由源码视图 `handle_input` 当帧重写；所有写命令
  走 `editor_target()`（要求本帧焦点 + `!running && !readonly`）或显式同样门控；`follow` 在 layout
  为 None 时不要清（下一帧排版后滚动）；`paint_caret` 只在 `state.focused` 时绘制。
- 远程图片：`RemoteImages` 条目记录 `px`，显示宽度变大要从磁盘缓存重解码；插入/替换 Ready 要
  正确扣旧字节、清同 URL 的 oversized 槽。
- 单实例：`listen_loop` 空消息/坏连接只忽略继续监听，不能退出线程（测试不再用空消息当退出开关）。
- Q-158/Phase-9 延续：缩略缓存只属当前宫格目录（`prefetch::poll` 绑定/清空/有序任务；`ThumbStore::render`
  禁止同步解析）；模型目录懒加载（`catalog_loaded` 区分未加载/空，离开模型页释放，`App::new` 不读缓存）；
  Tab 需 `ui.take_key(Key::Tab)`，Escape `ui.clear_focus()`，文本真源 `App.editor` 走 `editor_replace`/
  `editor_external_change`；Q-156 读侧栏/宫格前 `filter::ensure_visible(app)`。
- 门禁：`cargo fmt --all`、`clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked`、
  Git Bash `...\Git\bin\bash.exe` 跑 `scripts/check-size` / `check-secrets`、`cargo xtask selfcheck [--perf] [--shots]`。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls + check-size/check-secrets；提交在门禁全连后主动执行；推送/发布/
  改设置须所有者明确要求；安装版在所有者验收后主动构建（默认不升版本）。桌面 `Start-Aimio-Dev.bat`。
