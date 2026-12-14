# 09-aimio-app 后端职责排查

- 状态：定稿
- 日期：2026-12-14
- 关联：[ADR-0001](../adr/ADR-0001-cpui-replatform.md) · [standards/01 §2](../standards/01-repo-structure.md) · [research/01](01-architecture-migration.md) · [架构稿 02-app-modules](../../architecture/02-app-modules.md)（草稿）

## 背景与问题

所有者提出：`crates/aimio-app` 里是否有不属于前端、可以拆成「后端基座」的部分。
本调研回答三个问题，供后续设计稿与拆分决策使用：

1. 哪些文件已经零 UI 依赖（可直接外移）；
2. 哪些后端行为寄居在 UI crate（外移前要先重构）；
3. 外移成独立 crate 的收益、成本与阻碍。

## 方法与来源

- 2026-12-14 对本 crate 全部 **54 个 `.rs`** 做依赖扫描：是否引用 `cpui` / `cpui_icons`、
  是否引用 `crate::app::App`、外部 crate 依赖、线程与文件系统调用；行数 = `wc -l`（含内联测试）。
- 逐文件阅读公开接口与职责：`workspace` / `document_trail` / `file_ops_fs` / `find_replace` /
  `document` / `save` / `file_ops` / `settings_probe` / `translate_run` / `gallery::data` / `config_store`。
- 对照原工程口径：[research/01 §1](01-architecture-migration.md)（原工程把 7 个纯逻辑文件放在 UI crate）。
- 局限：静态阅读与依赖扫描，未做运行时剖析；结论只覆盖当前代码。

## 口径（四层）

| 层 | 判据 |
|---|---|
| UI 渲染 | 引用 cpui，产出控件或绘制 |
| UI 数据（视图模型） | 不绘制，但读写 `App` 字段，为渲染准备数据 |
| 应用编排 | 处理用户动作、调逻辑层、改 `App` 状态、起后台线程 |
| 纯逻辑 / 后端 | 不依赖 cpui，也不依赖 `App`；输入 → 输出 |

## 事实与数据

### 1. 零 UI 依赖文件（5 个）

| 文件 | 行数 | 依赖 | 职责 |
|---|---|---|---|
| `workspace.rs` | 283 | `aimio-config` | 文件夹扫描、路径规范化、工作区根匹配、配置路径归一 |
| `document_trail.rs` | 107 | 同 crate `workspace` | 面包屑链（工作区根 → 目录 → 文件名） |
| `file_ops_fs.rs` | 195 | `aimio-translate`、`aimio-config` | 文件名/重名/大小写改名、fs 辅助、缓存目录迁移 |
| `body_width.rs` | 21 | `aimio-config` | 正文列宽三档（820 / 1020 / 全宽） |
| `single_instance.rs` | 108 | 无（Win32 FFI） | 进程单实例互斥与第二实例提示 |

### 2. 后端行为寄居 UI crate

| 文件 | 行数 | 后端职责 | 与 UI 的纠缠 |
|---|---|---|---|
| `settings_probe.rs` | 235 | 连接测试、服务端模型列表、models.dev 目录拉取（网络经 `aimio-translate`） | 结果类型 `ProbeEvent` + `mpsc` + `ui.waker()`；读 `App.config` |
| `translate_run.rs` | 326 | 翻译会话线程编排：领段、取消、进度、回填 | 直接读写 `App` 字段，唤醒靠 waker |
| `document.rs` | 448 | 文档加载、切换、重命名/另存为、未保存事务 | 同文件含 `render_unsaved` / `render_translate_prompts` 等渲染 |
| `save.rs` | 130 | 原子写、关窗保存确认 | `impl App` + 确认对话框 |
| `file_ops.rs` | 327 | 文件动作：重命名 / 移动 / 删除（回收站）/ 新建 | 直接改 `App` 与侧栏状态 |
| `config_store.rs` | 21 | 配置写回、`refresh_translation_engine` 重建 provider | `impl App` |

### 3. 混合职责文件

- `find_replace.rs`（263 行）：`FindState` 与匹配算法（纯逻辑，约 100 行）+ 查找条渲染与高亮
  （cpui，约 160 行）同文件。
- `document.rs`：`load` / `window_title` / `cache_dir_for` 为纯逻辑（约 80 行），其余是 `App` 编排与渲染。

### 4. 组级体量（`wc -l`，含内联测试；54 文件合计 12,437 行）

| 组（拟） | 文件数 | 行数 | 占比 |
|---|---:|---:|---:|
| settings | 8 | 2,488 | 20% |
| gallery | 7 | 2,033 | 16% |
| workspace | 9 | 1,814 | 15% |
| shell | 6 | 1,306 | 11% |
| translate | 6 | 1,164 | 9% |
| preview | 6 | 1,138 | 9% |
| entry（lib/app/boot/single_instance） | 4 | 1,024 | 8% |
| files | 3 | 652 | 5% |
| editor | 2 | 504 | 4% |
| ui | 3 | 314 | 3% |

### 5. 渲染链路与参考项目对照

| 环节 | Aimio-MD 现状 | plinth（参考） |
|---|---|---|
| 解析 | `markdown` crate → `aimio_md::Document`（自有 `Node` + 原文偏移 + 大纲） | `pulldown-cmark` → 自有 `Block`/`Inline`/`Run`（`plinth-markdown`） |
| 排版 | **无独立中间层**：`md_view::render_block` 遍历 `Node` 直接调 cpui 绘制 | `plinth-typeset`：`LaidBlock`/`Item`（坐标 + 尺寸 + 待绘内容） |
| 表格 | `md_view::render_table` 调 cpui 内置 `ui.table` | `plinth-typeset/table.rs` 自研排版 |
| 代码 / 公式 | `render_code` 纯文本（无高亮、无公式渲染） | 各自子模块（`code.rs` / `math.rs`） |
| 绘制 | cpui 控件与绘制 | `plinth-render` 自绘 |

两边的共同点是「第三方只做文本 → 事件流」；差别在 plinth 每层都有交换数据，任一环节可替换，
而本项目把排版与绘制揉在 `md_view` 里，表格/代码/公式只有分支，没有独立落点。

## 结论

1. **可直接外移的只有「工作区/路径域」**：`workspace` + `document_trail`（390 行，接口完整、
   零 `App`/cpui）+ `file_ops_fs` 的纯 fs 部分（约 120 行；其中缓存迁移更贴 `aimio-translate`）。
   合计约 **510 行（占 4%）**。
2. **`body_width` 不适合外移**：像素常量属 UI 语义（standards/01 §2：像素只在 UI 层换算）。
3. **`single_instance` 属进程壳**（平台 FFI），与文档后端无关；单独成 crate 收益低。
4. **其余后端文件（`settings_probe` / `translate_run` / `gallery::data` / `document` / `save` /
   `file_ops` / `config_store`）属于编排或视图模型**：与 `App` 状态或 waker 强耦合，外移需要先
   重新设计状态归属，成本远大于收益。plinth 的同类代码（`settings/agent_probe` 等）同样在 UI crate。
5. **现状不是迁移缺陷**：原工程的 7 个纯逻辑文件本就留在 UI crate（research/01 §1），本次是
   可选的边界优化，而不是补漏。
6. **独立成 crate 的收益**主要是编译隔离与「零 UI」的强制断言，不是复用——本项目只有一个桌面入口。
   代价是新增 workspace 成员、依赖声明、每包 README，并把 `standards/01 §2` crate 表与根
   `AGENTS.md` 的分层红线从「五 crate」改为「六 crate」。
7. **「可替换」还缺一层**：目录分区只解决文件边界；真正的替换接口是层与层之间的交换数据。
   解析（`aimio_md::Document`）与翻译源（`TranslationProvider`）已有；排版没有——`md_view`
   边遍历边绘制。表格/代码/公式要自研，需先补排版中间层。

## 对本项目的影响

- 支持**先分区目录、按需再提 crate**的分批：目录分区属 Q 轨（可逆）；新增 crate 属架构级变更
  （新依赖面 / 跨阶段影响），按 roadmap §2 应走 Phase 轨，并先写 ADR。
- 目录分区后，把 `workspace` / `document_trail` / `file_ops_fs` 集中在工作区与文件组，
  形成清晰的接缝；将来提 crate 时按组整体搬走，避免二次散落。
- 若外移，需同步：`standards/01 §2` crate 表、根 `AGENTS.md` 红线、新 crate 的 README（standards/01 §2）。

## 更新记录

- 2026-12-14：初稿（静态依赖扫描 + 逐文件阅读）。
