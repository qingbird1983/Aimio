# 08-全仓健康审计（ponytail-audit，2026-12-14）

- 状态：定稿
- 日期：2026-12-14
- 关联：[research/07 上一轮审计](07-ponytail-audit-2026-12-13.md) · [standards/07 测试](../standards/07-testing.md) · 看板 Q-090~Q-099
- 方法：按 `ponytail-audit` 技能执行的一次性只读审查；**不改任何代码**。发现清单供后续 Q 行认领；排期见 [roadmap §1.1](../roadmap/00-roadmap.md)。

## 背景与问题

Phase-1 UI 功能面已落地并进入所有者实机验收。上一轮审计（research/07）的六条已修（Q-079~Q-084），`aimio-update` 未接线仍按 M6 顺延。本轮回答同一个问题：**以「继承全部代码、出事要背锅」的视角，当前仓库还有哪些必须修、值得修、可精简的地方**。

审查顺序按出错代价：正确 → 安全 → 扛得住负载 → 有测试 → 快 → 精简。

## 方法与来源

- **通读**：`aimio-md` 全部；`aimio-translate` 全部（cache/key/unit/plan/commit/view/catalog/provider/openai/free/*）；`aimio-config`（lib/model/atomic/proxy）；`aimio-update`（lib/github/download/install/version/proxy 前半）；`aimio-app` 数据面（app/boot/save/document/file_ops/file_ops_fs/workspace/sidebar/translate*/translate_run/translate_window/translate_export/md_view/md_image/md_window/gallery 读取路径/settings_translation/settings_provider/settings_editor/find_replace/document_trail/prompts/editor_commands 前半）。
- **抽查**：菜单定义与 `map_path`、`title_bar` 拖拽与动作预算、`outline` 保存点、`settings.rs` 保存点。
- **验证**：`cargo test --workspace --locked` 全绿（约 260 例，含 45 个 app 单测、26 个布局测试）。本轮未跑 fmt / clippy / check-size / check-secrets，未发真实网络请求。
- **假设负载**：单用户 Windows 桌面；个人文档库几百～几千篇 `.md`；单篇最多约十万字（更大也可能）；翻译 1~8 路并发；默认一个进程（双击两个文件会开两个）；无服务器、无多用户。

## 系统概览

打开 UTF-8 Markdown → 后台线程解析（panic 兜底）→ 编辑 / 预览 / 保存（唯一写原文路径，原子写）→ 翻译（块切分 + SHA-256 内容键 + 作用域缓存 + 免费源 / OpenAI 兼容接口 + 并发按块序回填）→ 导出 `.zh.md`。配置与译文缓存在 `%APPDATA%\Aimio-MD`，全部原子写。

## 发现（编号连续，按修复批次归入 Q 行）

### Must fix

**1. 设置页改了翻译配置，不重启不生效**（Q-090）
- **位置**：`crates/aimio-app/src/boot.rs:34`、`translate_run.rs:61`、`translate_window.rs:63`、`settings_translation.rs:129-245`、`document.rs:322-325`。
- **是什么**：provider 只在启动时按配置构建一次；缓存作用域只在切文档时刷新。
- **问题**：新增服务商、填 key、从免费源切到大模型、换免费源 / 模型，翻译仍用启动时的 provider。启动时没有 provider 的话，设置里配好也永远不能翻译。「测试连接」临时新建 provider，所以成功也不代表翻译会用它。切引擎后缓存仍写旧作用域，直到切文档。属于用户一用就碰到的核心功能失效。
- **修法**：复用 `boot::build_provider`，加 `App::refresh_translation_engine()`：按当前 `config` 重建 `self.provider` 并调用 `apply_cache_scope()`；在引擎 / 模型 / key / 服务商 / 免费源 / 代理变化时调用，开始翻译前也兜底调用一次。
- **不修**：设置页测试通过、实际翻译走错服务或提示未配置，只能重启。

**2. Windows 上点 Markdown 链接可以执行命令**（Q-091）
- **位置**：`crates/aimio-app/src/md_view.rs:452-471`。
- **是什么**：打开链接走 `cmd /c start "" <url>`。
- **问题**：`cmd` 把 URL 里的 `&`、`|`、`^` 当命令语法。文档写 `[x](https://example.com/&calc.exe)`，点击运行 `calc.exe`；链接内容来自任意打开的文档，属不可信输入。
- **修法**：不经过 shell，改用 `rundll32.exe url.dll,FileProtocolHandler` 或 `ShellExecuteW`；只允许 `http` / `https` / `mailto`。
- **不修**：打开恶意文档并点一个链接，就能以用户权限执行任意命令。

**3. 查找替换使用过期偏移，甚至改到另一篇文档**（Q-092）
- **位置**：`crates/aimio-app/src/find_replace.rs:60-73`、`find_replace.rs:89-94`、`document.rs:114-232`。
- **是什么**：命中范围只在搜索词变化时重算。
- **问题**：替换后编辑器内容已变，`matches` 仍是旧字节范围，再点替换按旧位置改；切文档时查找面板和范围都保留，在 A 搜、切到 B 点替换会按 A 的偏移改 B。属于静默文档损坏。
- **修法**：编辑器内容变化时重算（记内容版本）；`switch_to` / `clear_document` 清空 `matches/searched/current`；补「替换后再替换」与「跨文档替换」两个测试。
- **不修**：用户原文被改错，没有备份、没有报错。

### Should fix

**4. 「另存为」只更新了一半路径状态**（Q-093）
- **位置**：`crates/aimio-app/src/save.rs:76-108`，对照 `document.rs:123-140`。
- **是什么**：写了新文件、更新 `document_path`，但没更新 `cache_file` / `image_base` / recent / 侧栏选中。
- **问题**：另存后翻译仍写旧文档缓存，新文件下次打开全部重译（免费源费时间、付费模型费 token）；相对图片按旧目录解析；最近访问仍指向旧文件。
- **修法**：复用 `switch_to` 的路径相关状态；把当前缓存写到新路径；更新 recent 与选中项。
- **不修**：用户以为译文已保存，实际挂在另一篇文档下。

**5. 保存服务商后名字自动变成「Name 2」**（Q-093）
- **位置**：`crates/aimio-app/src/settings_editor.rs:486-490`、`crates/aimio-config/src/model.rs:400-413`。
- **是什么**：保存时无条件调用 `unique_provider_name`，而它查重不排除正在编辑的自己。
- **问题**：校验处（`settings_editor.rs:394`）正确排除自身，所以允许保存；随后 `commit` 把自身名字当占用，追加「 2」。每保存一次多一个后缀。
- **修法**：仅当 `name_taken(name, edit.id.as_deref())` 为真时才生成唯一名，或给 helper 加 `except_id`。
- **不修**：名字每次编辑都漂移，列表越用越乱。

**6. 每完成一小批翻译就重写整份缓存文件**（Q-094）
- **位置**：`crates/aimio-app/src/translate_run.rs:185-190`、`translate_run.rs:260-311`。
- **是什么**：`finish_translation` 调 `save_cache`：克隆并序列化全部条目、fsync、改名；一个窗口批次约 8 段。
- **问题**：1000 段文档约 125 次全量写入，文件持续变大，总写入量按平方增长，且发生在 UI 线程。长文档翻译越久越卡、写入越多。
- **修法**：缓存最多每几秒落盘一次，另外在切文档、关窗、导出、取消时落盘；保留原子写。
- **不修**：长文档翻译变慢、滚动卡顿、磁盘写入放大。

**7. 宫格每帧深拷贝扫描树、逐文件 stat、绘制全部卡片**（Q-095）
- **位置**：`crates/aimio-app/src/gallery.rs:85-89`、`gallery.rs:123-198`、`gallery/data.rs:148-168`、`gallery/data.rs:241-254`。
- **是什么**：`entries_for` 复制整个 `Vec<Entry>`（含子孙）；每个直接子项都跑 `card_data`；`cached_preview` 即使命中也会先 stat；所有行和卡片每帧声明，没有行虚拟化。
- **问题**：1 万条目工作区根目录每帧深拷贝 1 万条目、1 万次 stat、几千个字符串；帧耗时随库大小增长，正是目标使用场景。
- **修法**：只在扫描代次或当前目录变化时构建并缓存卡片；返回借用切片；降低 mtime 检查频率；按滚动偏移窗口化行或改用 `ui.list`。
- **不修**：大文档库下宫格不可用。

**8. 解析和扫描每次变化都新开线程，没有在途保护**（Q-094）
- **位置**：`crates/aimio-app/src/translate.rs:109-120`、`sidebar.rs:59-75`。
- **是什么**：每次防抖编辑 spawn 解析线程并替换 `parse_rx`；每个文件操作 spawn 一次全工作区扫描。
- **问题**：1 MB 文档解析超过 200ms 防抖，连续打字会叠加解析线程，每个都克隆整份原文；快速文件操作叠加多次 5 万条目扫描。旧线程不会停止，结果只是丢弃。
- **修法**：解析与扫描各只允许一个在途任务；忙时置「有变化」标志，当前结果落地后再跑一次。
- **不修**：大文档或连续文件操作时内存 / CPU 突增。

**9. 图片解码缓存只增不减，切文档也不释放**（Q-096）
- **位置**：`crates/aimio-app/src/md_image.rs:24-53`。
- **是什么**：cpui 帧间 `local` 的 `HashMap<String, Option<Bitmap>>` 缓存所有 data URL 与本地图片解码结果。
- **问题**：从不淘汰。一张 4K 图约 64MB，十张几百 MB；切换文档后仍留在内存。
- **修法**：按条目数或像素字节数设上限、切文档清空；可选按显示尺寸解码。
- **不修**：内存持续涨到重启，小内存机器读图多的文档会换页。

**10. 两个实例会互相覆盖配置和译文缓存**（Q-097）
- **位置**：`crates/aimio-app/src/config_store.rs:11-21`、`translate_run.rs:302-312`、`aimio-config/src/atomic.rs:22-45`。
- **是什么**：单文件写入原子，但语义是「整份快照、最后写入者赢」；没有单实例锁。
- **问题**：双击两个 Markdown 文件开两个进程，各持一份配置与缓存；保存时后写的覆盖先写的，丢设置与译文（付费翻译白花 token）。
- **修法**：配置目录加命名互斥锁（第二实例聚焦或拒绝），或保存缓存前读盘合并条目。
- **不修**：少见但静默丢工作。

**11. CI 构建不了这个仓库**（Q-098）
- **位置**：`.github/workflows/ci.yml:23`、`:47`、`Cargo.toml:24-28`。
- **是什么**：CI 跑 `ubuntu-latest`，cpui / cpui-render 是 `F:/Warehouse/Github/cpui/...` 绝对 Windows 路径依赖。
- **问题**：现在无远端所以没跑过；第一次推送即全红，别人也无法复现构建。
- **修法**：改 `windows-latest` 并把 cpui 放到相对路径（兄弟目录或 vendored）写进文档；依赖不可获取前先删 CI，不假装有门禁。
- **不修**：仓库宣称有自动门禁但永远红。

**12. 更新通道指向另一项目，且可能跳过校验**（Q-098）
- **位置**：`crates/aimio-update/src/github.rs:14-15`、`download.rs:88-98`。
- **是什么**：更新 crate 未接线，但发布地址是 `qingbird1983/Aimio`（原项目），下载只在 GitHub 有 `digest` 时校验。
- **问题**：M6 接线后会去原项目 Releases 找 `aimio-*-setup.exe`，可能装错产品；无 digest 时下载的 `.exe` 不校验就运行。
- **修法**：换成 Aimio-MD 仓库地址；强制 sha256 或签名校验（失败即拒绝）；校验资产版本与 tag 一致。
- **不修**：第一个带应用内更新的版本可能提示并执行错误安装包。

### Nice to have

**13. 工作区扫描在恰好达到上限时误报截断**（Q-099）
- **位置**：`crates/aimio-app/src/workspace.rs:165-171`、`:174-214`。
- **是什么**：`truncated = budget == 0`，预算在子目录扫完后才给目录本身减一。
- **问题**：恰好 5 万条目时显示「已截断」但没漏；子目录用掉最后一格后父目录仍 push，可达上限 +1。
- **修法**：用显式 `skipped` 标志，push 前检查预算。
- **不修**：提示误导，上限不是文档写的数。

**14. 译文视图每帧重新解析所有可见行**（Q-099）
- **位置**：`crates/aimio-app/src/translate_view.rs:38-49`、`md_view.rs:99-119`。
- **是什么**：每行交给 `render_markdown`，每帧调用一次 `Document::parse`。
- **问题**：20 个可见行 × 60fps = 每秒 1200 次解析未变化文本，叠加渲染与流式刷新。
- **修法**：行数据变化时解析一次并缓存 `Vec<Document>`，渲染用缓存 AST。
- **不修**：长译文滚动白耗 CPU、帧时间变差。

**15. 侧栏宽度规则重复、几个小函数没人用**（Q-099）
- **位置**：`crates/aimio-config/src/lib.rs:118-120`、`crates/aimio-app/src/sidebar.rs:22-23`、`crates/aimio-translate/src/cache.rs:101-104`、`crates/aimio-update/src/github.rs:165-172`。
- **是什么**：最小 / 最大宽度和 clamp 两份；`set_fallback_scope` 只有测试；`image_agent` 无消费者。
- **问题**：两份常量会漂移；零使用代码要读要维护。
- **修法**：删 UI 侧副本统一走 `aimio_config`；删 `set_fallback_scope`；`image_agent` 随更新 crate 决定。
- **不修**：维护成本永久存在，拖宽边界与配置边界可能对不上。

**16. 切换文档确认框开着时，点关窗没有反应**（Q-099）
- **位置**：`crates/aimio-app/src/save.rs:115-122`。
- **是什么**：`handle_close_request` 只在 `app.unsaved` 为空时设置关窗。
- **问题**：切换确认已挂起时点 X，返回 `false` 且什么都不发生，用户要先取消再点。
- **修法**：待执行动作改成队列，或用 `CloseWindow` 替换切换目标后重弹确认。
- **不修**：小困惑，不丢数据。

## 结论

底子健康：crate 分层、原子写、后台线程纪律、取消语义、缓存作用域隔离和单测都到位，测试全绿。三条 Must 都是「用户一用就碰到」：设置不生效、链接命令注入、查找替换改错文本。建议按 Q-090 → Q-099 顺序修复；Q-098 依赖远端仓库 / cpui 可获取 / 更新仓库地址确认，需所有者提供条件后再动。

## 未检查范围

- `aimio-app` 纯展示层未逐行读：`components`、`menu_actions`、`settings_editor_models`、`settings_shortcuts`、`sidebar_row`、`sidebar_tree`、`status_bar`、`tokens`、`transition`、`motion`、`panes`、`notice`、`document_theme`、`body_width`、`shortcuts`（约 4k 行）。
- `aimio-i18n` 双语文案表未逐条核对；`cpui` / `plinth` 外部 path 依赖不在本仓范围。
- 真实网络端到端（免费源 / LLM / GitHub Releases）未发请求；安装包与发布产物未验证。
- 只跑了 `cargo test`；fmt / clippy / check-size / check-secrets 未跑；未进行交互式实机操作。

## 更新记录

- 2026-12-14：初稿（基于当前 `main`；`cargo test --workspace --locked` 全绿）。
- 2026-12-14：Q-090~Q-097、Q-099 已修复（见看板），**所有者实机验收通过**；Q-098 因远端
  仓库 / cpui 获取方式 / 发布仓库地址未定而顺延。结论与发现保持原样，不随修复改写。
